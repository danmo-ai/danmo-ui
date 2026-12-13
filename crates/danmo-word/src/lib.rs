//! Read-only Word (docx) surface on top of BetterOffice's native DOCX engine.
//!
//! The engine parses the package, lays the document out once and keeps the
//! display list, so the page count and page sizes are known without rendering
//! and a page costs a raster rather than a whole new layout. This crate keeps a
//! text model for statistics and copy, and paints pages as egui textures.

mod engine;

use std::collections::HashMap;

use egui::{
    Color32, CornerRadius, RichText, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2,
};

use betteroffice_docx::{Document, Paragraph};

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::Icon;
use danmo_ui_egui::{
    menu_item, ribbon_action, ribbon_divider, ribbon_group, ribbon_toggle, theme, Button,
    ControlSize, IconButton, MenuButton,
};

use engine::WordEngine;

/// A4 portrait, used if the engine reports no page geometry.
const DEFAULT_ASPECT: f32 = 0.7727;

/// Rendered pages kept as GPU textures; a re-visited page renders again.
const MAX_CACHED_PAGES: usize = 32;

#[derive(Debug)]
pub struct WordError(pub String);

impl std::fmt::Display for WordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WordError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordBlock {
    Heading {
        level: u8,
        runs: Vec<WordRun>,
    },
    Paragraph {
        runs: Vec<WordRun>,
        bullet: Option<u8>,
    },
    Table {
        rows: Vec<Vec<Vec<WordRun>>>,
    },
    Rule,
}

impl WordBlock {
    pub fn plain_text(&self) -> String {
        match self {
            Self::Heading { runs, .. } | Self::Paragraph { runs, .. } => runs_text(runs),
            Self::Table { rows } => rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| runs_text(cell))
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Rule => String::new(),
        }
    }
}

fn runs_text(runs: &[WordRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

/// A paragraph as the edit API indexes it: `index` is what
/// `set_paragraph_text`, `format_paragraph` and friends take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordParagraphInfo {
    pub index: usize,
    pub text: String,
    pub style: Option<String>,
    pub level: Option<u8>,
}

/// A laid-out document: the engine's display list plus the text view of the body.
pub struct WordDocument {
    blocks: Vec<WordBlock>,
    title: String,
    tables: usize,
    engine: WordEngine,
    text: Document,
    source: Vec<u8>,
}

impl WordDocument {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, WordError> {
        let engine = WordEngine::open(&bytes).map_err(WordError)?;
        let text = Document::open(&bytes).map_err(|error| WordError(error.to_string()))?;
        let blocks = build_blocks(&text);
        let title = blocks
            .iter()
            .find_map(|block| match block {
                WordBlock::Heading { level: 0, runs } => Some(runs_text(runs).trim().to_owned()),
                _ => None,
            })
            .or_else(|| {
                blocks
                    .iter()
                    .map(WordBlock::plain_text)
                    .find(|text| !text.trim().is_empty())
            })
            .unwrap_or_else(|| "Word".to_owned());
        let tables = text.structure().body_tables;
        Ok(Self {
            blocks,
            title,
            tables,
            engine,
            text,
            source: bytes,
        })
    }

    /// The bytes this document was opened from, edited content included.
    pub fn source(&self) -> &[u8] {
        &self.source
    }

    /// The edited document as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, WordError> {
        Ok(self.source.clone())
    }

    /// A page's size in CSS pixels.
    pub fn page_size(&self, page: usize) -> (f32, f32) {
        self.engine
            .pages()
            .get(page)
            .map(|size| (size.width, size.height))
            .unwrap_or((816.0, 1056.0))
    }

    /// The index in `paragraphs()` of the paragraph under a point on a page,
    /// in CSS pixels.
    pub fn paragraph_at(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        let key = self.engine.paragraph_key_at(page, x, y)?;
        let ordinal = key.strip_prefix("body:p")?.parse::<usize>().ok()?;
        let paragraph = self
            .text
            .body()
            .content
            .iter()
            .filter_map(|block| match block {
                betteroffice_docx::BlockContent::Paragraph(paragraph) => Some(paragraph.as_ref()),
                _ => None,
            })
            .nth(ordinal)?;
        self.text
            .paragraphs()
            .iter()
            .position(|candidate| std::ptr::eq(*candidate, paragraph))
    }

    /// A paragraph's text as the text model holds it.
    pub fn paragraph_text(&self, index: usize) -> Option<String> {
        self.text
            .paragraphs()
            .get(index)
            .map(|paragraph| betteroffice_docx::get_paragraph_text(paragraph))
    }

    /// Every paragraph the edit API can address, in index order, with the
    /// style and heading level the model carries.
    pub fn paragraph_entries(&self) -> Vec<WordParagraphInfo> {
        self.text
            .paragraphs()
            .into_iter()
            .enumerate()
            .map(|(index, paragraph)| WordParagraphInfo {
                index,
                text: betteroffice_docx::get_paragraph_text(paragraph),
                style: paragraph
                    .formatting
                    .as_ref()
                    .and_then(|formatting| formatting.style_id.clone()),
                level: paragraph_level(paragraph),
            })
            .collect()
    }

    /// Bold, italic and alignment for one paragraph, written through the model.
    pub fn format_paragraph(
        &mut self,
        index: usize,
        bold: Option<bool>,
        italic: Option<bool>,
        alignment: Option<&'static str>,
    ) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen < index {
                    seen += 1;
                    continue;
                }
                let paragraph = std::sync::Arc::make_mut(paragraph);
                if let Some(alignment) = alignment {
                    paragraph
                        .formatting
                        .get_or_insert_with(Default::default)
                        .alignment = Some(alignment.to_owned());
                }
                for content in &mut paragraph.content {
                    if let betteroffice_docx::ParagraphContent::Inline(node) = content {
                        let betteroffice_docx::InlineNode::Run(run) = node else {
                            continue;
                        };
                        let formatting = run.formatting.get_or_insert_with(Default::default);
                        if let Some(bold) = bold {
                            formatting.bold = Some(bold);
                        }
                        if let Some(italic) = italic {
                            formatting.italic = Some(italic);
                        }
                    }
                }
                break;
            }
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Set a paragraph's style (`Normal`, `Title`, `Heading1` …).
    pub fn set_paragraph_style(&mut self, index: usize, style: &str) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut found = None;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen == index {
                    found = Some(paragraph);
                    break;
                }
                seen += 1;
            }
            let Some(paragraph) = found else {
                return Err(WordError("段落不存在".to_owned()));
            };
            let paragraph = std::sync::Arc::make_mut(paragraph);
            paragraph
                .formatting
                .get_or_insert_with(Default::default)
                .style_id = Some(style.to_owned());
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Insert a paragraph before or after `index`.
    pub fn insert_paragraph(
        &mut self,
        index: usize,
        before: bool,
        text: &str,
    ) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut at = None;
            for (position, block) in model.body.content.iter().enumerate() {
                if matches!(block, betteroffice_docx::BlockContent::Paragraph(_)) {
                    if seen == index {
                        at = Some(position);
                        break;
                    }
                    seen += 1;
                }
            }
            let Some(position) = at else {
                return Err(WordError("段落不存在".to_owned()));
            };
            let paragraph: betteroffice_docx::Paragraph =
                serde_json::from_value(serde_json::json!({
                    "type": "paragraph",
                    "content": [{
                        "type": "run",
                        "content": [{ "type": "text", "text": text }]
                    }]
                }))
                .map_err(|error| WordError(error.to_string()))?;
            model.body.content.insert(
                if before { position } else { position + 1 },
                betteroffice_docx::BlockContent::Paragraph(std::sync::Arc::new(paragraph)),
            );
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Delete a paragraph; the body always keeps at least one.
    pub fn delete_paragraph(&mut self, index: usize) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut at = None;
            let mut paragraphs = 0usize;
            for (position, block) in model.body.content.iter().enumerate() {
                if matches!(block, betteroffice_docx::BlockContent::Paragraph(_)) {
                    paragraphs += 1;
                    if seen == index {
                        at = Some(position);
                    }
                    seen += 1;
                }
            }
            if paragraphs <= 1 {
                return Err(WordError("至少保留一个段落".to_owned()));
            }
            let Some(position) = at else {
                return Err(WordError("段落不存在".to_owned()));
            };
            model.body.content.remove(position);
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Replace a paragraph's text through the engine, then lay the document out again.
    pub fn set_paragraph_text(&mut self, index: usize, text: &str) -> Result<(), WordError> {
        self.text
            .replace_paragraph_text_at(index, text)
            .map_err(|error| WordError(error.to_string()))?;
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    fn reload(&mut self, bytes: Vec<u8>) -> Result<(), WordError> {
        self.engine = WordEngine::open(&bytes).map_err(WordError)?;
        self.text = Document::open(&bytes).map_err(|error| WordError(error.to_string()))?;
        self.blocks = build_blocks(&self.text);
        self.tables = self.text.structure().body_tables;
        self.title = self
            .blocks
            .iter()
            .find_map(|block| match block {
                WordBlock::Heading { level: 0, runs } => Some(runs_text(runs).trim().to_owned()),
                _ => None,
            })
            .or_else(|| {
                self.blocks
                    .iter()
                    .map(WordBlock::plain_text)
                    .find(|text| !text.trim().is_empty())
            })
            .unwrap_or_else(|| "Word".to_owned());
        self.source = bytes;
        Ok(())
    }

    pub fn blocks(&self) -> &[WordBlock] {
        &self.blocks
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn plain_text(&self) -> String {
        self.blocks
            .iter()
            .map(WordBlock::plain_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Count words is not meaningful for CJK; expose non-empty block count.
    pub fn block_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|block| !block.plain_text().is_empty())
            .count()
    }

    pub fn table_count(&self) -> usize {
        self.tables
    }

    /// Pages the engine laid out; known as soon as the document opens.
    pub fn page_count(&self) -> usize {
        self.engine.page_count().max(1)
    }

    /// The page's width over height, for sizing it before it is rendered.
    pub fn page_aspect(&self, page: usize) -> f32 {
        self.engine
            .pages()
            .get(page)
            .filter(|size| size.width > 0.0 && size.height > 0.0)
            .map(|size| size.width / size.height)
            .unwrap_or(DEFAULT_ASPECT)
    }

    /// Rasterize one zero-based page at `scale` (1.0 is 96 dpi).
    pub fn render_page(&self, page: usize, scale: f32) -> Result<(Vec<u8>, u32, u32), WordError> {
        self.engine.render(page, scale).map_err(WordError)
    }
}

fn build_blocks(document: &Document) -> Vec<WordBlock> {
    document
        .paragraphs()
        .into_iter()
        .filter_map(|paragraph| {
            let text = betteroffice_docx::get_paragraph_text(paragraph);
            let text = text.trim_end();
            if text.trim().is_empty() {
                return None;
            }
            let runs = vec![WordRun {
                text: text.to_owned(),
                bold: paragraph_level(paragraph).is_some(),
                italic: false,
                strike: false,
            }];
            Some(match paragraph_level(paragraph) {
                Some(level) => WordBlock::Heading { level, runs },
                None => WordBlock::Paragraph { runs, bullet: None },
            })
        })
        .collect()
}

fn paragraph_level(paragraph: &Paragraph) -> Option<u8> {
    let formatting = paragraph.formatting.as_ref()?;
    if let Some(level) = formatting.style_id.as_deref().and_then(heading_level) {
        return Some(level);
    }
    formatting
        .outline_level
        .map(|level| (level.round().max(0.0) as u8).saturating_add(1).min(9))
}

fn heading_level(style: &str) -> Option<u8> {
    let style = style.trim().to_ascii_lowercase().replace(' ', "");
    if style == "title" {
        return Some(0);
    }
    let level = style
        .strip_prefix("heading")
        .or_else(|| style.strip_prefix("h"))
        .and_then(|rest| rest.parse::<u8>().ok())?;
    (1..=9).contains(&level).then_some(level)
}

/// The paragraph being edited, with the text the editor holds.
struct WordEditing {
    index: usize,
    buffer: String,
    focus: bool,
}

pub struct WordView {
    document: WordDocument,
    meta: DocumentMeta,
    zoom: f32,
    pages: HashMap<(usize, u32), TextureHandle>,
    /// Insertion order of `pages`, oldest first.
    order: Vec<(usize, u32)>,
    rendered_this_frame: bool,
    render_error: Option<String>,
    editing: Option<WordEditing>,
    dirty: bool,
    selected_paragraph: Option<usize>,
    bold: bool,
    italic: bool,
}

impl WordView {
    pub fn new(document: WordDocument) -> Self {
        let title = document.title().to_owned();
        Self {
            document,
            meta: DocumentMeta {
                id: danmo_document_core::DocumentId::new(title.clone()),
                title,
                kind: DocumentKind::Word,
                capabilities: DocumentCapabilities {
                    read: true,
                    edit: true,
                    save: true,
                    save_copy: true,
                    search: false,
                    selection: false,
                    export: true,
                    toc: false,
                },
                save_policy: SavePolicy::Editable,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            zoom: 1.0,
            pages: HashMap::new(),
            order: Vec::new(),
            rendered_this_frame: false,
            render_error: None,
            editing: None,
            dirty: false,
            selected_paragraph: None,
            bold: false,
            italic: false,
        }
    }

    /// Read-only document chrome: pagination, zoom and copy stay available,
    /// while selection/editing and the formatting ribbon are disabled.
    pub fn read_only(mut self) -> Self {
        self.meta.save_policy = SavePolicy::ReadOnly;
        self.meta.capabilities.edit = false;
        self.meta.capabilities.save = false;
        self.meta.capabilities.save_copy = false;
        self.selected_paragraph = None;
        self.editing = None;
        self
    }

    fn editable(&self) -> bool {
        self.meta.capabilities.edit && self.meta.save_policy.allows_write_back()
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, WordError> {
        Ok(Self::new(WordDocument::from_bytes(bytes)?))
    }

    pub fn document(&self) -> &WordDocument {
        &self.document
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.6, 2.0);
    }

    pub fn page_count(&self) -> usize {
        self.document.page_count()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if self.editable() {
            self.handle_shortcuts(ui);
        }
        self.rendered_this_frame = false;
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                        self.zoom = (self.zoom - 0.1).max(0.6);
                    }
                    ui.label(
                        RichText::new(format!("{:.0}%", self.zoom * 100.0))
                            .size(12.0)
                            .monospace()
                            .color(theme.palette.label_secondary),
                    );
                    if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                        self.zoom = (self.zoom + 0.1).min(2.0);
                    }
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "{} 页 · {} 个段落 · {} 个表格 · {}",
                            self.document.page_count(),
                            self.document.block_count(),
                            self.document.table_count(),
                            if self.editable() {
                                "可编辑"
                            } else {
                                "只读"
                            }
                        ))
                        .size(11.5)
                        .color(theme.palette.label_tertiary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::new("复制全文")
                            .icon(Icon::Copy)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            ui.ctx().copy_text(self.document.plain_text());
                        }
                    });
                });
            });
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(ui.min_rect().left(), ui.cursor().top() - 1.0),
                egui::Vec2::new(ui.available_width(), 1.0),
            ),
            CornerRadius::ZERO,
            theme.palette.border_hairline,
        );
        if self.editable() {
            self.show_ribbon(ui);
        }

        if let Some(error) = &self.render_error {
            egui::Frame::new()
                .fill(theme.palette.bg_page)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("无法渲染文档：{error}"))
                            .size(12.5)
                            .color(theme.palette.danger),
                    );
                });
            return;
        }

        let scale = (self.zoom * ui.ctx().pixels_per_point()).clamp(0.2, 4.0);
        let page_width = (760.0 * self.zoom).min((ui.available_width() - 32.0).max(240.0));
        let mut awaiting_render = false;
        ScrollArea::vertical()
            .id_salt("danmo-word-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(18.0);
                for page in 0..self.document.page_count() {
                    let height = page_width / self.document.page_aspect(page).max(0.2);
                    ui.horizontal_top(|ui| {
                        ui.add_space(((ui.available_width() - page_width) / 2.0).max(8.0));
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(page_width, height), Sense::click());
                        ui.painter().rect_filled(
                            rect.expand(1.0),
                            CornerRadius::same(3),
                            theme.palette.shadow,
                        );
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(2), Color32::WHITE);
                        if !ui.is_rect_visible(rect) {
                            return;
                        }
                        match self.ensure_page(ui.ctx(), page, scale) {
                            Some(texture) => {
                                ui.painter().image(
                                    texture.id(),
                                    rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::Pos2::new(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            }
                            None => {
                                awaiting_render = true;
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("正在排版第 {} 页…", page + 1),
                                    theme.font_id(danmo_ui_core::TextRole::Caption),
                                    theme.palette.label_tertiary,
                                );
                            }
                        }
                        if self.editable() && response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (page_w, page_h) = self.document.page_size(page);
                                let x = (pos.x - rect.left()) / rect.width() * page_w;
                                let y = (pos.y - rect.top()) / rect.height() * page_h;
                                if let Some(index) = self.document.paragraph_at(page, x, y) {
                                    self.selected_paragraph = Some(index);
                                    if let Some(text) = self.document.paragraph_text(index) {
                                        self.editing = Some(WordEditing {
                                            index,
                                            buffer: text,
                                            focus: true,
                                        });
                                    }
                                }
                            }
                        }
                    });
                    ui.add_space(16.0);
                }
                ui.add_space(32.0);
            });

        if self.editable() {
            self.show_editor(ui);
        }

        if awaiting_render || self.rendered_this_frame {
            ui.ctx().request_repaint();
        }
    }

    /// Common shortcuts: bold, italic and copy on the selected paragraph.
    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (bold, italic, copy) = ui.input(|input| {
            let command = input.modifiers.command;
            (
                command && input.key_pressed(egui::Key::B),
                command && input.key_pressed(egui::Key::I),
                command && input.key_pressed(egui::Key::C),
            )
        });
        let Some(index) = self.selected_paragraph else {
            return;
        };
        if copy {
            if let Some(text) = self.document.paragraph_text(index) {
                ui.ctx().copy_text(text);
            }
            return;
        }
        if bold || italic {
            let (next_bold, next_italic) = (
                if bold { Some(!self.bold) } else { None },
                if italic { Some(!self.italic) } else { None },
            );
            if bold {
                self.bold = !self.bold;
            }
            if italic {
                self.italic = !self.italic;
            }
            match self
                .document
                .format_paragraph(index, next_bold, next_italic, None)
            {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
    }

    /// The formatting ribbon, in the native viewer's groups.
    fn show_ribbon(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut bold = None;
        let mut italic = None;
        let mut alignment = None;
        let mut style: Option<&'static str> = None;
        let mut insert: Option<(bool, String)> = None;
        let mut delete = false;
        let selected = self.selected_paragraph;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ribbon_group(ui, "历史", |ui| {
                        ribbon_action(ui, Icon::Undo, "撤销", false);
                        ribbon_action(ui, Icon::Redo, "恢复", false);
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "字体", |ui| {
                        let enabled = selected.is_some();
                        if enabled && ribbon_toggle(ui, Icon::Bold, "加粗", self.bold) {
                            bold = Some(!self.bold);
                        } else if !enabled {
                            ribbon_toggle(ui, Icon::Bold, "加粗", self.bold);
                        }
                        if enabled && ribbon_toggle(ui, Icon::Italic, "倾斜", self.italic) {
                            italic = Some(!self.italic);
                        } else if !enabled {
                            ribbon_toggle(ui, Icon::Italic, "倾斜", self.italic);
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "文本", |ui| {
                        let enabled = selected.is_some();
                        for (icon, label, value) in [
                            (Icon::AlignLeft, "左对齐", "left"),
                            (Icon::AlignCenter, "居中", "center"),
                            (Icon::AlignRight, "右对齐", "right"),
                        ] {
                            if enabled && ribbon_action(ui, icon, label, true) {
                                alignment = Some(value);
                            } else if !enabled {
                                ribbon_action(ui, icon, label, false);
                            }
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_divider(ui);
                    ribbon_group(ui, "样式", |ui| {
                        MenuButton::new("段落样式")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, value) in [
                                    ("正文", "Normal"),
                                    ("标题 1", "Heading1"),
                                    ("标题 2", "Heading2"),
                                    ("标题 3", "Heading3"),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        style = Some(value);
                                    }
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "段落", |ui| {
                        MenuButton::new("段落操作")
                            .icon(Icon::Plus)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "在上方插入段落", None, None, false).clicked()
                                {
                                    insert = Some((true, String::new()));
                                }
                                if menu_item(ui, "在下方插入段落", None, None, false).clicked()
                                {
                                    insert = Some((false, String::new()));
                                }
                                if menu_item(ui, "删除段落", None, None, false).clicked() {
                                    delete = true;
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "插入", |ui| {
                        ribbon_action(ui, Icon::File, "图片", false);
                        ribbon_action(ui, Icon::Grid, "表格", false);
                    });
                    if self.dirty {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("已修改")
                                    .size(10.5)
                                    .color(theme.palette.accent),
                            );
                        });
                    }
                });
            });

        if let Some(index) = selected {
            if let Some(value) = style {
                match self.document.set_paragraph_style(index, value) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some((before, text)) = insert {
                match self.document.insert_paragraph(index, before, &text) {
                    Ok(()) => {
                        self.selected_paragraph = Some(if before { index } else { index + 1 });
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if delete {
                match self.document.delete_paragraph(index) {
                    Ok(()) => {
                        let count = self.document.block_count();
                        self.selected_paragraph = (count > 0).then_some(index.min(count - 1));
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if bold.is_some() || italic.is_some() || alignment.is_some() {
                if let Some(value) = bold {
                    self.bold = value;
                }
                if let Some(value) = italic {
                    self.italic = value;
                }
                match self
                    .document
                    .format_paragraph(index, bold, italic, alignment)
                {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut editing) = self.editing.take() else {
            return;
        };
        let theme = theme(ui.ctx());
        let mut buffer = std::mem::take(&mut editing.buffer);
        let mut commit = false;
        let mut cancel = false;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("编辑段落")
                            .size(11.5)
                            .color(theme.palette.label_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        commit = Button::new("提交")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                        cancel = Button::new("取消")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                    });
                });
                let response = ui.add(
                    egui::TextEdit::multiline(&mut buffer)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                if editing.focus {
                    response.request_focus();
                    editing.focus = false;
                }
                if ui.input(|input| input.key_pressed(egui::Key::Enter) && input.modifiers.command)
                {
                    commit = true;
                }
            });
        editing.buffer = buffer;
        if commit {
            self.editing = Some(editing);
            self.commit();
        } else if !cancel {
            self.editing = Some(editing);
        }
    }

    /// Commit the open paragraph editor and lay the document out again.
    pub fn commit(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        match self
            .document
            .set_paragraph_text(editing.index, &editing.buffer)
        {
            Ok(()) => {
                self.dirty = true;
                self.pages.clear();
                self.order.clear();
                self.render_error = None;
            }
            Err(error) => self.render_error = Some(error.to_string()),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The edited document as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, WordError> {
        Ok(self.document.source().to_vec())
    }

    /// The page's texture, rendering it if this frame still has budget.
    fn ensure_page(
        &mut self,
        ctx: &egui::Context,
        page: usize,
        scale: f32,
    ) -> Option<TextureHandle> {
        let bucket = (scale * 10.0).round() as u32;
        if let Some(texture) = self.pages.get(&(page, bucket)) {
            return Some(texture.clone());
        }
        if self.rendered_this_frame {
            return None;
        }
        self.rendered_this_frame = true;
        match self.document.render_page(page, scale) {
            Ok((pixels, width, height)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &pixels,
                );
                let texture = ctx.load_texture(
                    format!("danmo-word-page-{page}-{bucket}"),
                    image,
                    TextureOptions::LINEAR,
                );
                self.pages.insert((page, bucket), texture.clone());
                self.order.push((page, bucket));
                while self.order.len() > MAX_CACHED_PAGES {
                    let oldest = self.order.remove(0);
                    self.pages.remove(&oldest);
                }
                Some(texture)
            }
            Err(error) => {
                self.render_error = Some(error.to_string());
                None
            }
        }
    }
}

impl DocumentView for WordView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }

    fn show(&mut self, ui: &mut Ui) {
        WordView::show(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

    #[test]
    fn parses_paragraphs_headings_and_tables() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.title(), "Danmo UI 文档 Surface");
        assert!(document.table_count() >= 1);
        assert!(document.plain_text().contains("Native UI"));
        assert!(document.plain_text().contains("Phase 2"));
    }

    #[test]
    fn lays_out_and_renders_pages() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.page_count(), 1);
        let (pixels, width, height) = document.render_page(0, 1.0).expect("render page");
        assert!(width > 600 && height > 800);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        assert!((document.page_aspect(0) - width as f32 / height as f32).abs() < 0.02);
    }

    #[test]
    fn edits_a_paragraph_through_the_engine() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = (40..800)
            .step_by(16)
            .flat_map(|x| (40..1000).step_by(8).map(move |y| (x as f32, y as f32)))
            .find_map(|(x, y)| document.paragraph_at(0, x, y))
            .expect("a paragraph under the page");
        document
            .set_paragraph_text(index, "改过的段落")
            .expect("edit paragraph");
        assert!(document.plain_text().contains("改过的段落"));
        assert!(!document.save_bytes().expect("save").is_empty());
    }

    #[test]
    fn formats_a_paragraph_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .format_paragraph(0, Some(true), Some(true), Some("center"))
            .expect("format");
        let paragraphs = document.text.paragraphs();
        let first = paragraphs.first().expect("paragraph");
        assert_eq!(
            first.formatting.as_ref().and_then(|f| f.alignment.clone()),
            Some("center".to_owned())
        );
        document.render_page(0, 0.5).expect("render after format");
    }

    #[test]
    fn styles_and_paragraph_edits_persist() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .set_paragraph_style(1, "Heading1")
            .expect("set style");
        assert_eq!(
            document.text.paragraphs()[1]
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.style_id.clone()),
            Some("Heading1".to_owned())
        );
        let before = document.text.paragraphs().len();
        document
            .insert_paragraph(0, false, "新插入段落")
            .expect("insert");
        assert_eq!(document.text.paragraphs().len(), before + 1);
        assert!(document.plain_text().contains("新插入段落"));
        document.delete_paragraph(1).expect("delete");
        assert_eq!(document.text.paragraphs().len(), before);
        document.render_page(0, 0.5).expect("render after edits");
    }

    #[test]
    fn heading_levels_are_detected() {
        assert_eq!(heading_level("Title"), Some(0));
        assert_eq!(heading_level("Heading1"), Some(1));
        assert_eq!(heading_level("Heading2"), Some(2));
        assert_eq!(heading_level("Normal"), None);
    }

    #[test]
    fn view_reports_read_only_meta() {
        let view = WordView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().kind, DocumentKind::Word);
        assert_eq!(view.meta().save_policy, SavePolicy::Editable);
        assert_eq!(view.page_count(), 1);
        let read_only = WordView::from_bytes(SAMPLE.to_vec())
            .expect("view")
            .read_only();
        assert_eq!(read_only.meta().save_policy, SavePolicy::ReadOnly);
        assert!(!read_only.meta().capabilities.edit);
    }
}
