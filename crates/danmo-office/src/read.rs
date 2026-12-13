//! Structured reads and search: the understanding half of the layer.

use danmo_pdf::PdfDocument;
use danmo_slides::{Presentation, ShapeSummary};

use crate::{CellValue, OfficeDocument, OfficeError, Workbook};

/// An inclusive rectangle `(top, left, bottom, right)`, zero-based.
pub type CellRect = (u32, u32, u32, u32);

/// One cell as both the editor and the reader see it.
#[derive(Clone, Debug, PartialEq)]
pub struct CellInfo {
    pub row: u32,
    pub col: u32,
    /// The entered source, formula included (`=SUM(A1:A3)`).
    pub input: String,
    /// What the engine displays after calculation and number formatting.
    pub display: String,
    pub value: CellValue,
}

/// A sheet's used cells, optionally filtered to a rectangle and capped.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetData {
    pub index: usize,
    pub name: String,
    /// Used bounds, exclusive.
    pub rows: u32,
    pub cols: u32,
    pub used_cells: usize,
    pub merges: Vec<CellRect>,
    pub cells: Vec<CellInfo>,
    /// True when `max_cells` cut the list short.
    pub truncated: bool,
}

/// Read one sheet's non-empty cells in row-major order. `max_cells` bounds
/// the output for large sheets; `truncated` says whether it bit.
pub fn sheet_data(
    workbook: &Workbook,
    sheet: usize,
    range: Option<CellRect>,
    max_cells: usize,
) -> Result<SheetData, OfficeError> {
    let target = workbook
        .sheet(sheet)
        .ok_or_else(|| OfficeError::invalid_request(format!("工作表不存在：{sheet}")))?;
    let mut cells = Vec::new();
    let mut truncated = false;
    for (row, col) in target.used_cell_addresses() {
        if let Some((top, left, bottom, right)) = range {
            if row < top || row > bottom || col < left || col > right {
                continue;
            }
        }
        if cells.len() >= max_cells {
            truncated = true;
            break;
        }
        cells.push(CellInfo {
            row,
            col,
            input: workbook.cell_input(sheet, row, col),
            display: target.cell_text(row, col),
            value: target.cell(row, col).clone(),
        });
    }
    Ok(SheetData {
        index: sheet,
        name: target.name.clone(),
        rows: target.max_row,
        cols: target.max_col,
        used_cells: target.used_cells(),
        merges: target.merges.clone(),
        cells,
        truncated,
    })
}

/// Every sheet, capped per sheet.
pub fn workbook_data(workbook: &Workbook, max_cells: usize) -> Vec<SheetData> {
    (0..workbook.sheet_count())
        .filter_map(|sheet| sheet_data(workbook, sheet, None, max_cells).ok())
        .collect()
}

/// A slide's text and shapes: everything an agent needs to address an edit.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideOutline {
    pub index: usize,
    pub title: String,
    pub body: Vec<String>,
    pub shapes: Vec<ShapeSummary>,
}

pub fn slide_outline(presentation: &Presentation, index: usize) -> Option<SlideOutline> {
    let slide = presentation.slide(index)?;
    Some(SlideOutline {
        index,
        title: slide.title.clone(),
        body: slide.body.clone(),
        shapes: presentation.shape_summaries(index),
    })
}

pub fn slides_outline(presentation: &Presentation) -> Vec<SlideOutline> {
    (0..presentation.slide_count())
        .filter_map(|index| slide_outline(presentation, index))
        .collect()
}

/// A PDF page's size and extracted text.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfPageText {
    pub index: usize,
    pub width: f32,
    pub height: f32,
    pub text: String,
}

pub fn pdf_page_texts(document: &PdfDocument) -> Vec<PdfPageText> {
    document
        .pages()
        .iter()
        .enumerate()
        .map(|(index, page)| PdfPageText {
            index,
            width: page.width,
            height: page.height,
            text: page.text.plain_text(),
        })
        .collect()
}

/// A glyph-range hit in a PDF page, as the text layer indexes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfSearchHit {
    pub page: usize,
    pub start: usize,
    pub end: usize,
    pub snippet: String,
}

/// Exact text-layer search across pages, at most `limit` hits.
pub fn pdf_search(document: &PdfDocument, query: &str, limit: usize) -> Vec<PdfSearchHit> {
    if query.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (page, info) in document.pages().iter().enumerate() {
        for range in info.text.find_limited(query, limit - hits.len()) {
            hits.push(PdfSearchHit {
                page,
                start: range.start,
                end: range.end,
                snippet: info.text.text_of(range),
            });
            if hits.len() >= limit {
                return hits;
            }
        }
    }
    hits
}

/// Where a case-insensitive query matched, in the coordinates each family's
/// edit API uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextMatch {
    WordParagraph {
        index: usize,
        count: usize,
    },
    SheetCell {
        sheet: usize,
        row: u32,
        col: u32,
    },
    SlidesStory {
        slide: usize,
        story_id: String,
        count: usize,
    },
    PdfPage {
        page: usize,
        count: usize,
    },
}

/// Search any open document without rendering it.
pub fn find_text(document: &OfficeDocument, query: &str) -> Vec<TextMatch> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    match document {
        OfficeDocument::Word(word) => word
            .paragraph_entries()
            .into_iter()
            .filter_map(|paragraph| {
                let count = count_matches(&paragraph.text.to_lowercase(), &needle);
                (count > 0).then_some(TextMatch::WordParagraph {
                    index: paragraph.index,
                    count,
                })
            })
            .collect(),
        OfficeDocument::Sheet(workbook) => {
            let mut matches = Vec::new();
            for (sheet, data) in workbook.sheets.iter().enumerate() {
                for (row, col) in data.used_cell_addresses() {
                    if data.cell_text(row, col).to_lowercase().contains(&needle) {
                        matches.push(TextMatch::SheetCell { sheet, row, col });
                    }
                }
            }
            matches
        }
        OfficeDocument::Slides(presentation) => {
            let mut matches = Vec::new();
            for outline in slides_outline(presentation) {
                for shape in outline.shapes {
                    let Some((story_id, text)) = shape.story else {
                        continue;
                    };
                    let count = count_matches(&text.to_lowercase(), &needle);
                    if count > 0 {
                        matches.push(TextMatch::SlidesStory {
                            slide: outline.index,
                            story_id,
                            count,
                        });
                    }
                }
            }
            matches
        }
        OfficeDocument::Pdf(pdf) => (0..pdf.page_count())
            .filter_map(|page| {
                let count = count_matches(&pdf.page_plain_text(page).to_lowercase(), &needle);
                (count > 0).then_some(TextMatch::PdfPage { page, count })
            })
            .collect(),
    }
}

fn count_matches(haystack: &str, needle: &str) -> usize {
    haystack.match_indices(needle).count()
}
