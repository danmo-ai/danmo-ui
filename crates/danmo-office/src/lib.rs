//! Headless document understanding and editing on top of BetterOffice.
//!
//! Plain Rust functions over the same engines the document surfaces use:
//! Word, Sheet and Slides open, read, edit and save; PDF reads, searches and
//! renders. Nothing here draws UI, and nothing writes files unless the host
//! explicitly asks (`save_to`, `export_pages`, `RenderedImage::save`).
//! Hosts such as danmo-work wrap these functions as their own tools; tool-call
//! JSON and write-back policy stay with the host.
//!
//! Capability boundary (BetterOffice 0.6):
//! - Word / Sheet / Slides: paragraph-, cell- and shape-scoped editing through
//!   the engine sessions, persisted with `save_bytes`.
//! - PDF: read, search and render only — there is no PDF edit engine.
//! - Sheet: no headless rasterizer; `render_page` refuses workbooks.
//! - Creation: new workbooks from rows or CSV; the engines expose no public
//!   creation path for Word or Slides documents yet.

mod create;
mod csv;
mod read;
mod render;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use danmo_document_core::{DocumentCapabilities, DocumentKind, SavePolicy};

pub use create::{new_workbook, rows_to_workbook, tables_to_workbook};
pub use csv::{
    csv_to_workbook, read_csv, read_csv_path, sheet_range_to_csv, sheet_to_csv, write_csv, CsvTable,
};
pub use read::{
    find_text, pdf_page_texts, pdf_search, sheet_data, slide_outline, slides_outline,
    workbook_data, CellInfo, CellRect, PdfPageText, PdfSearchHit, SheetData, SlideOutline,
    TextMatch,
};
pub use render::{
    export_pages, render_page, render_pdf_page, render_slide, render_word_page, RenderOptions,
    RenderedImage,
};

// The engine structs are the editing API: their methods (set_paragraph_text,
// edit_cells, set_story_lines, …) are the plain functions hosts call.
pub use danmo_pdf::{PageText, PdfDocument, PdfError, RenderedPage};
pub use danmo_sheet::{CellValue, Sheet, SheetError, Workbook};
pub use danmo_slides::{Presentation, ShapeClip, ShapeSummary, Slide, SlidesError, StoryFace};
pub use danmo_word::{
    WordBlock, WordDocument, WordError, WordParagraphInfo, WordRun, WordRunFormat,
};

// Formatting types the editing methods take, re-exported so hosts need only
// this crate.
pub use betteroffice_pptx::TextStylePatch;
pub use betteroffice_xlsx::{
    BorderLineStyle, BorderPatch, BorderPreset, HorizontalAlignment, NumberFormatMutation,
    StylePatch, TextWrapping, VerticalAlignment,
};

/// The document families this layer understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OfficeKind {
    Word,
    Sheet,
    Slides,
    Pdf,
}

impl OfficeKind {
    /// Infer from an extension. Legacy binary formats (`.doc`/`.xls`/`.ppt`)
    /// are not engine inputs; CSV goes through [`CsvTable`] instead.
    pub fn from_path(path: impl AsRef<Path>) -> Option<Self> {
        let extension = path.as_ref().extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "docx" => Some(Self::Word),
            "xlsx" => Some(Self::Sheet),
            "pptx" => Some(Self::Slides),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Word => "Word",
            Self::Sheet => "Sheet",
            Self::Slides => "Slides",
            Self::Pdf => "PDF",
        }
    }

    /// The host-protocol policy this family ships with: Office documents are
    /// editable, PDF is read-only. Hosts may tighten, never loosen.
    pub fn save_policy(self) -> SavePolicy {
        match self {
            Self::Word | Self::Sheet | Self::Slides => SavePolicy::Editable,
            Self::Pdf => SavePolicy::ReadOnly,
        }
    }

    pub fn capabilities(self) -> DocumentCapabilities {
        DocumentCapabilities::for_kind(&match self {
            Self::Word => DocumentKind::Word,
            Self::Sheet => DocumentKind::Sheet,
            Self::Slides => DocumentKind::Slides,
            Self::Pdf => DocumentKind::Pdf,
        })
    }
}

/// What went wrong, in host-protocol terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfficeError {
    /// Legacy or unknown format the engines cannot open.
    UnsupportedFormat(String),
    /// A real capability boundary: PDF edits, sheet renders, Word creation.
    UnsupportedOperation(String),
    NotFound(String),
    Io(String),
    /// The engine refused or failed; the message is the engine's own.
    Engine(String),
    /// The caller asked for something out of range or malformed.
    InvalidRequest(String),
}

impl OfficeError {
    pub fn unsupported_operation(message: impl Into<String>) -> Self {
        Self::UnsupportedOperation(message.into())
    }

    pub fn engine(message: impl Into<String>) -> Self {
        Self::Engine(message.into())
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::InvalidRequest(message.into())
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::Io(message.into())
    }
}

impl fmt::Display for OfficeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::UnsupportedFormat(message)
            | Self::UnsupportedOperation(message)
            | Self::NotFound(message)
            | Self::Io(message)
            | Self::Engine(message)
            | Self::InvalidRequest(message) => message,
        };
        f.write_str(message)
    }
}

impl std::error::Error for OfficeError {}

/// A workbook sheet's size and usage, without its cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetSummary {
    pub index: usize,
    pub name: String,
    pub rows: u32,
    pub cols: u32,
    pub used_cells: usize,
}

/// A slide's identity and shape count, without its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideSummary {
    pub index: usize,
    pub title: String,
    pub shapes: usize,
}

/// What a document holds, learned at open time without rendering.
#[derive(Clone, Debug, PartialEq)]
pub struct OfficeInfo {
    pub kind: OfficeKind,
    pub title: String,
    /// Laid-out pages (Word, PDF); `None` for Sheet and Slides.
    pub pages: Option<usize>,
    pub paragraphs: Option<usize>,
    pub tables: Option<usize>,
    pub sheets: Vec<SheetSummary>,
    pub slides: Vec<SlideSummary>,
}

/// One open document of any family, for hosts that dispatch on kind.
pub enum OfficeDocument {
    Word(Box<WordDocument>),
    Sheet(Box<Workbook>),
    Slides(Box<Presentation>),
    Pdf(PdfDocument),
}

impl fmt::Debug for OfficeDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfficeDocument")
            .field("kind", &self.kind())
            .field("title", &self.title())
            .finish_non_exhaustive()
    }
}

impl OfficeDocument {
    /// Open a file, inferring the family from its extension.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, OfficeError> {
        let path = path.as_ref();
        let kind = OfficeKind::from_path(path).ok_or_else(|| {
            OfficeError::UnsupportedFormat(format!("不支持的文档格式：{}", path.display()))
        })?;
        if kind == OfficeKind::Pdf {
            return PdfDocument::from_path(path)
                .map(Self::Pdf)
                .map_err(|error| OfficeError::Engine(error.to_string()));
        }
        let bytes = fs::read(path)
            .map_err(|error| OfficeError::Io(format!("无法读取 {}：{error}", path.display())))?;
        Self::from_bytes(kind, bytes)
    }

    pub fn from_bytes(kind: OfficeKind, bytes: Vec<u8>) -> Result<Self, OfficeError> {
        match kind {
            OfficeKind::Word => WordDocument::from_bytes(bytes)
                .map(|document| Self::Word(Box::new(document)))
                .map_err(|error| OfficeError::Engine(error.0)),
            OfficeKind::Sheet => Workbook::from_bytes(bytes)
                .map(|workbook| Self::Sheet(Box::new(workbook)))
                .map_err(|error| OfficeError::Engine(error.0)),
            OfficeKind::Slides => Presentation::from_bytes(bytes)
                .map(|presentation| Self::Slides(Box::new(presentation)))
                .map_err(|error| OfficeError::Engine(error.0)),
            OfficeKind::Pdf => PdfDocument::from_bytes(bytes)
                .map(Self::Pdf)
                .map_err(|error| OfficeError::Engine(error.to_string())),
        }
    }

    pub fn kind(&self) -> OfficeKind {
        match self {
            Self::Word(_) => OfficeKind::Word,
            Self::Sheet(_) => OfficeKind::Sheet,
            Self::Slides(_) => OfficeKind::Slides,
            Self::Pdf(_) => OfficeKind::Pdf,
        }
    }

    pub fn title(&self) -> String {
        match self {
            Self::Word(document) => document.title().to_owned(),
            Self::Sheet(workbook) => workbook.title.clone(),
            Self::Slides(presentation) => presentation.title.clone(),
            Self::Pdf(document) => document.title().to_owned(),
        }
    }

    pub fn info(&self) -> OfficeInfo {
        let kind = self.kind();
        let mut info = OfficeInfo {
            kind,
            title: self.title(),
            pages: None,
            paragraphs: None,
            tables: None,
            sheets: Vec::new(),
            slides: Vec::new(),
        };
        match self {
            Self::Word(document) => {
                info.pages = Some(document.page_count());
                info.paragraphs = Some(document.paragraph_entries().len());
                info.tables = Some(document.table_count());
            }
            Self::Sheet(workbook) => {
                info.sheets = (0..workbook.sheet_count())
                    .filter_map(|index| workbook.sheet(index))
                    .map(|sheet| SheetSummary {
                        index: sheet.index as usize,
                        name: sheet.name.clone(),
                        rows: sheet.max_row,
                        cols: sheet.max_col,
                        used_cells: sheet.used_cells(),
                    })
                    .collect();
            }
            Self::Slides(presentation) => {
                info.slides = (0..presentation.slide_count())
                    .filter_map(|index| presentation.slide(index))
                    .map(|slide| SlideSummary {
                        index: slide.index,
                        title: slide.title.clone(),
                        shapes: presentation.shape_count(slide.index),
                    })
                    .collect();
            }
            Self::Pdf(document) => info.pages = Some(document.page_count()),
        }
        info
    }

    /// The whole document as plain text: Word blocks, sheet cells, slide
    /// stories or PDF pages, in reading order.
    pub fn plain_text(&self) -> String {
        match self {
            Self::Word(document) => document.plain_text(),
            Self::Sheet(workbook) => workbook
                .sheets
                .iter()
                .map(|sheet| sheet.plain_text())
                .collect::<Vec<_>>()
                .join("\n\n"),
            Self::Slides(presentation) => presentation
                .slides
                .iter()
                .map(|slide| slide.plain_text())
                .collect::<Vec<_>>()
                .join("\n\n"),
            Self::Pdf(document) => (0..document.page_count())
                .map(|page| document.page_plain_text(page))
                .collect::<Vec<_>>()
                .join("\n\n"),
        }
    }

    /// Pages `render_page` and `export_pages` can address: Word pages,
    /// slides or PDF pages. Workbooks have no pages (`None`).
    pub fn page_count(&self) -> Option<usize> {
        match self {
            Self::Word(document) => Some(document.page_count()),
            Self::Slides(presentation) => Some(presentation.slide_count()),
            Self::Pdf(document) => Some(document.page_count()),
            Self::Sheet(_) => None,
        }
    }

    pub fn save_policy(&self) -> SavePolicy {
        self.kind().save_policy()
    }

    pub fn capabilities(&self) -> DocumentCapabilities {
        self.kind().capabilities()
    }

    /// The edited document as the engine saves it. PDF has no edit engine.
    pub fn save_bytes(&self) -> Result<Vec<u8>, OfficeError> {
        match self {
            Self::Word(document) => document
                .save_bytes()
                .map_err(|error| OfficeError::Engine(error.0)),
            Self::Sheet(workbook) => workbook
                .save_bytes()
                .map_err(|error| OfficeError::Engine(error.0)),
            Self::Slides(presentation) => presentation
                .save_bytes()
                .map_err(|error| OfficeError::Engine(error.0)),
            Self::Pdf(_) => Err(OfficeError::unsupported_operation(
                "PDF 没有编辑引擎，无法保存",
            )),
        }
    }

    /// Explicit host write-back: save and atomically replace `path`. Never
    /// called implicitly; the host owns the decision and the policy.
    pub fn save_to(&self, path: impl AsRef<Path>) -> Result<(), OfficeError> {
        let bytes = self.save_bytes()?;
        atomic_write(path.as_ref(), &bytes)
    }

    /// Rasterize one page (Word page, slide or PDF page) as PNG.
    pub fn render_page(
        &self,
        page: usize,
        options: RenderOptions,
    ) -> Result<RenderedImage, OfficeError> {
        render::render_page(self, page, options)
    }

    pub fn as_word(&self) -> Option<&WordDocument> {
        match self {
            Self::Word(document) => Some(document.as_ref()),
            _ => None,
        }
    }

    pub fn as_word_mut(&mut self) -> Option<&mut WordDocument> {
        match self {
            Self::Word(document) => Some(document.as_mut()),
            _ => None,
        }
    }

    pub fn as_sheet(&self) -> Option<&Workbook> {
        match self {
            Self::Sheet(workbook) => Some(workbook.as_ref()),
            _ => None,
        }
    }

    pub fn as_sheet_mut(&mut self) -> Option<&mut Workbook> {
        match self {
            Self::Sheet(workbook) => Some(workbook.as_mut()),
            _ => None,
        }
    }

    pub fn as_slides(&self) -> Option<&Presentation> {
        match self {
            Self::Slides(presentation) => Some(presentation.as_ref()),
            _ => None,
        }
    }

    pub fn as_slides_mut(&mut self) -> Option<&mut Presentation> {
        match self {
            Self::Slides(presentation) => Some(presentation.as_mut()),
            _ => None,
        }
    }

    pub fn as_pdf(&self) -> Option<&PdfDocument> {
        match self {
            Self::Pdf(document) => Some(document),
            _ => None,
        }
    }
}

/// Write beside the target, then rename over it, so a crash never leaves a
/// half-written document. Shared by every explicit export in this crate.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), OfficeError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("document");
    let temporary = parent.join(format!(".{name}.tmp"));
    fs::write(&temporary, bytes)
        .map_err(|error| OfficeError::Io(format!("无法写入 {}：{error}", temporary.display())))?;
    fs::rename(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        OfficeError::Io(format!("无法写回 {}：{error}", path.display()))
    })
}

/// The samples the workspace ships, for tests and demos.
pub fn sample_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/samples")
        .join(name)
}
