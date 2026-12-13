//! Markdown document surface.
//!
//! Rendering is native egui: headings, prose, lists, quotes, tables, fenced
//! code and task lists. Search highlighting and a table of contents are part of
//! the surface; live image decoding is deliberately left to a follow-up (see
//! the README roadmap) instead of pretending a remote loader exists.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Label, Layout, ScrollArea, Sense, Stroke, TextEdit,
    TextFormat, TextureHandle, Ui, Vec2,
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

mod mermaid;

use danmo_document_core::{DocumentKind, DocumentMeta, DocumentView, EngineSnapshot};
use danmo_ui_core::{Icon, TextRole, Theme};
use danmo_ui_egui::{rich_text, ThemeExt};

/// Host-provided image loader. The host decides how to fetch or decode; the
/// Markdown surface only caches the resulting texture.
pub type ImageLoader = Arc<dyn Fn(&str) -> Option<egui::ColorImage> + Send + Sync>;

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
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        Self {
            max_width: None,
            line_height: None,
            streaming: false,
            selectable: true,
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
    textures: HashMap<String, TextureHandle>,
    image_loader: Option<ImageLoader>,
    image_failures: HashSet<String>,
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
            textures: HashMap::new(),
            image_loader: None,
            image_failures: HashSet::new(),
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
    }

    pub fn toc(&self) -> &[TocEntry] {
        &self.toc
    }

    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.search_index = 0;
        self.scroll_to_match = false;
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
        let theme = ui.danmo_theme();
        let width = self.options.max_width.unwrap_or(ui.available_width());
        let width = width.min(ui.available_width());

        let source = if self.options.streaming {
            prepare_streaming(&self.source)
        } else {
            self.source.clone()
        };
        let mut events = Parser::new_ext(&source, options()).peekable();
        let current_match = if self.search_hits > 0 {
            Some(self.search_index.min(self.search_hits - 1))
        } else {
            None
        };
        let mut state = RenderState::new(
            theme,
            self.search.clone(),
            self.options,
            self.toc.clone(),
            self.scroll_to_heading.take(),
            width,
            self.base_dir.clone(),
            std::mem::take(&mut self.textures),
            self.image_loader.clone(),
            std::mem::take(&mut self.image_failures),
            current_match,
            self.scroll_to_match,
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
        self.textures = std::mem::take(&mut state.textures);
        self.image_failures = std::mem::take(&mut state.image_failures);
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
}

#[derive(Clone, Debug, Default)]
struct SpanStyle {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    link: Option<String>,
    quote: bool,
}

#[derive(Clone, Debug)]
struct Span {
    text: String,
    style: SpanStyle,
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
    heading: Option<HeadingLevel>,
    image: Option<(String, String)>,
    lists: Vec<ListState>,
    item_prefix: Option<String>,
    quote_depth: usize,
    code: Option<(String, String)>,
    code_index: usize,
    table: Option<TableAccum>,
    base_dir: Option<PathBuf>,
    textures: HashMap<String, TextureHandle>,
    image_loader: Option<ImageLoader>,
    image_failures: HashSet<String>,
    current_match: Option<usize>,
    scroll_to_match: bool,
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
        textures: HashMap<String, TextureHandle>,
        image_loader: Option<ImageLoader>,
        image_failures: HashSet<String>,
        current_match: Option<usize>,
        scroll_to_match: bool,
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
            heading: None,
            image: None,
            lists: Vec::new(),
            item_prefix: None,
            quote_depth: 0,
            code: None,
            code_index: 0,
            table: None,
            base_dir,
            textures,
            image_loader,
            image_failures,
            current_match,
            scroll_to_match,
        }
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
            Event::InlineMath(text) | Event::DisplayMath(text) => {
                self.push(Span {
                    text: format!(" ${text}$ "),
                    style: SpanStyle {
                        code: true,
                        ..self.style.clone()
                    },
                });
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                let trimmed = html.trim();
                if !trimmed.is_empty() {
                    self.push(Span {
                        text: trimmed.to_owned(),
                        style: SpanStyle {
                            code: true,
                            ..self.style.clone()
                        },
                    });
                }
            }
            Event::FootnoteReference(label) => {
                self.push(Span {
                    text: format!("[^{label}]"),
                    style: self.style.clone(),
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
        events: &mut std::iter::Peekable<I>,
    ) {
        match tag {
            Tag::Paragraph => {
                self.inline.clear();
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
                // Consume raw HTML blocks without rendering scripts/styles.
                for event in events.by_ref() {
                    if matches!(event, Event::End(TagEnd::HtmlBlock)) {
                        break;
                    }
                }
            }
            Tag::FootnoteDefinition(label) => {
                // Skip footnote bodies in the reading surface for now.
                let mut depth = 1;
                for event in events.by_ref() {
                    match event {
                        Event::Start(_) => depth += 1,
                        Event::End(_) => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let _ = label;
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
                let (job, hits, current) =
                    self.layout_job(&all, TextRole::Prose, None, self.body_color());
                self.hits += hits;
                let _width = (self.width - indent).max(80.0);
                let response = ui.add(
                    Label::new(job)
                        .selectable(self.options.selectable)
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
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

    fn render_heading(&mut self, ui: &mut Ui, level: HeadingLevel, spans: Vec<Span>) {
        let size = match level {
            HeadingLevel::H1 => 24.0,
            HeadingLevel::H2 => 20.0,
            HeadingLevel::H3 => 17.0,
            HeadingLevel::H4 => 15.0,
            HeadingLevel::H5 | HeadingLevel::H6 => 14.0,
        };
        let top = match level {
            HeadingLevel::H1 => 26.0,
            HeadingLevel::H2 => 22.0,
            HeadingLevel::H3 => 18.0,
            _ => 14.0,
        };
        ui.add_space(top);
        let (job, hits, current) = self.layout_job(
            &spans,
            TextRole::Title,
            Some(size),
            self.theme.palette.label_primary,
        );
        self.hits += hits;
        let response = ui.add(
            Label::new(job)
                .selectable(self.options.selectable)
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
        if current && self.scroll_to_match {
            ui.scroll_to_rect(response.rect, Some(Align::Center));
            self.scroll_to_match = false;
        }
        if self.heading_index == 0 {
            // first heading needs no extra top margin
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
                        ui.add(
                            Label::new(job)
                                .selectable(self.options.selectable)
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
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
                if mermaid::show(ui, &theme, text) {
                    ui.add_space(4.0);
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_quaternary,
                        "flowchart · 自动布局",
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
                    ui.add(
                        Label::new(job)
                            .selectable(self.options.selectable)
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
            });
        if copy {
            ui.ctx().copy_text(text.to_owned());
        }
        ui.add_space(10.0);
    }

    fn render_code_plain(&mut self, ui: &mut Ui, language: &str, text: &str) {
        let theme = self.theme;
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
                    ui.add(
                        Label::new(job)
                            .selectable(self.options.selectable)
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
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
                egui::Grid::new(("danmo-md-table", self.heading_index))
                    .num_columns(columns)
                    .spacing([16.0, 8.0])
                    .min_col_width((column_width - 16.0).max(70.0))
                    .striped(true)
                    .show(ui, |ui| {
                        for (row_index, row) in table.rows.iter().enumerate() {
                            let header = table.has_head && row_index == 0;
                            for cell in row {
                                let (job, hits, current) = self.layout_job(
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
                                let mut job = job;
                                job.wrap.max_width = (column_width - 24.0).max(60.0);
                                let response = ui.add(
                                    Label::new(job)
                                        .selectable(self.options.selectable)
                                        .wrap_mode(egui::TextWrapMode::Wrap),
                                );
                                if current && self.scroll_to_match {
                                    ui.scroll_to_rect(response.rect, Some(Align::Center));
                                    self.scroll_to_match = false;
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        let _ = table.alignments;
    }

    fn render_image_block(&mut self, ui: &mut Ui, dest: &str, placeholder: &str) {
        let theme = self.theme;
        let max_width = (self.width - 40.0).max(160.0);
        let mut texture = None;
        let mut error = None;

        if dest.starts_with("http://") || dest.starts_with("https://") {
            let bucket = (max_width / 64.0).round().max(1.0) as u32;
            let key = format!("{dest}@{bucket}");
            if let Some(cached) = self.textures.get(&key) {
                texture = Some(cached.clone());
            } else if self.image_failures.contains(&key) {
                error = Some("远程图片加载失败".to_owned());
            } else if let Some(loader) = &self.image_loader {
                match loader(dest) {
                    Some(color) => {
                        let texture_handle = ui.ctx().load_texture(
                            format!("danmo-md-image-{key}"),
                            color,
                            egui::TextureOptions::LINEAR,
                        );
                        if self.textures.len() > 32 {
                            self.textures.clear();
                        }
                        self.textures.insert(key, texture_handle.clone());
                        texture = Some(texture_handle);
                    }
                    None => {
                        error = Some("远程图片加载失败".to_owned());
                        self.image_failures.insert(key);
                    }
                }
            } else {
                error = Some("远程图片：未配置加载器".to_owned());
            }
        } else {
            let path = match &self.base_dir {
                Some(directory) => directory.join(dest),
                None => PathBuf::from(dest),
            };
            let bucket = (max_width / 64.0).round().max(1.0) as u32;
            let key = format!("{}@{}", path.display(), bucket);
            if let Some(cached) = self.textures.get(&key) {
                texture = Some(cached.clone());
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
                        let texture_handle = ui.ctx().load_texture(
                            format!("danmo-md-image-{key}"),
                            color,
                            egui::TextureOptions::LINEAR,
                        );
                        if self.textures.len() > 32 {
                            self.textures.clear();
                        }
                        self.textures.insert(key, texture_handle.clone());
                        texture = Some(texture_handle);
                    }
                    Err(error_value) => {
                        error = Some(format!("图片解码失败：{error_value}"));
                    }
                }
            } else {
                error = Some(format!("图片未找到：{}", path.display()));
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
            let message = error.unwrap_or_else(|| "图片不可用".to_owned());
            egui::Frame::new()
                .fill(theme.palette.surface_inset)
                .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                .corner_radius(CornerRadius::same(theme.radius.control))
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(max_width);
                    ui.horizontal(|ui| {
                        Icon::File.paint(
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
                            ui.label(rich_text(
                                &theme,
                                TextRole::Caption,
                                theme.palette.label_quaternary,
                                message,
                            ));
                        });
                    });
                });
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
    ) -> (egui::text::LayoutJob, usize, bool) {
        let theme = self.theme;
        let mut job = egui::text::LayoutJob::default();
        // Long unbroken Latin tokens / URLs must wrap too, not only CJK/spaces.
        job.wrap.break_anywhere = true;
        job.wrap.max_width = self.width;
        let block_start = self.hits;
        let mut hits = 0;
        let mut contains_current = false;
        let block_size = size_override.unwrap_or(theme.text_style(role).size);
        let line_height = self.options.line_height.unwrap_or_else(|| {
            if matches!(role, TextRole::Title) {
                // Headings keep a 1.3 ratio so a 24 px H1 does not collide with
                // the paragraph below it.
                (block_size * 1.3).max(theme.typography.prose.line_height)
            } else {
                theme.typography.prose.line_height
            }
        });
        for span in spans {
            let base_size = size_override.unwrap_or(theme.text_style(role).size);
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
                } else {
                    Stroke::NONE
                },
                strikethrough: if span.style.strike {
                    Stroke::new(1.0, theme.palette.label_tertiary)
                } else {
                    Stroke::NONE
                },
                background: if span.style.code {
                    theme.palette.code_bg
                } else {
                    Color32::TRANSPARENT
                },
                ..Default::default()
            };

            if self.search.is_empty() {
                job.append(&span.text, 0.0, format);
                continue;
            }

            let ranges = find_ranges(&span.text, &self.search, &self.search_lower);
            if ranges.is_empty() {
                job.append(&span.text, 0.0, format);
                continue;
            }
            let base = hits;
            hits += ranges.len();
            let mut cursor = 0;
            for (offset, (start, end)) in ranges.into_iter().enumerate() {
                if start > cursor {
                    job.append(&span.text[cursor..start], 0.0, format.clone());
                }
                let is_current = self.current_match == Some(block_start + base + offset);
                if is_current {
                    contains_current = true;
                }
                let mut highlight = format.clone();
                highlight.background = if is_current {
                    theme.palette.accent_tint_strong
                } else {
                    theme.palette.warning_surface
                };
                highlight.color = theme.palette.label_primary;
                job.append(&span.text[start..end], 0.0, highlight);
                cursor = end;
            }
            if cursor < span.text.len() {
                job.append(&span.text[cursor..], 0.0, format);
            }
        }
        (job, hits, contains_current)
    }
}

/// Find byte ranges of `needle` in `haystack`. ASCII matching is
/// case-insensitive; non-ASCII (e.g. Chinese) matches exactly.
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
