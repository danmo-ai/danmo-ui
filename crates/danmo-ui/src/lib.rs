//! Facade for the Danmo native design system.
//!
//! Applications normally depend on this crate and import the prelude.

pub use egui;

pub use danmo_code_view::{CodeView, DiffMode, DiffStats, DiffView, Language};
pub use danmo_document_core::{
    DocumentCapabilities, DocumentError, DocumentId, DocumentKind, DocumentMeta, DocumentSource,
    DocumentView, EngineSnapshot, ExportFormat, ExportProgress, ExportRequest, HostFocus, HostIme,
    ImportRequest, LoadProgress, LoadState, SavePolicy, Viewport, Zoom,
};
pub use danmo_markdown::{MarkdownOptions, MarkdownView, TocEntry};
pub use danmo_pdf::{PdfDocument, PdfError, PdfFit, PdfView};
pub use danmo_sheet::{CellValue, SheetView, Workbook};
pub use danmo_shell_egui::{
    inspector_callout, inspector_empty, inspector_kv, inspector_list, inspector_section,
    inspector_stack, CommandPalette, CommandPaletteState, Composer, ComposerResult, Inspector,
    MessageBubble, MessageRole, PrefForm, PrefFormState, PrefPane, ToolCard, ToolCardResult,
    ToolStatus,
};
pub use danmo_slides::{Presentation, SlidesView};
pub use danmo_ui_core::motion;
pub use danmo_ui_core::{
    Command, CommandId, CommandRegistry, Icon, Keybinding, Platform, TestId, TextRole, Theme,
    ThemeMode, ThemePreset,
};
pub use danmo_ui_egui::{
    apply_theme, install, menu_button, menu_item, menu_separator, theme, virtual_list, ActionCard,
    AppBar, Badge, Button, ButtonVariant, Card, Checkbox, CheckboxGroup, ColSpan, Collapse,
    ColorPicker, ControlSize, CountBadge, DateTimeField, DateTimeKind, Dialog, Divider, Drawer,
    DrawerSide, EmptyState, IconButton, InputNumber, ListRow, MenuButton, Notice, PillTabs,
    PillTabsSize, Progress, RadioGroup, RangeSlider, RangeValue, Row, SectionTabs, Segmented,
    Select, Skeleton, Slider, Spinner, SplitPane, Stack, StackDirection, StatusDot, Switch,
    TabItem, Table, TableColumn, Tabs, TextInput, ThemeExt, ToastHost, Tone, Tooltip, TreeItem,
    TreeState,
};
pub use danmo_word::{WordBlock, WordDocument, WordView};

/// Everything needed in a typical application.
pub mod prelude {
    pub use crate::{
        apply_theme, inspector_callout, inspector_empty, inspector_kv, inspector_list,
        inspector_section, inspector_stack, install, menu_button, menu_item, menu_separator, theme,
        virtual_list, ActionCard, AppBar, Badge, Button, ButtonVariant, Card, Checkbox,
        CheckboxGroup, CodeView, ColSpan, Collapse, ColorPicker, Command, CommandId,
        CommandPalette, CommandPaletteState, CommandRegistry, Composer, ControlSize, CountBadge,
        DateTimeField, DateTimeKind, DiffMode, DiffStats, DiffView, Divider, Drawer, DrawerSide,
        EmptyState, Icon, IconButton, InputNumber, Inspector, Keybinding, Language, ListRow,
        MarkdownView, MenuButton, MessageBubble, MessageRole, Notice, PdfView, PillTabs,
        PillTabsSize, PrefForm, PrefFormState, PrefPane, Progress, RadioGroup, RangeSlider,
        RangeValue, Row, SectionTabs, Segmented, Select, SheetView, Skeleton, Slider, SlidesView,
        SplitPane, Stack, StackDirection, Switch, TabItem, Table, TableColumn, Tabs, TextInput,
        TextRole, Theme, ThemeExt, ThemeMode, ThemePreset, ToastHost, Tone, ToolCard,
        ToolCardResult, ToolStatus, Tooltip, TreeItem, TreeState, WordView,
    };
}

/// Document crates, re-exported so products do not depend on each surface
/// crate directly.
pub use danmo_code_view as code_view;
pub use danmo_document_core as document;
pub use danmo_markdown as markdown;
pub use danmo_pdf as pdf;
pub use danmo_sheet as sheet;
pub use danmo_shell_egui as shell;
pub use danmo_slides as slides;
pub use danmo_ui_core as core;
pub use danmo_ui_egui as widgets;
pub use danmo_word as word;
