//! The thin host protocol shared by document surfaces.
//!
//! This crate deliberately does not model document content. Word, Sheet,
//! Slides, PDF and code keep their own semantics; only lifecycle, capability
//! declarations, opaque snapshots and host events are shared.

use std::fmt;
use std::path::{Path, PathBuf};

use danmo_ui_core::Icon;

pub mod office_fonts;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(pub String);

impl DocumentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for DocumentId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for DocumentId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DocumentKind {
    Markdown,
    Code { language: String },
    Pdf,
    Word,
    Sheet,
    Slides,
    Image { mime: String },
    Other,
}

impl DocumentKind {
    pub fn label(&self) -> &str {
        match self {
            Self::Markdown => "Markdown",
            Self::Code { language } => language,
            Self::Pdf => "PDF",
            Self::Word => "Word",
            Self::Sheet => "Sheet",
            Self::Slides => "Slides",
            Self::Image { .. } => "Image",
            Self::Other => "File",
        }
    }

    pub fn icon(&self) -> Icon {
        match self {
            Self::Markdown => Icon::FileText,
            Self::Code { .. } => Icon::Code,
            Self::Pdf => Icon::File,
            Self::Word => Icon::FileText,
            Self::Sheet => Icon::Grid,
            Self::Slides => Icon::PanelRight,
            Self::Image { .. } => Icon::Image,
            Self::Other => Icon::File,
        }
    }

    /// Infer a kind from a file extension.
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let ext = path
            .as_ref()
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match ext.as_str() {
            "md" | "markdown" | "mdx" => Self::Markdown,
            "rs" => Self::Code {
                language: "Rust".into(),
            },
            "go" => Self::Code {
                language: "Go".into(),
            },
            "ts" | "tsx" => Self::Code {
                language: "TypeScript".into(),
            },
            "js" | "jsx" => Self::Code {
                language: "JavaScript".into(),
            },
            "py" => Self::Code {
                language: "Python".into(),
            },
            "json" => Self::Code {
                language: "JSON".into(),
            },
            "toml" => Self::Code {
                language: "TOML".into(),
            },
            "yaml" | "yml" => Self::Code {
                language: "YAML".into(),
            },
            "sh" | "bash" | "zsh" => Self::Code {
                language: "Shell".into(),
            },
            "html" | "htm" => Self::Code {
                language: "HTML".into(),
            },
            "css" => Self::Code {
                language: "CSS".into(),
            },
            "pdf" => Self::Pdf,
            "docx" | "doc" => Self::Word,
            "xlsx" | "xls" | "csv" => Self::Sheet,
            "pptx" | "ppt" => Self::Slides,
            "png" => Self::Image {
                mime: "image/png".into(),
            },
            "jpg" | "jpeg" => Self::Image {
                mime: "image/jpeg".into(),
            },
            "gif" => Self::Image {
                mime: "image/gif".into(),
            },
            "webp" => Self::Image {
                mime: "image/webp".into(),
            },
            _ => Self::Other,
        }
    }
}

/// What a surface can actually do in this build. Declared capabilities are not
/// promises: the surface hides or disables anything that is `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentCapabilities {
    pub read: bool,
    pub edit: bool,
    pub save: bool,
    pub save_copy: bool,
    pub search: bool,
    pub selection: bool,
    pub export: bool,
    pub toc: bool,
}

impl DocumentCapabilities {
    pub const READ_ONLY: Self = Self {
        read: true,
        edit: false,
        save: false,
        save_copy: false,
        search: false,
        selection: true,
        export: false,
        toc: false,
    };

    pub fn for_kind(kind: &DocumentKind) -> Self {
        match kind {
            DocumentKind::Markdown => Self {
                read: true,
                edit: true,
                save: true,
                save_copy: true,
                search: true,
                selection: true,
                export: true,
                toc: true,
            },
            DocumentKind::Code { .. } => Self {
                read: true,
                edit: false,
                save: false,
                save_copy: true,
                search: true,
                selection: true,
                export: true,
                toc: false,
            },
            DocumentKind::Pdf => Self {
                read: true,
                edit: false,
                save: false,
                save_copy: true,
                search: true,
                selection: true,
                export: true,
                toc: true,
            },
            DocumentKind::Word | DocumentKind::Sheet | DocumentKind::Slides => Self {
                read: true,
                edit: true,
                save: true,
                save_copy: true,
                search: true,
                selection: true,
                export: true,
                toc: false,
            },
            DocumentKind::Image { .. } | DocumentKind::Other => Self {
                read: true,
                selection: false,
                ..Self::READ_ONLY
            },
        }
    }
}

impl Default for DocumentCapabilities {
    fn default() -> Self {
        Self::READ_ONLY
    }
}

/// Data-safety gate. Editable means write-back is verified; SaveCopyOnly allows
/// viewing and exporting to a new path; ReadOnly forbids any write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SavePolicy {
    Editable,
    SaveCopyOnly,
    #[default]
    ReadOnly,
}

impl SavePolicy {
    pub fn allows_write_back(self) -> bool {
        matches!(self, Self::Editable)
    }

    pub fn allows_export(self) -> bool {
        !matches!(self, Self::ReadOnly)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Editable => "可编辑",
            Self::SaveCopyOnly => "仅另存副本",
            Self::ReadOnly => "只读",
        }
    }

    pub fn for_kind(kind: &DocumentKind) -> Self {
        match kind {
            DocumentKind::Markdown => Self::Editable,
            DocumentKind::Word | DocumentKind::Sheet | DocumentKind::Slides => Self::Editable,
            _ => Self::ReadOnly,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadProgress {
    pub loaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

impl LoadProgress {
    pub fn fraction(self) -> Option<f32> {
        let total = self.total_bytes?;
        if total == 0 {
            return Some(1.0);
        }
        Some((self.loaded_bytes as f32 / total as f32).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentErrorCode {
    NotFound,
    PermissionDenied,
    UnsupportedFormat,
    Corrupt,
    TooLarge,
    EngineUnavailable,
    Io,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentError {
    pub code: DocumentErrorCode,
    pub message: String,
    pub retriable: bool,
}

impl DocumentError {
    pub fn new(code: DocumentErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retriable: false,
        }
    }

    pub fn retriable(mut self, retriable: bool) -> Self {
        self.retriable = retriable;
        self
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for DocumentError {}

#[derive(Clone, Debug, Default)]
pub enum LoadState {
    #[default]
    Idle,
    Loading(LoadProgress),
    Ready,
    Failed(DocumentError),
}

impl LoadState {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }

    pub fn error(&self) -> Option<&DocumentError> {
        match self {
            Self::Failed(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom(f32);

impl Zoom {
    pub const MIN: f32 = 0.25;
    pub const MAX: f32 = 4.0;

    pub fn new(value: f32) -> Self {
        Self(value.clamp(Self::MIN, Self::MAX))
    }

    pub fn value(self) -> f32 {
        self.0
    }

    pub fn percent(self) -> u32 {
        (self.0 * 100.0).round() as u32
    }

    pub fn zoomed(self, factor: f32) -> Self {
        Self::new(self.0 * factor)
    }
}

impl Default for Zoom {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Viewport {
    pub scroll_y: f32,
    pub height: f32,
    pub zoom: Zoom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostFocus {
    #[default]
    None,
    Document,
    Toolbar,
    Find,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImePurpose {
    #[default]
    Text,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostIme {
    pub active: bool,
    pub cursor_rect: Option<egui::Rect>,
    pub purpose: ImePurpose,
}

impl Default for HostIme {
    fn default() -> Self {
        Self {
            active: false,
            cursor_rect: None,
            purpose: ImePurpose::Text,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DocumentSource {
    Path(PathBuf),
    Bytes { name: String, data: Vec<u8> },
    Untitled { name: String },
}

impl DocumentSource {
    pub fn display_name(&self) -> &str {
        match self {
            Self::Path(path) => path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("document"),
            Self::Bytes { name, .. } | Self::Untitled { name } => name,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImportRequest {
    pub document_id: DocumentId,
    pub source: DocumentSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Original,
    Markdown,
    Pdf,
    Html,
    Ooxml,
    Csv,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Original => "",
            Self::Markdown => "md",
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Ooxml => "ooxml",
            Self::Csv => "csv",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub document_id: DocumentId,
    pub target: PathBuf,
    pub format: ExportFormat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExportProgress {
    pub written_bytes: u64,
    pub total_bytes: Option<u64>,
}

impl ExportProgress {
    pub fn fraction(self) -> Option<f32> {
        match self.total_bytes {
            Some(0) | None => None,
            Some(total) => Some((self.written_bytes as f32 / total as f32).clamp(0.0, 1.0)),
        }
    }
}

/// Opaque engine state (undo stack, selection, view state). The host stores and
/// versions it, but never interprets the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub format_version: u32,
    pub bytes: Vec<u8>,
    pub hash: u64,
}

impl fmt::Debug for EngineSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineSnapshot")
            .field("format_version", &self.format_version)
            .field("bytes", &format_args!("{} bytes", self.bytes.len()))
            .field("hash", &self.hash)
            .finish()
    }
}

impl EngineSnapshot {
    pub fn new(format_version: u32, bytes: Vec<u8>) -> Self {
        let hash = fnv1a(&bytes);
        Self {
            format_version,
            bytes,
            hash,
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

#[derive(Clone, Debug, PartialEq)]
pub enum DocumentEvent {
    Opened { title: String },
    Loaded,
    SelectionChanged { summary: String },
    Scrolled(Viewport),
    Edited { dirty: bool },
    Saved { path: PathBuf, policy: SavePolicy },
    Exported(ExportProgress),
    SearchUpdated { query: String, hits: usize },
    LoadFailed(DocumentError),
    Closed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocumentEventEnvelope {
    pub document_id: DocumentId,
    pub sequence: u64,
    pub event: DocumentEvent,
}

#[derive(Clone, Debug)]
pub struct DocumentMeta {
    pub id: DocumentId,
    pub title: String,
    pub kind: DocumentKind,
    pub capabilities: DocumentCapabilities,
    pub save_policy: SavePolicy,
    pub load_state: LoadState,
    pub source_path: Option<PathBuf>,
    pub dirty: bool,
}

impl DocumentMeta {
    pub fn new(id: impl Into<DocumentId>, title: impl Into<String>, kind: DocumentKind) -> Self {
        let capabilities = DocumentCapabilities::for_kind(&kind);
        let save_policy = SavePolicy::for_kind(&kind);
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            capabilities,
            save_policy,
            load_state: LoadState::Idle,
            source_path: None,
            dirty: false,
        }
    }

    pub fn with_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.source_path = Some(path.into());
        self
    }

    pub fn can_write_back(&self) -> bool {
        self.capabilities.save && self.save_policy.allows_write_back()
    }

    pub fn can_export(&self) -> bool {
        self.capabilities.export && self.save_policy.allows_export()
    }
}

/// Minimal contract a document surface exposes to the host.
pub trait DocumentView {
    fn meta(&self) -> &DocumentMeta;
    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }
    fn restore(&mut self, _snapshot: EngineSnapshot) {}
    fn show(&mut self, ui: &mut egui::Ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policies_gate_writes() {
        assert!(SavePolicy::Editable.allows_write_back());
        assert!(!SavePolicy::SaveCopyOnly.allows_write_back());
        assert!(SavePolicy::SaveCopyOnly.allows_export());
        assert!(!SavePolicy::ReadOnly.allows_export());
    }

    #[test]
    fn office_surfaces_default_to_editable_code_stays_read_only() {
        assert_eq!(
            SavePolicy::for_kind(&DocumentKind::Markdown),
            SavePolicy::Editable
        );
        assert_eq!(
            SavePolicy::for_kind(&DocumentKind::Word),
            SavePolicy::Editable
        );
        assert!(DocumentCapabilities::for_kind(&DocumentKind::Sheet).edit);
        assert_eq!(
            SavePolicy::for_kind(&DocumentKind::Pdf),
            SavePolicy::ReadOnly
        );
        assert!(
            !DocumentCapabilities::for_kind(&DocumentKind::Code {
                language: "Rust".into()
            })
            .edit
        );
    }

    #[test]
    fn zoom_is_clamped() {
        assert_eq!(Zoom::new(10.0).value(), Zoom::MAX);
        assert_eq!(Zoom::new(0.01).value(), Zoom::MIN);
        assert_eq!(Zoom::new(1.5).percent(), 150);
    }

    #[test]
    fn load_progress_is_bounded() {
        let progress = LoadProgress {
            loaded_bytes: 50,
            total_bytes: Some(100),
        };
        assert_eq!(progress.fraction(), Some(0.5));
        assert_eq!(
            LoadProgress {
                loaded_bytes: 0,
                total_bytes: None
            }
            .fraction(),
            None
        );
    }

    #[test]
    fn snapshots_hash_content() {
        let a = EngineSnapshot::new(1, b"hello".to_vec());
        let b = EngineSnapshot::new(1, b"hello".to_vec());
        let c = EngineSnapshot::new(1, b"world".to_vec());
        assert_eq!(a.hash, b.hash);
        assert_ne!(a.hash, c.hash);
    }

    #[test]
    fn kinds_are_inferred_from_extensions() {
        assert_eq!(DocumentKind::from_path("notes.md"), DocumentKind::Markdown);
        assert_eq!(
            DocumentKind::from_path("main.RS"),
            DocumentKind::Code {
                language: "Rust".into()
            }
        );
        assert_eq!(DocumentKind::from_path("deck.pptx"), DocumentKind::Slides);
        assert_eq!(
            DocumentKind::from_path("index.html"),
            DocumentKind::Code {
                language: "HTML".into()
            }
        );
        assert_eq!(DocumentKind::from_path("unknown.bin"), DocumentKind::Other);
    }

    #[test]
    fn metadata_checks_capabilities_and_policy() {
        let markdown = DocumentMeta::new("a", "a.md", DocumentKind::Markdown);
        assert!(markdown.can_write_back());
        let pdf = DocumentMeta::new("b", "b.pdf", DocumentKind::Pdf);
        assert!(!pdf.can_write_back());
        assert!(!pdf.can_export());
    }
}
