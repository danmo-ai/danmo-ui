//! Markdown document surface.
//!
//! Rendering is native egui: headings, prose, lists, quotes, tables, fenced
//! code and task lists. Search highlighting and a table of contents are part of
//! the surface, and images use a bounded texture cache with host-provided
//! remote loading, failure fallbacks and retry.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{
    pos2, Align, Color32, CornerRadius, FontId, Label, Layout, Rect, ScrollArea, Sense, Stroke,
    TextEdit, TextFormat, Ui, Vec2,
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

mod code_block;
mod image_cache;
mod inline_bg;
mod math;
mod mermaid;
mod selection;
pub use selection::{MarkdownSelection, TextPosition};

use image_cache::ImageCache;

use danmo_document_core::{DocumentKind, DocumentMeta, DocumentView, EngineSnapshot};
use danmo_ui_core::{Icon, TextRole, Theme};
use danmo_ui_egui::{rich_text, Button, ControlSize, ThemeExt};

/// Host-provided image loader. The host decides how to fetch or decode; the
/// Markdown surface caches the resulting texture (bounded LRU) and keeps
/// failures bounded for fallbacks and retry.
pub type ImageLoader = Arc<dyn Fn(&str) -> Option<egui::ColorImage> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageFailure {
    NoLoader,
    RemoteFailed,
    NotFound,
    DecodeFailed,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
    pub anchor: String,
}

#[derive(Clone, Copy, Debug)]
pub struct MarkdownOptions {
    pub max_width: Option<f32>,
    pub line_height: Option<f32>,
    /// Render a partially written document: close unclosed fences and draw a caret.
    pub streaming: bool,
    /// Let labels participate in egui's cross-label text selection.
    pub selectable: bool,
    /// Narrow-panel typography: 13/20 prose and one step smaller headings.
    pub compact: bool,
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        Self {
            max_width: None,
            line_height: None,
            streaming: false,
            selectable: true,
            compact: false,
        }
    }
}

pub struct MarkdownView {
    source: String,
    toc: Vec<TocEntry>,
    search: String,
    search_hits: usize,
    search_index: usize,
    scroll_to_match: bool,
    scroll_to_heading: Option<usize>,
    options: MarkdownOptions,
    meta: DocumentMeta,
    base_dir: Option<PathBuf>,
    images: ImageCache,
    image_loader: Option<ImageLoader>,
    ctx: Option<egui::Context>,
    selection: selection::SelectionModel,
}

impl MarkdownView {
    pub fn new(source: impl Into<String>) -> Self {
        let source = source.into();
        let toc = parse_toc(&source);
        Self {
            source,
            toc,
            search: String::new(),
            search_hits: 0,
            search_index: 0,
            scroll_to_match: false,
            scroll_to_heading: None,
            options: MarkdownOptions::default(),
            meta: DocumentMeta::new("markdown", "Markdown", DocumentKind::Markdown),
            base_dir: None,
            images: ImageCache::default(),
            image_loader: None,
            ctx: None,
            selection: selection::SelectionModel::default(),
        }
    }

    /// Base directory for resolving relative image paths.
    pub fn with_base_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.base_dir = Some(directory.into());
        self
    }

    pub fn base_dir(&self) -> Option<&Path> {
        self.base_dir.as_deref()
    }

    /// Resolve remote images through a host callback. The loader runs at most
    /// once per URL; failures are cached for the lifetime of the view.
    pub fn with_image_loader(mut self, loader: ImageLoader) -> Self {
        self.image_loader = Some(loader);
        self
    }

    /// Drop decoded textures and cached failures, for example after the host\'s
    /// image source or offline state changed.
    pub fn clear_image_cache(&mut self) {
        self.images.clear();
    }

    pub fn with_title(source: impl Into<String>, title: impl Into<String>) -> Self {
        let mut view = Self::new(source);
        view.meta.title = title.into();
        view
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
        self.toc = parse_toc(&self.source);
        self.selection.clear();
    }

    pub fn toc(&self) -> &[TocEntry] {
        &self.toc
    }

    pub fn set_search(&mut self, query: impl Into<String>) {
        let query = query.into();
        if query == self.search {
            return;
        }
        self.search = query;
        self.search_index = 0;
        self.search_hits = 0;
        self.scroll_to_match = !self.search.is_empty();
    }

    /// Index of the current match (0-based) among the rendered hits.
    pub fn search_index(&self) -> usize {
        self.search_index
    }

    /// Jump to the next match, wrapping at the end.
    pub fn search_next(&mut self) {
        if self.search_hits == 0 {
            return;
        }
        self.search_index = (self.search_index + 1) % self.search_hits;
        self.scroll_to_match = true;
    }

    /// Jump to the previous match, wrapping at the start.
    pub fn search_prev(&mut self) {
        if self.search_hits == 0 {
            return;
        }
        self.search_index = if self.search_index == 0 {
            self.search_hits - 1
        } else {
            self.search_index - 1
        };
        self.scroll_to_match = true;
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn search_hits(&self) -> usize {
        self.search_hits
    }

    pub fn options(mut self, options: MarkdownOptions) -> Self {
        self.options = options;
        self
    }

    /// Render a document that is still being written.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.options.streaming = streaming;
        self
    }

    pub fn set_streaming(&mut self, streaming: bool) {
        self.options.streaming = streaming;
    }

    /// Enable cross-label text selection (default on).
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.options.selectable = selectable;
        self
    }

    /// Use denser prose and heading metrics in narrow side panels.
    pub fn compact(mut self, compact: bool) -> Self {
        self.options.compact = compact;
        self
    }

    /// Character-level selection text from the independent selection model.
    pub fn selected_text(&self) -> Option<String> {
        self.selection.selected_text()
    }

    /// Whether the surface currently holds a non-empty text selection.
    pub fn has_selection(&self) -> bool {
        self.selected_text().is_some()
    }

    /// Independent anchor/focus selection state, when a range is selected.
    pub fn selection_state(&self) -> Option<MarkdownSelection> {
        self.selection.selection()
    }

    /// Independent insertion-point (IP) cursor, collapsed click or selection focus.
    pub fn insertion_point(&self) -> Option<TextPosition> {
        self.selection.insertion_point()
    }

    /// Clear the current selection, caret and captured text.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Copy the captured selection to the clipboard. Returns `true` when text was copied.
    pub fn copy_selection(&mut self) -> bool {
        let Some(text) = self.selected_text() else {
            return false;
        };
        if let Some(ctx) = &self.ctx {
            ctx.copy_text(text);
            return true;
        }
        false
    }

    pub fn scroll_to_heading(&mut self, index: usize) {
        self.scroll_to_heading = Some(index);
    }

    pub fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    /// Table of contents. Returns the heading index that was clicked.
    pub fn show_toc(&mut self, ui: &mut Ui) -> Option<usize> {
        let theme = ui.danmo_theme();
        let mut clicked = None;
        if self.toc.is_empty() {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_tertiary,
                "本文档没有标题",
            ));
            return None;
        }
        for (index, entry) in self.toc.iter().enumerate() {
            let indent = (entry.level.saturating_sub(1) as f32) * 12.0;
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(theme.radius.button),
                    theme.palette.surface_inset_hover,
                );
            }
            let galley = ui.painter().layout_no_wrap(
                entry.title.clone(),
                theme.font_id(if entry.level <= 2 {
                    TextRole::Nav
                } else {
                    TextRole::Caption
                }),
                if entry.level <= 2 {
                    theme.palette.label_secondary
                } else {
                    theme.palette.label_tertiary
                },
            );
            let clipped = ui.painter().with_clip_rect(rect.shrink(4.0));
            clipped.galley(
                egui::Pos2::new(
                    rect.left() + 8.0 + indent,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                theme.palette.label_secondary,
            );
            if response.clicked() {
                self.scroll_to_heading = Some(index);
                clicked = Some(index);
            }
        }
        clicked
    }

    /// Reading mode.
    pub fn show(&mut self, ui: &mut Ui) {
        self.search_hits = 0;
        self.ctx = Some(ui.ctx().clone());
        self.selection
            .process_input(ui.ctx(), self.options.selectable);
        let selection_view = self.selection.view();
        let theme = ui.danmo_theme();
        let reading = theme.spacing.reading_width;
        let width = self
            .options
            .max_width
            .unwrap_or(reading)
            .min(ui.available_width());
        let mut render_options = self.options;
        if !render_options.compact && ui.available_width() < danmo_ui_core::spec::layout::COMPACT {
            render_options.compact = true;
        }

        let source = if self.options.streaming {
            prepare_streaming(&self.source)
        } else {
            self.source.clone()
        };
        let mut events = Parser::new_ext(&source, options()).peekable();
        let current_match = (!self.search.is_empty()).then_some(self.search_index);
        let mut state = RenderState::new(
            theme,
            self.search.clone(),
            render_options,
            self.toc.clone(),
            self.scroll_to_heading.take(),
            width,
            self.base_dir.clone(),
            std::mem::take(&mut self.images),
            self.image_loader.clone(),
            current_match,
            self.scroll_to_match,
            selection_view,
        );

        ui.scope(|ui| {
            ui.set_max_width(width);
            #[allow(clippy::while_let_on_iterator)]
            while let Some(event) = events.next() {
                state.handle(ui, event, &mut events);
            }
            if self.options.streaming {
                ui.add_space(2.0);
                ui.label(rich_text(&theme, TextRole::Mono, theme.palette.accent, "▍"));
            }
        });
        self.search_hits = state.hits;
        if self.search_hits == 0 {
            self.search_index = 0;
        } else {
            self.search_index = self.search_index.min(self.search_hits - 1);
        }
        self.scroll_to_match = state.scroll_to_match;
        self.images = std::mem::take(&mut state.images);
        self.selection
            .replace_blocks(std::mem::take(&mut state.blocks));
    }

    /// Raw Markdown editing. Returns `true` when the text changed.
    pub fn show_source(&mut self, ui: &mut Ui) -> bool {
        let theme = ui.danmo_theme();
        let response = ScrollArea::vertical()
            .id_salt("danmo-markdown-source")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.source)
                        .code_editor()
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .text_color(theme.palette.label_primary)
                        .hint_text("在此输入 Markdown…"),
                )
            })
            .inner;
        if response.changed() {
            self.toc = parse_toc(&self.source);
        }
        response.changed()
    }
}

impl DocumentView for MarkdownView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        Some(EngineSnapshot::new(1, self.source.as_bytes().to_vec()))
    }

    fn restore(&mut self, snapshot: EngineSnapshot) {
        if let Ok(text) = String::from_utf8(snapshot.bytes) {
            self.set_source(text);
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        MarkdownView::show(self, ui);
    }
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
}

#[derive(Clone, Debug, Default)]
struct SpanStyle {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    underline: bool,
    mark: bool,
    link: Option<String>,
    quote: bool,
    footnote: bool,
}

#[derive(Clone, Debug)]
struct Span {
    text: String,
    style: SpanStyle,
}

#[derive(Clone, Debug)]
struct LinkRange {
    start: usize,
    end: usize,
    url: String,
}

#[derive(Clone, Debug, Default)]
struct ListState {
    ordered: bool,
    next: u64,
}

#[derive(Clone, Debug, Default)]
struct TableAccum {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<Vec<Span>>>,
    current_row: Vec<Vec<Span>>,
    has_head: bool,
    in_head: bool,
}

struct RenderState {
    theme: Theme,
    search: String,
    search_lower: String,
    hits: usize,
    options: MarkdownOptions,
    toc: Vec<TocEntry>,
    heading_index: usize,
    scroll_to: Option<usize>,
    width: f32,

    inline: Vec<Span>,
    style: SpanStyle,
    footnote_label: Option<String>,
    footnote_prefix: bool,
    heading: Option<HeadingLevel>,
    image: Option<(String, String)>,
    lists: Vec<ListState>,
    item_prefix: Option<String>,
    quote_depth: usize,
    code: Option<(String, String)>,
    code_index: usize,
    table_index: usize,
    table: Option<TableAccum>,
    base_dir: Option<PathBuf>,
    images: ImageCache,
    image_loader: Option<ImageLoader>,
    current_match: Option<usize>,
    scroll_to_match: bool,
    selection: selection::SelectionView,
    blocks: Vec<selection::Block>,
    html_stack: Vec<(String, SpanStyle)>,
    html_skip: Option<String>,
}

impl RenderState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        theme: Theme,
        search: String,
        options: MarkdownOptions,
        toc: Vec<TocEntry>,
        scroll_to: Option<usize>,
        width: f32,
        base_dir: Option<PathBuf>,
        images: ImageCache,
        image_loader: Option<ImageLoader>,
        current_match: Option<usize>,
        scroll_to_match: bool,
        selection: selection::SelectionView,
    ) -> Self {
        Self {
            search_lower: search.to_lowercase(),
            theme,
            search,
            hits: 0,
            options,
            toc,
            heading_index: 0,
            scroll_to,
            width,
            inline: Vec::new(),
            style: SpanStyle::default(),
            footnote_label: None,
            footnote_prefix: false,
            heading: None,
            image: None,
            lists: Vec::new(),
            item_prefix: None,
            quote_depth: 0,
            code: None,
            code_index: 0,
            table_index: 0,
            table: None,
            base_dir,
            images,
            image_loader,
            current_match,
            scroll_to_match,
            selection,
            blocks: Vec::new(),
            html_stack: Vec::new(),
            html_skip: None,
        }
    }

    fn label(
        &mut self,
        ui: &mut Ui,
        job: egui::text::LayoutJob,
        wrap_mode: egui::TextWrapMode,
        backgrounds: &[inline_bg::TextBackground],
    ) -> egui::Response {
        if self.options.selectable {
            selection::show_selectable_label(
                ui,
                job,
                wrap_mode,
                &self.selection,
                &mut self.blocks,
                backgrounds,
            )
        } else {
            show_plain_label(ui, job, wrap_mode, backgrounds)
        }
    }

    fn label_linked(
        &mut self,
        ui: &mut Ui,
        job: egui::text::LayoutJob,
        links: Vec<LinkRange>,
        wrap_mode: egui::TextWrapMode,
        backgrounds: &[inline_bg::TextBackground],
    ) -> egui::Response {
        if links.is_empty() {
            return self.label(ui, job, wrap_mode, backgrounds);
        }
        let galley = ui.painter().layout_job(job.clone());
        let mut response = self.label(ui, job, wrap_mode, backgrounds);
        let pointer = ui
            .input(|input| input.pointer.hover_pos())
            .filter(|pos| response.rect.contains(*pos));
        let hovered = pointer.and_then(|pos| {
            let local = pos - response.rect.min;
            let cursor = galley.cursor_from_pos(local);
            let index = usize::from(cursor.index);
            links
                .iter()
                .find(|link| index >= link.start && index < link.end)
                .map(|link| link.url.clone())
        });
        if let Some(url) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let clicked = ui.input(|input| input.pointer.primary_clicked());
            response = response.on_hover_text(url.clone());
            if clicked {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
        response
    }

    fn handle<'a, I: Iterator<Item = Event<'a>>>(
        &mut self,
        ui: &mut Ui,
        event: Event<'a>,
        events: &mut std::iter::Peekable<I>,
    ) {
        match event {
            Event::Start(tag) => self.start(ui, tag, events),
            Event::End(tag) => self.end(ui, tag),
            Event::Text(text) => self.push_text(&text),
            Event::Code(text) => {
                let mut style = self.style.clone();
                style.code = true;
                self.push(Span {
                    text: text.to_string(),
                    style,
                });
            }
            Event::InlineMath(text) => {
                let rendered = math::to_unicode(&text);
                if !rendered.is_empty() {
                    self.push(Span {
                        text: format!(" {rendered} "),
                        style: SpanStyle {
                            code: false,
                            ..self.style.clone()
                        },
                    });
                }
            }
            Event::DisplayMath(text) => {
                let rendered = math::to_unicode(&text);
                if !rendered.is_empty() {
                    if self.table.is_some() {
                        self.push(Span {
                            text: rendered,
                            style: SpanStyle {
                                code: false,
                                ..self.style.clone()
                            },
                        });
                    } else {
                        self.flush_paragraph(ui);
                        self.render_math_block(ui, &rendered);
                    }
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                self.handle_html(&html);
            }
            Event::FootnoteReference(label) => {
                self.push(Span {
                    text: format!("[^{label}]"),
                    style: SpanStyle {
                        bold: true,
                        footnote: true,
                        ..self.style.clone()
                    },
                });
            }
            Event::SoftBreak => self.push_text(" "),
            Event::HardBreak => self.push_text("\n"),
            Event::Rule => {
                self.flush_paragraph(ui);
                egui::Frame::new()
                    .fill(self.theme.palette.border_hairline)
                    .inner_margin(egui::Margin::symmetric(0, 0))
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::ZERO,
                            self.theme.palette.border_hairline,
                        );
                    });
                ui.add_space(16.0);
            }
            Event::TaskListMarker(checked) => {
                self.push(Span {
                    text: if checked { "[x] " } else { "[ ] " }.to_owned(),
                    style: SpanStyle {
                        bold: true,
                        ..SpanStyle::default()
                    },
                });
            }
        }
    }

    fn start<'a, I: Iterator<Item = Event<'a>>>(
        &mut self,
        _ui: &mut Ui,
        tag: Tag<'a>,
        _events: &mut std::iter::Peekable<I>,
    ) {
        match tag {
            Tag::Paragraph => {
                self.inline.clear();
                if std::mem::take(&mut self.footnote_prefix) {
                    if let Some(label) = self.footnote_label.clone() {
                        self.inline.push(Span {
                            text: format!("[^{label}] "),
                            style: SpanStyle {
                                bold: true,
                                footnote: true,
                                ..SpanStyle::default()
                            },
                        });
                    }
                }
            }
            Tag::Heading { level, .. } => {
                self.inline.clear();
                self.heading = Some(level);
            }
            Tag::BlockQuote(_) => {
                self.quote_depth += 1;
                self.style.quote = true;
            }
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::List(start) => {
                self.lists.push(ListState {
                    ordered: start.is_some(),
                    next: start.unwrap_or(1),
                });
            }
            Tag::Item => {
                let prefix = match self.lists.last_mut() {
                    Some(list) if list.ordered => {
                        let number = list.next;
                        list.next += 1;
                        format!("{number}.")
                    }
                    _ => "•".to_owned(),
                };
                self.item_prefix = Some(prefix);
            }
            Tag::Table(alignments) => {
                self.table = Some(TableAccum {
                    alignments,
                    ..Default::default()
                });
            }
            Tag::TableHead => {
                if let Some(table) = &mut self.table {
                    table.in_head = true;
                    table.current_row.clear();
                }
            }
            Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.current_row.clear();
                }
            }
            Tag::TableCell => {
                self.inline.clear();
            }
            Tag::Emphasis => self.style.italic = true,
            Tag::Strong => self.style.bold = true,
            Tag::Strikethrough => self.style.strike = true,
            Tag::Link { dest_url, .. } => {
                self.style.link = Some(dest_url.to_string());
            }
            Tag::Image { dest_url, .. } => {
                self.image = Some((dest_url.to_string(), String::new()));
            }
            Tag::HtmlBlock => {
                self.html_stack.clear();
                self.html_skip = None;
                self.style = SpanStyle::default();
            }
            Tag::FootnoteDefinition(label) => {
                self.footnote_label = Some(label.to_string());
                self.footnote_prefix = true;
                self.style.footnote = true;
            }
            _ => {}
        }
    }

    fn end(&mut self, ui: &mut Ui, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.flush_paragraph(ui);
                ui.add_space(if self.options.line_height.is_some() {
                    10.0
                } else {
                    8.0
                });
            }
            TagEnd::Heading(level) => {
                let spans = std::mem::take(&mut self.inline);
                self.render_heading(ui, level, spans);
                self.heading = None;
            }
            TagEnd::BlockQuote(_) => {
                self.quote_depth = self.quote_depth.saturating_sub(1);
                self.style.quote = self.quote_depth > 0;
            }
            TagEnd::CodeBlock => {
                if let Some((language, text)) = self.code.take() {
                    self.render_code(ui, &language, &text);
                }
            }
            TagEnd::List(_) => {
                self.lists.pop();
                if self.lists.is_empty() {
                    ui.add_space(2.0);
                }
            }
            TagEnd::Item => {
                // Tight lists do not emit Paragraph start/end events, so any
                // pending inline spans belong to this item.
                if !self.inline.is_empty() {
                    self.flush_paragraph(ui);
                }
                self.item_prefix = None;
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.render_table(ui, table);
                }
                ui.add_space(10.0);
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.current_row);
                    if !row.is_empty() {
                        if table.in_head {
                            table.has_head = true;
                        }
                        table.rows.push(row);
                    }
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.current_row);
                    if !row.is_empty() {
                        table.has_head = true;
                        table.rows.push(row);
                    }
                    table.in_head = false;
                }
            }
            TagEnd::TableCell => {
                let spans = std::mem::take(&mut self.inline);
                if let Some(table) = &mut self.table {
                    table.current_row.push(spans);
                }
            }
            TagEnd::Emphasis => self.style.italic = false,
            TagEnd::Strong => self.style.bold = false,
            TagEnd::Strikethrough => self.style.strike = false,
            TagEnd::Link => self.style.link = None,
            TagEnd::FootnoteDefinition => {
                self.footnote_label = None;
                self.footnote_prefix = false;
                self.style.footnote = false;
                ui.add_space(4.0);
            }
            TagEnd::HtmlBlock => {
                self.html_stack.clear();
                self.html_skip = None;
                self.style = SpanStyle::default();
                self.flush_paragraph(ui);
                ui.add_space(8.0);
            }
            TagEnd::Image => {
                if let Some((dest, alt)) = self.image.take() {
                    let label = if alt.trim().is_empty() {
                        dest.clone()
                    } else {
                        alt
                    };
                    self.push(Span {
                        text: format!("[图片: {label}]"),
                        style: SpanStyle {
                            italic: true,
                            link: Some(dest),
                            ..SpanStyle::default()
                        },
                    });
                }
            }
            _ => {}
        }
    }

    fn handle_html(&mut self, html: &str) {
        let mut rest = html;
        loop {
            if let Some(skip) = self.html_skip.clone() {
                let lower = rest.to_ascii_lowercase();
                let needle = format!("</{skip}");
                if let Some(position) = lower.find(&needle) {
                    let after = &rest[position..];
                    if let Some(close) = after.find('>') {
                        rest = &after[close + 1..];
                        self.html_skip = None;
                        continue;
                    }
                }
                break;
            }
            let Some(start) = rest.find('<') else {
                self.push_html_text(rest);
                break;
            };
            if start > 0 {
                self.push_html_text(&rest[..start]);
                rest = &rest[start..];
            }
            let Some(end) = rest.find('>') else {
                self.push_html_text(rest);
                break;
            };
            let tag = rest[1..end].to_owned();
            rest = &rest[end + 1..];
            self.handle_html_tag(&tag);
            if rest.is_empty() {
                break;
            }
        }
    }

    fn push_html_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let decoded = decode_html_entities(text);
        if !decoded.is_empty() {
            self.push_text(&decoded);
        }
    }

    fn handle_html_tag(&mut self, raw: &str) {
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('!') || raw.starts_with('?') {
            return;
        }
        let self_closing = raw.ends_with('/');
        let raw = raw.strip_suffix('/').unwrap_or(raw).trim();
        let closing = raw.starts_with('/');
        let body = raw.trim_start_matches('/').trim();
        let name_end = body
            .find(|ch: char| ch.is_whitespace())
            .unwrap_or(body.len());
        let name = body[..name_end].to_ascii_lowercase();
        if name.is_empty() {
            return;
        }
        let attrs = &body[name_end..];
        if matches!(
            name.as_str(),
            "script" | "style" | "noscript" | "template" | "iframe" | "object" | "svg" | "math"
        ) {
            if closing {
                if self.html_skip.as_deref() == Some(name.as_str()) {
                    self.html_skip = None;
                }
            } else if !self_closing {
                self.html_skip = Some(name);
            }
            return;
        }
        if closing {
            if let Some(index) = self.html_stack.iter().rposition(|(open, _)| *open == name) {
                let (_, style) = self.html_stack.remove(index);
                self.html_stack.truncate(index);
                self.style = style;
            }
            return;
        }
        match name.as_str() {
            "br" => {
                self.push_text("\n");
                return;
            }
            "hr" => {
                self.push_text("\n");
                return;
            }
            "img" => {
                if let Some(alt) = html_attribute(attrs, "alt") {
                    self.push_html_text(&alt);
                }
                return;
            }
            "wbr" => return,
            _ => {}
        }
        if self_closing {
            return;
        }
        let previous = self.style.clone();
        match name.as_str() {
            "b" | "strong" => self.style.bold = true,
            "i" | "em" | "cite" | "var" => self.style.italic = true,
            "u" | "ins" => self.style.underline = true,
            "s" | "del" | "strike" => self.style.strike = true,
            "code" | "kbd" | "samp" | "tt" => self.style.code = true,
            "mark" => self.style.mark = true,
            "a" => {
                if let Some(href) = html_attribute(attrs, "href") {
                    let href = href.trim();
                    if markdown_link_allowed(href) {
                        self.style.link = Some(href.to_owned());
                    }
                }
            }
            _ => {}
        }
        self.html_stack.push((name, previous));
    }

    fn push_text(&mut self, text: &str) {
        let text = if text.is_empty() { return } else { text };
        if self.image.is_some() {
            if let Some((_, alt)) = &mut self.image {
                alt.push_str(text);
            }
            return;
        }
        if let Some((_, code)) = &mut self.code {
            code.push_str(text);
            return;
        }
        self.push(Span {
            text: text.to_owned(),
            style: self.style.clone(),
        });
    }

    fn push(&mut self, span: Span) {
        if !span.text.is_empty() {
            self.inline.push(span);
        }
    }

    fn flush_paragraph(&mut self, ui: &mut Ui) {
        let spans = std::mem::take(&mut self.inline);
        if spans.is_empty() {
            self.item_prefix = None;
            return;
        }
        if spans.len() == 1 {
            if let Some(dest) = spans[0].style.link.clone() {
                if spans[0].text.starts_with("[图片: ") {
                    self.render_image_block(ui, &dest, &spans[0].text);
                    self.item_prefix = None;
                    return;
                }
            }
        }
        let prefix = self.item_prefix.take();
        let indent = self.lists.len() as f32 * 16.0 + self.quote_depth as f32 * 14.0;
        let response = ui
            .horizontal_top(|ui| {
                if indent > 0.0 {
                    ui.add_space(indent);
                }
                let mut all = Vec::new();
                if let Some(prefix) = prefix {
                    all.push(Span {
                        text: format!("{prefix}  "),
                        style: SpanStyle {
                            bold: false,
                            ..SpanStyle::default()
                        },
                    });
                }
                all.extend(spans);
                let (job, links, backgrounds, hits, current) =
                    self.layout_job(&all, TextRole::Prose, None, self.body_color());
                self.hits += hits;
                let _width = (self.width - indent).max(80.0);
                let response =
                    self.label_linked(ui, job, links, egui::TextWrapMode::Wrap, &backgrounds);
                if current && self.scroll_to_match {
                    ui.scroll_to_rect(response.rect, Some(Align::Center));
                    self.scroll_to_match = false;
                }
                response
            })
            .inner;
        if self.quote_depth > 0 {
            let bar = egui::Rect::from_min_size(
                egui::Pos2::new(
                    response.rect.left() - indent + 2.0,
                    response.rect.top() + 2.0,
                ),
                Vec2::new(2.5, (response.rect.height() - 4.0).max(4.0)),
            );
            ui.painter()
                .rect_filled(bar, CornerRadius::same(1), self.theme.palette.accent_border);
        }
    }

    fn render_math_block(&mut self, ui: &mut Ui, rendered: &str) {
        let theme = self.theme;
        let span = Span {
            text: rendered.to_owned(),
            style: SpanStyle::default(),
        };
        let (job, _links, backgrounds, hits, current) = self.layout_job(
            &[span],
            TextRole::Prose,
            Some(15.0),
            theme.palette.label_primary,
        );
        self.hits += hits;
        let mut job = job;
        job.wrap.max_width = (self.width - 48.0).max(120.0);
        ui.add_space(2.0);
        let response = egui::Frame::new()
            .fill(theme.palette.surface_inset)
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(14, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    self.label(ui, job, egui::TextWrapMode::Wrap, &backgrounds)
                })
                .inner
            })
            .inner;
        if current && self.scroll_to_match {
            ui.scroll_to_rect(response.rect, Some(Align::Center));
            self.scroll_to_match = false;
        }
        ui.add_space(8.0);
    }

    fn render_heading(&mut self, ui: &mut Ui, level: HeadingLevel, spans: Vec<Span>) {
        let size = match (self.options.compact, level) {
            (true, HeadingLevel::H1) => 20.0,
            (true, HeadingLevel::H2) => 17.0,
            (true, HeadingLevel::H3) => 15.0,
            (true, HeadingLevel::H4) => 14.0,
            (true, HeadingLevel::H5 | HeadingLevel::H6) => 13.0,
            (false, HeadingLevel::H1) => 24.0,
            (false, HeadingLevel::H2) => 20.0,
            (false, HeadingLevel::H3) => 17.0,
            (false, HeadingLevel::H4) => 15.0,
            (false, HeadingLevel::H5 | HeadingLevel::H6) => 14.0,
        };
        let top = if self.heading_index == 0 {
            0.0
        } else {
            match (self.options.compact, level) {
                (true, HeadingLevel::H1) => 18.0,
                (true, HeadingLevel::H2) => 16.0,
                (true, HeadingLevel::H3) => 12.0,
                (true, _) => 10.0,
                (false, HeadingLevel::H1) => 26.0,
                (false, HeadingLevel::H2) => 22.0,
                (false, HeadingLevel::H3) => 18.0,
                (false, _) => 14.0,
            }
        };
        ui.add_space(top);
        let (job, links, backgrounds, hits, current) = self.layout_job(
            &spans,
            TextRole::Title,
            Some(size),
            self.theme.palette.label_primary,
        );
        self.hits += hits;
        let response = self.label_linked(ui, job, links, egui::TextWrapMode::Wrap, &backgrounds);
        if current && self.scroll_to_match {
            ui.scroll_to_rect(response.rect, Some(Align::Center));
            self.scroll_to_match = false;
        }
        if self.scroll_to == Some(self.heading_index) {
            ui.scroll_to_rect(response.rect, Some(Align::TOP));
        }
        if let Some(entry) = self.toc.get(self.heading_index) {
            let _ = &entry.anchor;
        }
        self.heading_index += 1;
        ui.add_space(6.0);
    }

    fn render_code(&mut self, ui: &mut Ui, language: &str, text: &str) {
        match language {
            "diff" | "patch" => self.render_diff(ui, text),
            "mermaid" => self.render_mermaid(ui, text),
            _ => self.render_code_plain(ui, language, text),
        }
    }

    fn render_diff(&mut self, ui: &mut Ui, text: &str) {
        let theme = self.theme;
        ui.add_space(2.0);
        let mut copy = false;
        let index = self.code_counter();
        egui::Frame::new()
            .fill(theme.palette.code_bg)
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        "diff",
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        copy = danmo_ui_egui::IconButton::new(Icon::Copy, "复制 diff")
                            .size(danmo_ui_egui::ControlSize::Small)
                            .show(ui)
                            .clicked();
                    });
                });
                ui.add_space(6.0);
                ScrollArea::both()
                    .id_salt(("danmo-md-diff", index))
                    .max_height(420.0)
                    .show(ui, |ui| {
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = f32::INFINITY;
                        for line in text.lines() {
                            let (color, background) = if line.starts_with("+++")
                                || line.starts_with("---")
                                || line.starts_with("diff --git")
                                || line.starts_with("index ")
                            {
                                (theme.palette.label_tertiary, Color32::TRANSPARENT)
                            } else if line.starts_with("@@") {
                                (theme.palette.accent, theme.palette.accent_surface)
                            } else if line.starts_with('+') {
                                (theme.palette.success, theme.palette.success_surface)
                            } else if line.starts_with('-') {
                                (theme.palette.danger, theme.palette.danger_surface)
                            } else {
                                (theme.palette.label_secondary, Color32::TRANSPARENT)
                            };
                            job.append(
                                &format!("{line}\n"),
                                0.0,
                                TextFormat {
                                    font_id: FontId::monospace(theme.typography.mono.size),
                                    color,
                                    background,
                                    line_height: Some(theme.typography.mono.line_height),
                                    ..Default::default()
                                },
                            );
                        }
                        self.label(ui, job, egui::TextWrapMode::Extend, &[]);
                    });
            });
        if copy {
            ui.ctx().copy_text(text.to_owned());
        }
        ui.add_space(10.0);
    }

    fn render_mermaid(&mut self, ui: &mut Ui, text: &str) {
        let theme = self.theme;
        ui.add_space(2.0);
        let mut copy = false;
        let index = self.code_counter();
        egui::Frame::new()
            .fill(theme.palette.surface_inset)
            .stroke(Stroke::new(1.0, theme.palette.accent_border))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        "mermaid",
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        copy = danmo_ui_egui::IconButton::new(Icon::Copy, "复制 Mermaid 源码")
                            .size(danmo_ui_egui::ControlSize::Small)
                            .show(ui)
                            .clicked();
                    });
                });
                ui.add_space(12.0);
                if let Some(kind) = mermaid::show(ui, &theme, text) {
                    ui.add_space(4.0);
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        kind,
                    ));
                } else {
                    ui.vertical_centered(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                        Icon::Grid.paint(ui.painter(), rect, theme.palette.accent);
                        ui.add_space(4.0);
                        ui.label(rich_text(
                            &theme,
                            TextRole::Nav,
                            theme.palette.label_primary,
                            "Mermaid 图",
                        ));
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_tertiary,
                            "暂不支持该语法；源码已保留并可复制",
                        ));
                    });
                    ui.add_space(10.0);
                }
                let id = format!("danmo-md-mermaid-{index}");
                danmo_ui_egui::Collapse::new(&id, "查看源码").show(ui, |ui| {
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = f32::INFINITY;
                    job.append(
                        text,
                        0.0,
                        TextFormat {
                            font_id: FontId::monospace(theme.typography.mono.size),
                            color: theme.palette.label_secondary,
                            line_height: Some(theme.typography.mono.line_height),
                            ..Default::default()
                        },
                    );
                    self.label(ui, job, egui::TextWrapMode::Extend, &[]);
                });
            });
        if copy {
            ui.ctx().copy_text(text.to_owned());
        }
        ui.add_space(10.0);
    }

    fn render_code_plain(&mut self, ui: &mut Ui, language: &str, text: &str) {
        let theme = self.theme;
        let search = self.search.clone();
        let search_lower = self.search_lower.clone();
        let current_match = self.current_match;
        let hits_before = self.hits;
        ui.add_space(2.0);
        let frame = egui::Frame::new()
            .fill(theme.palette.code_bg)
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(12, 10));
        let mut copy = false;
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(rich_text(
                    &theme,
                    TextRole::Caption,
                    theme.palette.label_tertiary,
                    if language.is_empty() {
                        "code"
                    } else {
                        language
                    },
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    copy = danmo_ui_egui::IconButton::new(Icon::Copy, "复制代码")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .show(ui)
                        .clicked();
                });
            });
            ui.add_space(6.0);
            ScrollArea::horizontal()
                .id_salt(("danmo-md-code", self.code_counter()))
                .max_height(420.0)
                .show(ui, |ui| {
                    let (job, hits, current) = code_block::job(
                        &theme,
                        language,
                        text,
                        &search,
                        &search_lower,
                        current_match,
                        hits_before,
                    );
                    self.hits += hits;
                    let response = self.label(ui, job, egui::TextWrapMode::Extend, &[]);
                    if current && self.scroll_to_match {
                        ui.scroll_to_rect(response.rect, Some(Align::Center));
                        self.scroll_to_match = false;
                    }
                });
        });
        if copy {
            ui.ctx().copy_text(text.to_owned());
        }
        ui.add_space(10.0);
    }

    fn code_counter(&mut self) -> usize {
        // Unique salt per code block render; index is stable within a frame.
        let index = self.code_index;
        self.code_index += 1;
        index
    }

    fn render_table(&mut self, ui: &mut Ui, table: TableAccum) {
        let theme = self.theme;
        let table_index = self.table_index;
        self.table_index += 1;
        let columns = table.rows.first().map(Vec::len).unwrap_or(1).max(1);
        let available = (self.width - 24.0).max(240.0);
        let column_width = (available / columns as f32).clamp(90.0, 280.0);
        ui.add_space(2.0);
        egui::Frame::new()
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_width(available - 20.0);
                let header_fill = theme.palette.surface_inset;
                let row_rule = theme.palette.border_hairline;
                let row_count = table.rows.len();
                let caption_line = theme.typography.caption.line_height;
                // Half of the vertical grid spacing. Header fill uses this inset
                // and stops on the hairline so the wash stays inside the header row.
                let row_pad = 4.0;
                egui::Grid::new(("danmo-md-table", table_index))
                    .num_columns(columns)
                    .spacing([16.0, 8.0])
                    .min_col_width((column_width - 16.0).max(70.0))
                    .min_row_height(18.0)
                    .striped(false)
                    .show(ui, |ui| {
                        let cell_width = (column_width - 24.0).max(60.0);
                        for (row_index, row) in table.rows.iter().enumerate() {
                            let header = table.has_head && row_index == 0;
                            let mut laid_out = Vec::with_capacity(row.len());
                            let mut row_height = 18.0_f32;
                            for (col_index, cell) in row.iter().enumerate() {
                                let (mut job, links, backgrounds, hits, current) = self.layout_job(
                                    cell,
                                    TextRole::Caption,
                                    None,
                                    if header {
                                        theme.palette.label_primary
                                    } else {
                                        theme.palette.label_secondary
                                    },
                                );
                                self.hits += hits;
                                job.wrap.max_width = cell_width;
                                for section in &mut job.sections {
                                    section.format.line_height = Some(caption_line);
                                }
                                let height = ui
                                    .fonts_mut(|fonts| fonts.layout_job(job.clone()))
                                    .size()
                                    .y
                                    .max(18.0);
                                row_height = row_height.max(height);
                                let horizontal = match table
                                    .alignments
                                    .get(col_index)
                                    .copied()
                                    .unwrap_or(Alignment::None)
                                {
                                    Alignment::Center => Align::Center,
                                    Alignment::Right => Align::Max,
                                    Alignment::Left | Alignment::None => Align::Min,
                                };
                                laid_out.push((
                                    job,
                                    links,
                                    backgrounds,
                                    current,
                                    height,
                                    horizontal,
                                ));
                            }
                            // Reserve the header wash before the cells so it stays
                            // behind the labels. Grid `min_rect` is still empty here,
                            // and painting after the labels would cover the text.
                            let header_slot = header.then(|| ui.painter().add(egui::Shape::Noop));
                            let row_top = ui.cursor().top();
                            for (job, links, backgrounds, current, height, horizontal) in laid_out {
                                let response = ui
                                    .allocate_ui_with_layout(
                                        Vec2::new(cell_width, height),
                                        egui::Layout::top_down(horizontal),
                                        |ui| {
                                            ui.set_min_size(Vec2::new(cell_width, height));
                                            self.label_linked(
                                                ui,
                                                job,
                                                links,
                                                egui::TextWrapMode::Wrap,
                                                &backgrounds,
                                            )
                                        },
                                    )
                                    .inner;
                                if current && self.scroll_to_match {
                                    ui.scroll_to_rect(response.rect, Some(Align::Center));
                                    self.scroll_to_match = false;
                                }
                            }
                            ui.end_row();
                            if let Some(slot) = header_slot {
                                let left = ui.min_rect().left();
                                let right = ui.min_rect().right();
                                let bottom = if row_index + 1 < row_count {
                                    ui.cursor().top() - row_pad
                                } else {
                                    row_top + row_pad + row_height
                                };
                                ui.painter().set(
                                    slot,
                                    egui::Shape::rect_filled(
                                        Rect::from_min_max(
                                            pos2(left, row_top),
                                            pos2(right, bottom),
                                        ),
                                        0.0,
                                        header_fill,
                                    ),
                                );
                            }
                            if row_index + 1 < row_count {
                                let y = ui.cursor().top() - row_pad;
                                let left = ui.min_rect().left();
                                let right = ui.min_rect().right();
                                ui.painter()
                                    .hline(left..=right, y, Stroke::new(1.0, row_rule));
                            }
                        }
                    });
            });
    }

    fn render_image_block(&mut self, ui: &mut Ui, dest: &str, placeholder: &str) {
        let theme = self.theme;
        let max_width = (self.width - 40.0).max(160.0);
        let mut texture = None;
        let mut failure: Option<(ImageFailure, String)> = None;
        let remote = dest.starts_with("http://") || dest.starts_with("https://");
        let cache_key;
        if remote {
            // Remote textures are displayed scaled by the layout; keying only by
            // URL lets a resize reuse the decoded texture.
            cache_key = dest.to_owned();
            if let Some(cached) = self.images.texture(&cache_key) {
                texture = Some(cached);
            } else if self.images.failed(&cache_key) {
                failure = Some((ImageFailure::RemoteFailed, "远程图片加载失败".to_owned()));
            } else if let Some(loader) = &self.image_loader {
                match loader(dest) {
                    Some(image) => {
                        self.images
                            .insert_texture(ui.ctx(), cache_key.clone(), image);
                        texture = self.images.texture(&cache_key);
                    }
                    None => {
                        self.images.mark_failed(cache_key.clone());
                        failure = Some((ImageFailure::RemoteFailed, "远程图片加载失败".to_owned()));
                    }
                }
            } else {
                failure = Some((ImageFailure::NoLoader, "远程图片：未配置加载器".to_owned()));
            }
        } else {
            let path = match &self.base_dir {
                Some(directory) => directory.join(dest),
                None => PathBuf::from(dest),
            };
            let bucket = (max_width / 64.0).round().max(1.0) as u32;
            cache_key = format!("{}@{bucket}", path.display());
            if let Some(cached) = self.images.texture(&cache_key) {
                texture = Some(cached);
            } else if path.is_file() {
                match image::open(&path) {
                    Ok(image) => {
                        let rgba = image.to_rgba8();
                        let (width, height) = rgba.dimensions();
                        let scale = (max_width / width as f32).min(1.0);
                        let resized = if scale < 1.0 {
                            image::imageops::resize(
                                &rgba,
                                (width as f32 * scale).max(1.0) as u32,
                                (height as f32 * scale).max(1.0) as u32,
                                image::imageops::FilterType::Triangle,
                            )
                        } else {
                            rgba
                        };
                        let color = egui::ColorImage::from_rgba_unmultiplied(
                            [resized.width() as usize, resized.height() as usize],
                            resized.as_raw(),
                        );
                        self.images
                            .insert_texture(ui.ctx(), cache_key.clone(), color);
                        texture = self.images.texture(&cache_key);
                    }
                    Err(error_value) => {
                        failure = Some((
                            ImageFailure::DecodeFailed,
                            format!("图片解码失败：{error_value}"),
                        ));
                    }
                }
            } else {
                failure = Some((
                    ImageFailure::NotFound,
                    format!("图片未找到：{}", path.display()),
                ));
            }
        }

        if let Some(texture) = texture {
            let size = texture.resolution_vec2();
            let width = size.x.min(max_width);
            let height = size.y * (width / size.x.max(1.0));
            ui.horizontal_top(|ui| {
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                ui.image((texture.id(), Vec2::new(width, height)));
            });
            if let Some(caption) = placeholder
                .strip_prefix("[图片: ")
                .and_then(|value| value.strip_suffix(']'))
            {
                if !caption.is_empty() && caption != dest {
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_tertiary,
                            caption,
                        ));
                    });
                }
            }
        } else {
            let (kind, message) =
                failure.unwrap_or((ImageFailure::Unavailable, "图片不可用".to_owned()));
            let icon = match kind {
                ImageFailure::NoLoader => Icon::ExternalLink,
                ImageFailure::DecodeFailed => Icon::Alert,
                ImageFailure::NotFound => Icon::File,
                ImageFailure::RemoteFailed | ImageFailure::Unavailable => Icon::Image,
            };
            let can_retry =
                remote && self.image_loader.is_some() && kind == ImageFailure::RemoteFailed;
            let mut retry = false;
            egui::Frame::new()
                .fill(theme.palette.surface_inset)
                .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                .corner_radius(CornerRadius::same(theme.radius.control))
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(max_width);
                    ui.horizontal_top(|ui| {
                        icon.paint(
                            ui.painter(),
                            egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(16.0)),
                            theme.palette.label_tertiary,
                        );
                        ui.add_space(22.0);
                        ui.vertical(|ui| {
                            ui.label(rich_text(
                                &theme,
                                TextRole::Caption,
                                theme.palette.label_secondary,
                                placeholder.to_owned(),
                            ));
                            ui.add_space(2.0);
                            ui.label(rich_text(
                                &theme,
                                TextRole::Caption,
                                theme.palette.label_tertiary,
                                message,
                            ));
                            if can_retry {
                                ui.add_space(6.0);
                                if Button::new("重试加载图片")
                                    .size(ControlSize::Small)
                                    .icon(Icon::Refresh)
                                    .show(ui)
                                    .clicked()
                                {
                                    retry = true;
                                }
                            }
                        });
                    });
                });
            if retry {
                self.images.clear_failure(&cache_key);
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(10.0);
    }

    fn body_color(&self) -> Color32 {
        self.theme.palette.label_secondary
    }

    fn layout_job(
        &mut self,
        spans: &[Span],
        role: TextRole,
        size_override: Option<f32>,
        base_color: Color32,
    ) -> (
        egui::text::LayoutJob,
        Vec<LinkRange>,
        Vec<inline_bg::TextBackground>,
        usize,
        bool,
    ) {
        let theme = self.theme;
        let mut job = egui::text::LayoutJob::default();
        let mut backgrounds = Vec::new();
        // Long unbroken Latin tokens / URLs must wrap too, not only CJK/spaces.
        job.wrap.break_anywhere = true;
        job.wrap.max_width = self.width;
        let block_start = self.hits;
        let mut hits = 0;
        let mut contains_current = false;
        let mut links = Vec::new();
        let mut char_offset = 0usize;
        let block_size = size_override.unwrap_or_else(|| {
            let size = theme.text_style(role).size;
            if self.options.compact && matches!(role, TextRole::Prose) {
                (size - 1.0).max(12.0)
            } else {
                size
            }
        });
        let line_height = self.options.line_height.unwrap_or_else(|| {
            if matches!(role, TextRole::Title) {
                // Headings keep their line box clear of the paragraph below.
                (block_size * 1.3).max(theme.typography.prose.line_height)
            } else if self.options.compact && matches!(role, TextRole::Prose) {
                20.0
            } else {
                theme.typography.prose.line_height
            }
        });
        for span in spans {
            let span_chars = span.text.chars().count();
            if let Some(url) = &span.style.link {
                if span_chars > 0 && markdown_link_allowed(url) {
                    links.push(LinkRange {
                        start: char_offset,
                        end: char_offset + span_chars,
                        url: url.clone(),
                    });
                }
            }
            char_offset += span_chars;
            let base_size = block_size;
            let font = if span.style.code {
                FontId::monospace(base_size * 0.92)
            } else if span.style.bold {
                // Emphasis uses the heading face: Inter 600 for Latin and the
                // system CJK semibold for Chinese.
                theme.heading_font(base_size)
            } else {
                FontId {
                    size: base_size,
                    family: theme.font_id(role).family,
                }
            };
            let color = if span.style.link.is_some() {
                theme.palette.accent
            } else if span.style.footnote {
                theme.palette.label_tertiary
            } else if span.style.quote {
                theme.palette.label_secondary
            } else {
                base_color
            };
            let format = TextFormat {
                font_id: font,
                color,
                line_height: Some(line_height),
                italics: span.style.italic,
                underline: if span.style.link.is_some() {
                    Stroke::new(1.0, theme.palette.accent)
                } else if span.style.underline {
                    Stroke::new(1.0, color)
                } else {
                    Stroke::NONE
                },
                strikethrough: if span.style.strike {
                    Stroke::new(1.0, theme.palette.label_tertiary)
                } else {
                    Stroke::NONE
                },
                background: Color32::TRANSPARENT,
                ..Default::default()
            };
            let span_background = if span.style.mark {
                Some(theme.palette.accent_tint)
            } else if span.style.code {
                Some(theme.palette.code_bg)
            } else {
                None
            };

            if self.search.is_empty() {
                append_span(
                    &mut job,
                    &mut backgrounds,
                    char_offset - span_chars,
                    &span.text,
                    format,
                    span_background,
                );
                continue;
            }

            let ranges = find_ranges(&span.text, &self.search, &self.search_lower);
            if ranges.is_empty() {
                append_span(
                    &mut job,
                    &mut backgrounds,
                    char_offset - span_chars,
                    &span.text,
                    format,
                    span_background,
                );
                continue;
            }
            let base = hits;
            hits += ranges.len();
            let span_start = char_offset - span_chars;
            let mut cursor = 0;
            for (offset, (start, end)) in ranges.into_iter().enumerate() {
                if start > cursor {
                    append_span(
                        &mut job,
                        &mut backgrounds,
                        span_start + span.text[..cursor].chars().count(),
                        &span.text[cursor..start],
                        format.clone(),
                        span_background,
                    );
                }
                let is_current = self.current_match == Some(block_start + base + offset);
                if is_current {
                    contains_current = true;
                }
                let mut highlight = format.clone();
                let (background, color) = theme.palette.find_colors(is_current);
                highlight.color = color;
                append_span(
                    &mut job,
                    &mut backgrounds,
                    span_start + span.text[..start].chars().count(),
                    &span.text[start..end],
                    highlight,
                    Some(background),
                );
                cursor = end;
            }
            if cursor < span.text.len() {
                append_span(
                    &mut job,
                    &mut backgrounds,
                    span_start + span.text[..cursor].chars().count(),
                    &span.text[cursor..],
                    format,
                    span_background,
                );
            }
        }
        (job, links, backgrounds, hits, contains_current)
    }
}

fn append_span(
    job: &mut egui::text::LayoutJob,
    backgrounds: &mut Vec<inline_bg::TextBackground>,
    start: usize,
    text: &str,
    format: TextFormat,
    background: Option<Color32>,
) {
    if text.is_empty() {
        return;
    }
    job.append(text, 0.0, format);
    if let Some(color) = background {
        backgrounds.push(inline_bg::TextBackground {
            start,
            end: start + text.chars().count(),
            color,
        });
    }
}

fn show_plain_label(
    ui: &mut Ui,
    job: egui::text::LayoutJob,
    wrap_mode: egui::TextWrapMode,
    backgrounds: &[inline_bg::TextBackground],
) -> egui::Response {
    let (galley_pos, galley, response) = Label::new(job)
        .selectable(false)
        .wrap_mode(wrap_mode)
        .layout_in_ui(ui);
    if ui.is_rect_visible(response.rect) {
        inline_bg::paint_text_backgrounds(ui, galley_pos, &galley, backgrounds);
        ui.painter()
            .galley(galley_pos, galley, ui.visuals().text_color());
    }
    response
}

/// Find byte ranges of `needle` in `haystack`. ASCII matching is
/// case-insensitive; non-ASCII (e.g. Chinese) matches exactly.
fn decode_html_entities(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        let after = &rest[start..];
        let entity = after.find(';').map(|end| (end, &after[..=end]));
        let Some((end, entity)) = entity.filter(|(end, _)| *end <= 10) else {
            output.push('&');
            rest = &after[1..];
            continue;
        };
        let decoded = match entity {
            "&amp;" => Some("&"),
            "&lt;" => Some("<"),
            "&gt;" => Some(">"),
            "&quot;" => Some("\""),
            "&apos;" | "&#39;" => Some("'"),
            "&nbsp;" => Some(" "),
            _ => None,
        };
        match decoded {
            Some(value) => {
                output.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                output.push('&');
                rest = &after[1..];
            }
        }
    }
    output.push_str(rest);
    output
}

fn html_attribute(attrs: &str, name: &str) -> Option<String> {
    let chars: Vec<char> = attrs.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        while index < chars.len() && (chars[index].is_whitespace() || chars[index] == '/') {
            index += 1;
        }
        let start = index;
        while index < chars.len()
            && !chars[index].is_whitespace()
            && chars[index] != '='
            && chars[index] != '/'
        {
            index += 1;
        }
        if start == index {
            index += 1;
            continue;
        }
        let key: String = chars[start..index]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        let mut value = String::new();
        if index < chars.len() && chars[index] == '=' {
            index += 1;
            while index < chars.len() && chars[index].is_whitespace() {
                index += 1;
            }
            if index < chars.len() && matches!(chars[index], '"' | '\'') {
                let quote = chars[index];
                index += 1;
                let value_start = index;
                while index < chars.len() && chars[index] != quote {
                    index += 1;
                }
                value = chars[value_start..index].iter().collect();
                if index < chars.len() {
                    index += 1;
                }
            } else {
                let value_start = index;
                while index < chars.len() && !chars[index].is_whitespace() && chars[index] != '/' {
                    index += 1;
                }
                value = chars[value_start..index].iter().collect();
            }
        }
        if key == name {
            return Some(decode_html_entities(&value));
        }
    }
    None
}

fn markdown_link_allowed(url: &str) -> bool {
    let url = url.trim();
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")
}

fn find_ranges(haystack: &str, needle: &str, needle_lower: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    if needle.is_empty() {
        return ranges;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let lower = haystack.to_ascii_lowercase();
        let mut cursor = 0;
        while let Some(pos) = lower[cursor..].find(needle_lower) {
            let start = cursor + pos;
            let end = start + needle_lower.len();
            ranges.push((start, end));
            cursor = end.max(start + 1);
            if cursor >= lower.len() {
                break;
            }
        }
    } else {
        let mut cursor = 0;
        while let Some(pos) = haystack[cursor..].find(needle) {
            let start = cursor + pos;
            let end = start + needle.len();
            ranges.push((start, end));
            cursor = end.max(start + 1);
            if cursor >= haystack.len() {
                break;
            }
        }
    }
    ranges
}

/// Close an unfinished code fence so a streaming document keeps a stable
/// block structure between tokens. Complete documents are returned unchanged.
fn prepare_streaming(source: &str) -> String {
    let mut open: Option<(char, usize)> = None;
    for line in source.lines() {
        let trimmed = line.trim_start();
        match open {
            Some((fence, len)) => {
                let count = trimmed.chars().take_while(|c| *c == fence).count();
                if count >= len && trimmed[count..].trim().is_empty() {
                    open = None;
                }
            }
            None => {
                for fence in ['`', '~'] {
                    let count = trimmed.chars().take_while(|c| *c == fence).count();
                    if count >= 3 {
                        open = Some((fence, count));
                        break;
                    }
                }
            }
        }
    }
    match open {
        Some((fence, len)) => {
            let closing = fence.to_string().repeat(len);
            let separator = if source.ends_with('\n') { "" } else { "\n" };
            format!("{source}{separator}{closing}\n")
        }
        None => source.to_owned(),
    }
}

fn parse_toc(source: &str) -> Vec<TocEntry> {
    let mut entries: Vec<TocEntry> = Vec::new();
    let mut current: Option<(u8, String)> = None;
    let mut used = std::collections::HashMap::<String, usize>::new();
    for event in Parser::new_ext(source, options()) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some((heading_level(level), String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, title)) = current.take() {
                    let title = title.trim().to_owned();
                    if title.is_empty() {
                        continue;
                    }
                    let base = slugify(&title);
                    let count = used.entry(base.clone()).or_insert(0);
                    let anchor = if *count == 0 {
                        base
                    } else {
                        format!("{base}-{}", *count)
                    };
                    *count += 1;
                    entries.push(TocEntry {
                        level,
                        title,
                        anchor,
                    });
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some((_, title)) = &mut current {
                    title.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, title)) = &mut current {
                    title.push(' ');
                }
            }
            _ => {}
        }
    }
    entries
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn slugify(text: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            slug.extend(ch.to_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "section".to_owned()
    } else {
        slug
    }
}

/// Render a standalone Markdown document without owning it.
pub fn show_markdown(ui: &mut Ui, source: &str) -> usize {
    let mut view = MarkdownView::new(source);
    view.show(ui);
    view.search_hits
}

/// Search within a Markdown source without rendering.
pub fn count_matches(source: &str, query: &str) -> usize {
    if query.is_empty() {
        return 0;
    }
    let lower = query.to_lowercase();
    source.to_lowercase().match_indices(&lower).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toc_collects_headings_and_dedupes_anchors() {
        let source = "# 标题\n\n## 小节\n\n## 小节\n";
        let toc = parse_toc(source);
        assert_eq!(toc.len(), 3);
        assert_eq!(toc[0].level, 1);
        assert_eq!(toc[0].title, "标题");
        assert_ne!(toc[1].anchor, toc[2].anchor);
    }

    #[test]
    fn toc_ignores_inline_markup() {
        let toc = parse_toc("# **加粗** 标题\n");
        assert_eq!(toc[0].title, "加粗 标题");
    }

    #[test]
    fn ascii_search_is_case_insensitive() {
        let ranges = find_ranges("Hello hello HELLO", "hello", "hello");
        assert_eq!(ranges.len(), 3);
        assert_eq!(&"Hello hello HELLO"[ranges[0].0..ranges[0].1], "Hello");
    }

    #[test]
    fn chinese_search_is_exact() {
        let text = "模型目录与模型设置";
        let ranges = find_ranges(text, "模型", "模型");
        assert_eq!(ranges.len(), 2);
    }

    #[test]
    fn search_handles_utf8_boundaries() {
        let text = "中文 English 中文";
        let ranges = find_ranges(text, "English", "english");
        assert_eq!(ranges.len(), 1);
        assert_eq!(&text[ranges[0].0..ranges[0].1], "English");
    }

    #[test]
    fn slugify_keeps_cjk() {
        assert_eq!(slugify("模型目录 Models"), "模型目录-models");
        assert_eq!(slugify("!!!"), "section");
    }

    #[test]
    fn streaming_closes_unfinished_fence() {
        assert_eq!(
            prepare_streaming("```rust\nfn main() {}"),
            "```rust\nfn main() {}\n```\n"
        );
        assert_eq!(prepare_streaming("text"), "text");
        assert_eq!(prepare_streaming("```\na\n```\n"), "```\na\n```\n");
        assert_eq!(
            prepare_streaming("~~~\nlet a = 1;\n"),
            "~~~\nlet a = 1;\n~~~\n"
        );
    }

    #[test]
    fn search_navigation_wraps() {
        let mut view = MarkdownView::new("# a b a");
        view.search_hits = 3;
        view.search_index = 0;
        view.search_next();
        assert_eq!(view.search_index(), 1);
        view.search_next();
        assert_eq!(view.search_index(), 2);
        view.search_next();
        assert_eq!(view.search_index(), 0);
        view.search_prev();
        assert_eq!(view.search_index(), 2);
    }

    #[test]
    fn count_matches_uses_lowercase() {
        assert_eq!(count_matches("Agent agent AGENT", "agent"), 3);
    }
}
