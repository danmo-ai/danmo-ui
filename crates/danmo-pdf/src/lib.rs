//! PDF document surface.
//!
//! Rendering is pure Rust (hayro). Pages are rasterized on demand and cached as
//! egui textures; only visible pages are rendered. The text layer records glyph
//! boxes and supports search, selection and copy.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use egui::{Color32, TextureHandle, TextureOptions};
use hayro::hayro_interpret::font::{FontData, FontQuery};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{theme, ControlSize, Drawer, IconButton, Segmented, TextInput};

mod links;
mod outline;
mod text;
mod text_actual;
mod text_order;

pub use links::{PdfLink, PdfLinkTarget};
pub use outline::PdfOutlineItem;
pub use text::{PageText, TextGlyph};

#[derive(Debug)]
pub enum PdfError {
    Load(String),
    Render(String),
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Load(message) | Self::Render(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PdfError {}

#[derive(Clone, Debug)]
pub struct PdfPageInfo {
    pub width: f32,
    pub height: f32,
    pub text: PageText,
    pub links: Vec<PdfLink>,
}

static EMPTY_PAGE_TEXT: PageText = PageText {
    glyphs: Vec::new(),
    line_of: Vec::new(),
    space_before: Vec::new(),
    truncated: false,
};

pub struct PdfDocument {
    pdf: Pdf,
    pages: Vec<PdfPageInfo>,
    title: String,
    outline: Vec<PdfOutlineItem>,
}

impl PdfDocument {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, PdfError> {
        let pdf = Pdf::new(bytes.clone())
            .map_err(|error| PdfError::Load(format!("无法读取 PDF：{error:?}")))?;
        let settings = interpreter_settings();
        let mut pages = Vec::with_capacity(pdf.pages().len());
        for (index, page) in pdf.pages().iter().enumerate() {
            let (width, height) = page.render_dimensions();
            let text = text::extract_page_text(&pdf, index, &settings).unwrap_or_default();
            let links = links::extract_page_links(&pdf, index, width, height);
            pages.push(PdfPageInfo {
                width,
                height,
                text,
                links,
            });
        }
        let outline = outline::extract_outline(&pdf);
        Ok(Self {
            pdf,
            pages,
            title: "PDF".to_owned(),
            outline,
        })
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, PdfError> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)
            .map_err(|error| PdfError::Load(format!("无法读取 {}：{error}", path.display())))?;
        let mut document = Self::from_bytes(bytes)?;
        document.title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("PDF")
            .to_owned();
        Ok(document)
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn pages(&self) -> &[PdfPageInfo] {
        &self.pages
    }

    pub fn page_text(&self, index: usize) -> &PageText {
        self.pages
            .get(index)
            .map(|page| &page.text)
            .unwrap_or(&EMPTY_PAGE_TEXT)
    }

    pub fn page_plain_text(&self, index: usize) -> String {
        self.page_text(index).plain_text()
    }

    pub fn page_links(&self, index: usize) -> &[PdfLink] {
        self.pages
            .get(index)
            .map(|page| page.links.as_slice())
            .unwrap_or(&[])
    }

    /// The document outline (bookmarks), nested as the PDF stores it.
    pub fn outline(&self) -> &[PdfOutlineItem] {
        &self.outline
    }

    /// Render one page at a target pixel width. Returns unpremultiplied RGBA.
    pub fn render_page(&self, index: usize, target_width: f32) -> Result<RenderedPage, PdfError> {
        let page = self
            .pdf
            .pages()
            .get(index)
            .ok_or_else(|| PdfError::Render("页码超出范围".to_owned()))?;
        let (width, height) = page.render_dimensions();
        if width <= 0.0 || height <= 0.0 {
            return Err(PdfError::Render("页面尺寸无效".to_owned()));
        }
        let mut scale = (target_width / width).clamp(0.05, 4.0);
        // Guard against pathological zoom levels allocating enormous buffers.
        let max_pixels = 40_000_000.0;
        let pixels = (width * scale) * (height * scale);
        if pixels > max_pixels {
            scale *= (max_pixels / pixels).sqrt();
        }
        let pixmap = render(
            page,
            &RenderCache::new(),
            &interpreter_settings(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let width = u32::from(pixmap.width());
        let height = u32::from(pixmap.height());
        let rgba = pixmap.take_rgba8(ImageAlphaType::Alpha);
        Ok(RenderedPage {
            width,
            height,
            rgba,
        })
    }
}

/// System CJK fallback for PDFs that rely on non-embedded fonts.
static CJK_FONT: OnceLock<Option<FontData>> = OnceLock::new();

fn cjk_font() -> Option<FontData> {
    CJK_FONT
        .get_or_init(|| {
            let candidates = if cfg!(target_os = "macos") {
                vec![
                    "/Library/Fonts/Arial Unicode.ttf",
                    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                ]
            } else if cfg!(target_os = "windows") {
                vec![
                    "C:\\Windows\\Fonts\\simsun.ttc",
                    "C:\\Windows\\Fonts\\msyh.ttc",
                ]
            } else {
                vec![
                    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                ]
            };
            candidates
                .into_iter()
                .find_map(|path| std::fs::read(path).ok())
                .map(|bytes| Arc::new(bytes) as FontData)
        })
        .clone()
}

fn interpreter_settings() -> InterpreterSettings {
    let cjk = cjk_font();
    InterpreterSettings {
        font_resolver: Arc::new(move |query| match query {
            FontQuery::Standard(font) => Some(font.get_font_data()),
            FontQuery::Fallback(font) => cjk
                .clone()
                .map(|data| (data, 0))
                .or_else(|| Some(font.pick_standard_font().get_font_data())),
        }),
        ..Default::default()
    }
}

pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RenderedPage {
    pub fn color_image(&self) -> ColorImage {
        ColorImage::from_rgba_unmultiplied([self.width as usize, self.height as usize], &self.rgba)
    }
}

type ColorImage = egui::ColorImage;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PdfFit {
    #[default]
    Width,
    Page,
    Actual,
}

/// What the left sidebar shows when open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PdfSidebarTab {
    #[default]
    Thumbnails,
    Outline,
}

pub struct PdfView {
    document: PdfDocument,
    meta: DocumentMeta,
    zoom: f32,
    fit: PdfFit,
    rotation: u8,
    current_page: usize,
    textures: HashMap<(usize, u32, u8), TextureHandle>,
    thumbnails: HashMap<usize, TextureHandle>,
    search: String,
    search_open: bool,
    search_focus: bool,
    page_hits: Vec<usize>,
    hit_pages: Vec<usize>,
    page_matches: Vec<Vec<std::ops::Range<usize>>>,
    hit_index: usize,
    show_thumbnails: bool,
    sidebar_drawer: bool,
    sidebar_tab: PdfSidebarTab,
    scroll_to_page: Option<usize>,
    selection: Option<PdfSelection>,
    page_input: String,
    page_input_page: usize,
    /// Host owns the document header (file info + copy); hide the viewer's
    /// duplicate copy-current-page action.
    host_chrome: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PdfSelection {
    anchor_page: usize,
    anchor: usize,
    focus_page: usize,
    focus: usize,
}

impl PdfView {
    pub fn new(document: PdfDocument) -> Self {
        let page_count = document.page_count();
        let title = document.title().to_owned();
        let meta = DocumentMeta {
            id: danmo_document_core::DocumentId::new(title.clone()),
            title,
            kind: DocumentKind::Pdf,
            capabilities: DocumentCapabilities::for_kind(&DocumentKind::Pdf),
            save_policy: SavePolicy::ReadOnly,
            load_state: danmo_document_core::LoadState::Ready,
            source_path: None,
            dirty: false,
        };
        Self {
            document,
            meta,
            zoom: 1.0,
            fit: PdfFit::Width,
            rotation: 0,
            current_page: 0,
            textures: HashMap::new(),
            thumbnails: HashMap::new(),
            search: String::new(),
            search_open: false,
            search_focus: false,
            page_hits: vec![0; page_count],
            hit_pages: Vec::new(),
            page_matches: vec![Vec::new(); page_count],
            hit_index: 0,
            show_thumbnails: true,
            sidebar_drawer: false,
            sidebar_tab: PdfSidebarTab::Thumbnails,
            scroll_to_page: None,
            selection: None,
            page_input: "1".to_owned(),
            page_input_page: 0,
            host_chrome: false,
        }
    }

    /// The host renders its own document header (file info, mode switch and
    /// copy actions). Hides the viewer's copy-current-page button so the two
    /// chrome layers do not duplicate each other.
    pub fn host_chrome(mut self, host_chrome: bool) -> Self {
        self.host_chrome = host_chrome;
        self
    }

    pub fn set_host_chrome(&mut self, host_chrome: bool) {
        self.host_chrome = host_chrome;
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, PdfError> {
        Ok(Self::new(PdfDocument::from_bytes(bytes)?))
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, PdfError> {
        Ok(Self::new(PdfDocument::from_path(path)?))
    }

    pub fn page_count(&self) -> usize {
        self.document.page_count()
    }

    /// Plain text of every page joined in document order.
    pub fn full_text(&self) -> String {
        (0..self.page_count())
            .map(|page| self.document.page_plain_text(page))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    pub fn current_page(&self) -> usize {
        self.current_page
    }

    pub fn page_text(&self, index: usize) -> &PageText {
        self.document.page_text(index)
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn fit(&self) -> PdfFit {
        self.fit
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.5, 3.0);
    }

    pub fn set_fit(&mut self, fit: PdfFit) {
        self.fit = fit;
    }

    /// Clockwise page rotation in quarter turns (0–3).
    pub fn rotation(&self) -> u8 {
        self.rotation
    }

    pub fn set_rotation(&mut self, quarter_turns: u8) {
        let rotation = quarter_turns % 4;
        if rotation != self.rotation {
            self.rotation = rotation;
            self.textures.clear();
            self.thumbnails.clear();
        }
    }

    /// Rotate every page view clockwise by 90 degrees.
    pub fn rotate_cw(&mut self) {
        self.set_rotation((self.rotation + 1) % 4);
    }

    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.page_hits = vec![0; self.page_count()];
        self.page_matches = vec![Vec::new(); self.page_count()];
        self.hit_pages.clear();
        if !self.search.is_empty() {
            for index in 0..self.page_count() {
                let ranges = self.document.page_text(index).find(&self.search);
                let count = ranges.len();
                self.page_hits[index] = count;
                self.page_matches[index] = ranges;
                if count > 0 {
                    self.hit_pages.push(index);
                }
            }
        }
        self.hit_index = 0;
        if let Some(page) = self.hit_pages.first().copied() {
            self.scroll_to_page = Some(page);
        }
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn search_hits(&self) -> usize {
        self.page_hits.iter().sum()
    }

    pub fn search_hit_pages(&self) -> &[usize] {
        &self.hit_pages
    }

    /// Index of the active search match across all pages.
    pub fn hit_index(&self) -> usize {
        self.hit_index
    }

    /// Jump to the next search match across all pages, wrapping at the end.
    pub fn next_hit(&mut self) {
        let total = self.search_hits();
        if total == 0 {
            return;
        }
        self.hit_index = (self.hit_index + 1) % total;
        self.scroll_to_current_hit();
    }

    /// Jump to the previous search match across all pages, wrapping at the start.
    pub fn prev_hit(&mut self) {
        let total = self.search_hits();
        if total == 0 {
            return;
        }
        self.hit_index = if self.hit_index == 0 {
            total - 1
        } else {
            self.hit_index - 1
        };
        self.scroll_to_current_hit();
    }

    fn scroll_to_current_hit(&mut self) {
        if let Some(page) = hit_page_index(&self.page_hits, self.hit_index) {
            self.scroll_to_page(page);
        }
    }

    pub fn show_thumbnails(&self) -> bool {
        self.show_thumbnails
    }

    pub fn set_show_thumbnails(&mut self, show: bool) {
        self.show_thumbnails = show;
    }

    /// The document outline (bookmarks), nested as the PDF stores it.
    pub fn outline(&self) -> &[PdfOutlineItem] {
        self.document.outline()
    }

    pub fn sidebar_tab(&self) -> PdfSidebarTab {
        self.sidebar_tab
    }

    /// Switch the sidebar between page thumbnails and the document outline.
    pub fn set_sidebar_tab(&mut self, tab: PdfSidebarTab) {
        self.sidebar_tab = tab;
    }

    pub fn scroll_to_page(&mut self, page: usize) {
        self.scroll_to_page = Some(page.min(self.page_count().saturating_sub(1)));
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// Select a glyph range on a page (used by selection tests and host integrations).
    pub fn select_range(&mut self, page: usize, start: usize, end: usize) {
        let page = page.min(self.page_count().saturating_sub(1));
        let count = self.document.page_text(page).glyphs.len();
        if count == 0 {
            return;
        }
        let start = start.min(count - 1);
        let end = end.min(count - 1);
        self.selection = Some(PdfSelection {
            anchor_page: page,
            anchor: start,
            focus_page: page,
            focus: end,
        });
        self.current_page = page;
    }

    /// Select the word containing a glyph on a page.
    pub fn select_word(&mut self, page: usize, glyph: usize) -> bool {
        let page = page.min(self.page_count().saturating_sub(1));
        let Some(range) = self.document.page_text(page).word_range(glyph) else {
            return false;
        };
        self.selection = Some(PdfSelection {
            anchor_page: page,
            anchor: range.start,
            focus_page: page,
            focus: range.end - 1,
        });
        self.current_page = page;
        true
    }

    /// Extend the current selection's focus (or start one) to a glyph,
    /// keeping the existing anchor when present.
    pub fn extend_selection_to(&mut self, page: usize, glyph: usize) {
        let page = page.min(self.page_count().saturating_sub(1));
        let count = self.document.page_text(page).glyphs.len();
        if count == 0 {
            return;
        }
        let glyph = glyph.min(count - 1);
        if let Some(selection) = &mut self.selection {
            selection.focus_page = page;
            selection.focus = glyph;
        } else {
            self.selection = Some(PdfSelection {
                anchor_page: page,
                anchor: glyph,
                focus_page: page,
                focus: glyph,
            });
        }
        self.current_page = page;
    }

    /// Select a glyph range across pages, from (anchor_page, anchor) to
    /// (focus_page, focus), inclusive.
    pub fn select_span(
        &mut self,
        anchor_page: usize,
        anchor: usize,
        focus_page: usize,
        focus: usize,
    ) {
        let last = self.page_count().saturating_sub(1);
        let anchor_page = anchor_page.min(last);
        let focus_page = focus_page.min(last);
        let anchor_count = self.document.page_text(anchor_page).glyphs.len();
        let focus_count = self.document.page_text(focus_page).glyphs.len();
        if anchor_count == 0 || focus_count == 0 {
            return;
        }
        self.selection = Some(PdfSelection {
            anchor_page,
            anchor: anchor.min(anchor_count - 1),
            focus_page,
            focus: focus.min(focus_count - 1),
        });
        self.current_page = focus_page;
    }

    pub fn selection_text(&self) -> Option<String> {
        let selection = self.selection?;
        let end_page = selection.anchor_page.max(selection.focus_page);
        if end_page >= self.page_count() {
            return None;
        }
        let pages: Vec<&PageText> = (0..=end_page)
            .map(|page| self.document.page_text(page))
            .collect();
        selection_text_from(&pages, selection)
    }

    fn selection_range_on_page(&self, page: usize) -> Option<(usize, usize)> {
        let selection = self.selection?;
        let len = self.document.page_text(page).glyphs.len();
        page_selection_range(selection, page, len)
    }

    fn copy_text(&self, ctx: &egui::Context) {
        let text = self
            .selection_text()
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| self.page_text(self.current_page).plain_text());
        if !text.is_empty() {
            ctx.copy_text(text);
        }
    }

    fn texture_for(
        &mut self,
        ctx: &egui::Context,
        page: usize,
        target_width: f32,
        rotation: u8,
    ) -> Option<TextureHandle> {
        if target_width < 1.0 {
            return None;
        }
        let bucket = (target_width / 64.0).round().max(1.0) as u32;
        let key = (page, bucket, rotation);
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.clone());
        }
        let page_info = self.document.pages().get(page)?;
        let display_width = bucket as f32 * 64.0;
        let source_width = if rotation % 2 == 1 && page_info.height > 0.0 {
            display_width * page_info.width / page_info.height
        } else {
            display_width
        };
        let rendered = self.document.render_page(page, source_width).ok()?;
        let (rgba, width, height) = rotate_rgba(
            rendered.rgba,
            rendered.width as usize,
            rendered.height as usize,
            rotation,
        );
        let image = ColorImage::from_rgba_unmultiplied([width, height], &rgba);
        let name = format!("danmo-pdf-{page}-{bucket}-{rotation}");
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        if self.textures.len() > 24 {
            self.textures.clear();
        }
        self.textures.insert(key, texture.clone());
        Some(texture)
    }

    fn thumbnail_for(
        &mut self,
        ctx: &egui::Context,
        page: usize,
        rotation: u8,
    ) -> Option<TextureHandle> {
        if let Some(texture) = self.thumbnails.get(&page) {
            return Some(texture.clone());
        }
        let page_info = self.document.pages().get(page)?;
        let source_width = if rotation % 2 == 1 && page_info.height > 0.0 {
            108.0 * page_info.width / page_info.height
        } else {
            108.0
        };
        let rendered = self.document.render_page(page, source_width).ok()?;
        let (rgba, width, height) = rotate_rgba(
            rendered.rgba,
            rendered.width as usize,
            rendered.height as usize,
            rotation,
        );
        let image = ColorImage::from_rgba_unmultiplied([width, height], &rgba);
        let texture = ctx.load_texture(
            format!("danmo-pdf-thumb-{page}"),
            image,
            TextureOptions::LINEAR,
        );
        self.thumbnails.insert(page, texture.clone());
        Some(texture)
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let total = self.page_count().max(1);
        if self.page_input_page != self.current_page {
            self.page_input = (self.current_page + 1).to_string();
            self.page_input_page = self.current_page;
        }
        let mut page_input = std::mem::take(&mut self.page_input);
        let mut jump_to: Option<usize> = None;
        let compact = ui.available_width() < danmo_ui_core::spec::layout::COMPACT;
        let sidebar_open = if compact {
            self.sidebar_drawer
        } else {
            self.show_thumbnails
        };
        ui.horizontal_wrapped(|ui| {
            if IconButton::new(Icon::ChevronLeft, "上一页")
                .enabled(self.current_page > 0)
                .show(ui)
                .clicked()
            {
                self.scroll_to_page(self.current_page.saturating_sub(1));
            }
            let response = TextInput::new(&mut page_input)
                .accessible_name("页码")
                .width(42.0)
                .show(ui);
            let enter =
                ui.input(|input| input.key_pressed(egui::Key::Enter) && response.has_focus());
            if enter || response.lost_focus() {
                match page_input.trim().parse::<usize>() {
                    Ok(page) if (1..=total).contains(&page) => jump_to = Some(page - 1),
                    _ => page_input = (self.current_page + 1).to_string(),
                }
            }
            ui.label(
                egui::RichText::new(format!("/ {total}"))
                    .font(theme.font_id(TextRole::Caption))
                    .color(theme.palette.label_secondary),
            );
            if IconButton::new(Icon::ChevronRight, "下一页")
                .enabled(self.current_page + 1 < total)
                .show(ui)
                .clicked()
            {
                self.scroll_to_page(self.current_page + 1);
            }
            if IconButton::new(Icon::PanelRight, "缩略图")
                .selected(sidebar_open && self.sidebar_tab == PdfSidebarTab::Thumbnails)
                .show(ui)
                .clicked()
            {
                if sidebar_open && self.sidebar_tab == PdfSidebarTab::Thumbnails {
                    self.show_thumbnails = false;
                    self.sidebar_drawer = false;
                } else {
                    self.show_thumbnails = true;
                    self.sidebar_drawer = compact;
                    self.sidebar_tab = PdfSidebarTab::Thumbnails;
                }
            }
            if !self.document.outline().is_empty()
                && IconButton::new(Icon::List, "文档大纲")
                    .selected(sidebar_open && self.sidebar_tab == PdfSidebarTab::Outline)
                    .show(ui)
                    .clicked()
            {
                if sidebar_open && self.sidebar_tab == PdfSidebarTab::Outline {
                    self.show_thumbnails = false;
                    self.sidebar_drawer = false;
                } else {
                    self.show_thumbnails = true;
                    self.sidebar_drawer = compact;
                    self.sidebar_tab = PdfSidebarTab::Outline;
                }
            }
            if !self.host_chrome
                && IconButton::new(Icon::Copy, "复制本页文本")
                    .size(ControlSize::Small)
                    .show(ui)
                    .clicked()
            {
                self.copy_text(ui.ctx());
            }
            if IconButton::new(Icon::Copy, "复制全部文本")
                .size(ControlSize::Small)
                .show(ui)
                .clicked()
            {
                let text = self.full_text();
                if !text.is_empty() {
                    ui.ctx().copy_text(text);
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                self.zoom = (self.zoom - 0.1).max(0.5);
            }
            ui.label(
                egui::RichText::new(format!("{:.0}%", self.zoom * 100.0))
                    .font(theme.font_id(TextRole::MonoSmall))
                    .color(theme.palette.label_secondary),
            );
            if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                self.zoom = (self.zoom + 0.1).min(3.0);
            }
            let fits = [
                (PdfFit::Width, "宽度"),
                (PdfFit::Page, "页面"),
                (PdfFit::Actual, "原始"),
            ];
            let mut fit = self.fit;
            if Segmented::new("pdf-fit", &mut fit, &fits)
                .show(ui)
                .changed()
            {
                self.fit = fit;
                self.zoom = 1.0;
            }
            if IconButton::new(Icon::Refresh, "旋转页面")
                .show(ui)
                .clicked()
            {
                self.rotate_cw();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.search_hits() > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}/{} 处 · {} 页",
                            self.hit_index + 1,
                            self.search_hits(),
                            self.hit_pages.len()
                        ))
                        .font(theme.small_font())
                        .color(theme.palette.label_tertiary),
                    );
                    if IconButton::new(Icon::ChevronRight, "下一个命中")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        self.next_hit();
                    }
                    if IconButton::new(Icon::ChevronLeft, "上一个命中")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        self.prev_hit();
                    }
                }
                let search_visible = !compact || self.search_open || !self.search.is_empty();
                if compact
                    && IconButton::new(Icon::Search, "搜索 PDF")
                        .selected(search_visible)
                        .show(ui)
                        .clicked()
                {
                    if search_visible {
                        self.search_open = false;
                        self.search_focus = false;
                        self.set_search("");
                    } else {
                        self.search_open = true;
                        self.search_focus = true;
                    }
                }
                if search_visible {
                    let mut query = self.search.clone();
                    let response = TextInput::new(&mut query)
                        .placeholder("搜索 PDF 文本…")
                        .accessible_name("搜索 PDF 文本")
                        .icon(Icon::Search)
                        .width(if compact {
                            188.0_f32.min(ui.available_width().max(160.0))
                        } else {
                            150.0_f32.min(ui.available_width().max(96.0))
                        })
                        .show(ui);
                    if self.search_focus {
                        response.request_focus();
                        self.search_focus = false;
                    }
                    if response.changed() {
                        self.set_search(query);
                    }
                }
            });
        });
        self.page_input = page_input;
        if let Some(page) = jump_to {
            self.page_input_page = page;
            self.page_input = (page + 1).to_string();
            self.scroll_to_page(page);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(egui::Color32::TRANSPARENT)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.toolbar(ui);
            });
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(ui.min_rect().left(), ui.cursor().top() - 1.0),
                egui::Vec2::new(ui.available_width(), 1.0),
            ),
            egui::CornerRadius::ZERO,
            theme.palette.border_hairline,
        );

        let available = ui.available_size();
        let compact = available.x < danmo_ui_core::spec::layout::COMPACT;
        ui.horizontal_top(|ui| {
            if self.show_thumbnails && !compact {
                ui.allocate_ui_with_layout(
                    egui::Vec2::new(126.0, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.thumbnails(ui),
                );
                ui.add_space(6.0);
            }
            ui.allocate_ui_with_layout(
                egui::Vec2::new((ui.available_width()).max(120.0), available.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.pages(ui),
            );
        });
        if compact {
            let mut open = self.sidebar_drawer;
            let title = match self.sidebar_tab {
                PdfSidebarTab::Thumbnails => "缩略图",
                PdfSidebarTab::Outline => "大纲",
            };
            Drawer::left("danmo-pdf-sidebar", &mut open)
                .title(title)
                .width(240.0)
                .show(ui.ctx(), |ui| self.thumbnails(ui));
            self.sidebar_drawer = open;
        } else {
            self.sidebar_drawer = false;
        }
    }

    fn outline_list(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let items = self.document.outline().to_vec();
        let mut scroll = None;
        egui::ScrollArea::vertical()
            .id_salt("danmo-pdf-outline")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_outline_items(ui, &theme, &items, 0, self.current_page, &mut scroll);
            });
        if let Some(page) = scroll {
            self.scroll_to_page(page);
        }
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let has_outline = !self.document.outline().is_empty();
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(6, 6))
            .show(ui, |ui| {
                if has_outline {
                    let mut tab = self.sidebar_tab;
                    let tabs = [
                        (PdfSidebarTab::Thumbnails, "缩略图"),
                        (PdfSidebarTab::Outline, "大纲"),
                    ];
                    if Segmented::new("pdf-sidebar-tab", &mut tab, &tabs)
                        .show(ui)
                        .changed()
                    {
                        self.sidebar_tab = tab;
                    }
                    ui.add_space(4.0);
                }
                if has_outline && self.sidebar_tab == PdfSidebarTab::Outline {
                    self.outline_list(ui);
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("danmo-pdf-thumbs")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for page in 0..self.page_count() {
                            let (rect, response) = ui.allocate_exact_size(
                                egui::Vec2::new(ui.available_width(), 92.0),
                                egui::Sense::click(),
                            );
                            let selected = page == self.current_page;
                            if selected {
                                ui.painter().rect_filled(
                                    rect,
                                    egui::CornerRadius::same(theme.radius.button),
                                    theme.palette.accent_tint,
                                );
                            } else if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    egui::CornerRadius::same(theme.radius.button),
                                    theme.palette.surface_inset_hover,
                                );
                            }
                            let image_rect = egui::Rect::from_min_size(
                                egui::Pos2::new(rect.left() + 8.0, rect.top() + 6.0),
                                egui::Vec2::new(rect.width() - 16.0, 66.0),
                            );
                            if let Some(texture) = self.thumbnail_for(ui.ctx(), page, self.rotation)
                            {
                                let size = texture.resolution_vec2();
                                let scale =
                                    (image_rect.width() / size.x).min(image_rect.height() / size.y);
                                let draw =
                                    egui::Rect::from_center_size(image_rect.center(), size * scale);
                                ui.painter().image(
                                    texture.id(),
                                    draw,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().rect_filled(
                                    image_rect,
                                    egui::CornerRadius::same(2),
                                    theme.palette.fill_secondary,
                                );
                            }
                            let label = ui.painter().layout_no_wrap(
                                format!("{}", page + 1),
                                theme.font_id(TextRole::Caption),
                                theme.palette.label_tertiary,
                            );
                            ui.painter().galley(
                                egui::Pos2::new(
                                    rect.center().x - label.size().x / 2.0,
                                    rect.bottom() - 18.0,
                                ),
                                label,
                                theme.palette.label_tertiary,
                            );
                            if response.clicked() {
                                self.scroll_to_page(page);
                            }
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::Button,
                                    true,
                                    selected,
                                    format!("第 {} 页", page + 1),
                                )
                            });
                        }
                    });
            });
    }

    fn pages(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let ppp = ui.ctx().pixels_per_point();
        let rotation = self.rotation;
        let pane_width = ui.available_width().max(240.0);
        let pane_height = ui.available_height().max(200.0);
        let sizes: Vec<(f32, f32)> = self
            .document
            .pages()
            .iter()
            .map(|page| {
                let ratio = if page.width > 0.0 {
                    if rotation % 2 == 1 {
                        page.width / page.height.max(1.0)
                    } else {
                        page.height / page.width
                    }
                } else if rotation % 2 == 1 {
                    1.0 / 1.35
                } else {
                    1.35
                };
                let width = match self.fit {
                    PdfFit::Width => (pane_width - 44.0).max(200.0) * self.zoom,
                    PdfFit::Page => {
                        let max_w = (pane_width - 44.0).max(200.0);
                        let max_h = (pane_height - 44.0).max(200.0);
                        max_w.min(max_h / ratio) * self.zoom
                    }
                    PdfFit::Actual => 595.0 * self.zoom,
                };
                let width = width.min(pane_width - 12.0);
                (width, width * ratio)
            })
            .collect();
        let gaps = 16.0;
        let mut offsets = Vec::with_capacity(sizes.len());
        let mut y = 0.0;
        for (_, height) in &sizes {
            offsets.push(y);
            y += height + gaps;
        }
        let total_height = y.max(1.0);

        egui::ScrollArea::vertical()
            .id_salt("danmo-pdf-pages")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, _viewport| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::new(ui.available_width(), total_height),
                    egui::Sense::hover(),
                );
                let mut visible_page: Option<(usize, f32)> = None;
                for (index, (width, height)) in sizes.iter().enumerate() {
                    let top = rect.top() + offsets.get(index).copied().unwrap_or(0.0);
                    let page_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.center().x - width / 2.0, top),
                        egui::Vec2::new(*width, *height),
                    );
                    let clip = ui.clip_rect();
                    let visible = page_rect.intersects(clip);
                    if visible {
                        let overlap = page_rect.intersect(clip);
                        let area = overlap.width().max(0.0) * overlap.height().max(0.0);
                        if visible_page.is_none_or(|(_, best)| area > best) {
                            visible_page = Some((index, area));
                        }
                    }
                    if !visible {
                        continue;
                    }
                    ui.painter().rect_filled(
                        page_rect.expand(1.0),
                        egui::CornerRadius::same(3),
                        theme.palette.shadow,
                    );
                    ui.painter().rect_filled(
                        page_rect,
                        egui::CornerRadius::same(2),
                        Color32::WHITE,
                    );
                    if let Some(texture) = self.texture_for(ui.ctx(), index, width * ppp, rotation)
                    {
                        ui.painter().image(
                            texture.id(),
                            page_rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        let galley = ui.painter().layout_no_wrap(
                            "正在渲染页面…".to_owned(),
                            theme.font_id(TextRole::Caption),
                            theme.palette.label_tertiary,
                        );
                        ui.painter().galley(
                            page_rect.center() - galley.size() / 2.0,
                            galley,
                            theme.palette.label_tertiary,
                        );
                    }

                    let page_info = &self.document.pages()[index];
                    let page_text = self.document.page_text(index);
                    let response = ui.interact(
                        page_rect,
                        ui.scope_id().with(("danmo-pdf-page", index)),
                        egui::Sense::click_and_drag(),
                    );
                    let point_to_view = |pos: egui::Pos2| {
                        let du = ((pos.x - page_rect.left()) / page_rect.width()).clamp(0.0, 1.0);
                        let dv = ((pos.y - page_rect.top()) / page_rect.height()).clamp(0.0, 1.0);
                        let (u, v) = unrotate_norm(du, dv, rotation);
                        (u * page_info.width, v * page_info.height)
                    };
                    let mut link_active = false;
                    for (link_index, link) in page_info.links.iter().enumerate() {
                        let link_rect = display_rect_for(page_rect, page_info, link.rect, rotation);
                        let link_response = ui
                            .interact(
                                link_rect,
                                ui.scope_id().with(("danmo-pdf-link", index, link_index)),
                                egui::Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let link_label = match &link.target {
                            PdfLinkTarget::Url(url) => format!("链接：{url}"),
                            PdfLinkTarget::Page(page) => format!("跳转到第 {} 页", page + 1),
                        };
                        link_response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Link, true, link_label.clone())
                        });
                        if link_response.hovered() || link_response.has_focus() {
                            ui.painter().rect_filled(
                                link_rect,
                                egui::CornerRadius::same(2),
                                theme.palette.accent_tint,
                            );
                        }
                        let shortcut = link_response.has_focus()
                            && ui.input(|input| {
                                input.key_pressed(egui::Key::Enter)
                                    || input.key_pressed(egui::Key::Space)
                            });
                        if link_response.clicked() || shortcut {
                            match &link.target {
                                PdfLinkTarget::Url(url) => {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                                }
                                PdfLinkTarget::Page(page) => {
                                    let target = (*page).min(self.page_count().saturating_sub(1));
                                    self.current_page = target;
                                    self.selection = None;
                                    self.scroll_to_page = Some(target);
                                }
                            }
                        }
                        if link_response.clicked()
                            || shortcut
                            || link_response.hovered()
                            || link_response.has_focus()
                        {
                            link_active = true;
                        }
                    }
                    if !link_active && response.double_clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let (x, y) = point_to_view(pos);
                            if let Some(glyph) = page_text.nearest(x, y) {
                                if let Some(range) = page_text.word_range(glyph) {
                                    self.selection = Some(PdfSelection {
                                        anchor_page: index,
                                        anchor: range.start,
                                        focus_page: index,
                                        focus: range.end - 1,
                                    });
                                    self.current_page = index;
                                }
                            }
                        }
                    } else if !link_active && response.clicked() {
                        let shift = ui.input(|input| input.modifiers.shift);
                        if shift && self.selection.is_some() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (x, y) = point_to_view(pos);
                                if let Some(glyph) = page_text.nearest(x, y) {
                                    if let Some(selection) = &mut self.selection {
                                        selection.focus_page = index;
                                        selection.focus = glyph;
                                    }
                                    self.current_page = index;
                                }
                            }
                        } else {
                            self.selection = None;
                            self.current_page = index;
                        }
                    }
                    if !link_active && response.drag_started() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let (x, y) = point_to_view(pos);
                            if let Some(glyph) = page_text.nearest(x, y) {
                                self.selection = Some(PdfSelection {
                                    anchor_page: index,
                                    anchor: glyph,
                                    focus_page: index,
                                    focus: glyph,
                                });
                                self.current_page = index;
                            }
                        }
                    }
                    if !link_active && response.dragged() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let target_page = (0..sizes.len())
                                .min_by(|a, b| {
                                    page_distance(pos, rect, &offsets, &sizes, *a)
                                        .total_cmp(&page_distance(pos, rect, &offsets, &sizes, *b))
                                })
                                .unwrap_or(index);
                            let target_rect = page_rect_for(rect, &sizes, &offsets, target_page);
                            let target_info = &self.document.pages()[target_page];
                            let target_text = self.document.page_text(target_page);
                            if target_info.width > 0.0 && target_info.height > 0.0 {
                                let du = ((pos.x - target_rect.left()) / target_rect.width())
                                    .clamp(0.0, 1.0);
                                let dv = ((pos.y - target_rect.top()) / target_rect.height())
                                    .clamp(0.0, 1.0);
                                let (u, v) = unrotate_norm(du, dv, rotation);
                                let x = (u * target_info.width).clamp(0.0, target_info.width);
                                let y = (v * target_info.height).clamp(0.0, target_info.height);
                                if let Some(glyph) = target_text.nearest(x, y) {
                                    if let Some(selection) = &mut self.selection {
                                        selection.focus_page = target_page;
                                        selection.focus = glyph;
                                    } else {
                                        self.selection = Some(PdfSelection {
                                            anchor_page: target_page,
                                            anchor: glyph,
                                            focus_page: target_page,
                                            focus: glyph,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    if response.hovered()
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::COMMAND, egui::Key::C)
                        })
                        && self.selection.is_some()
                    {
                        self.copy_text(ui.ctx());
                    }

                    if !self.search.is_empty() {
                        let base = page_hit_base(&self.page_hits, index);
                        if let Some(matches) = self.page_matches.get(index) {
                            for (local_index, range) in matches.iter().enumerate() {
                                // Painted over the page raster, so keep it translucent.
                                let fill = danmo_ui_core::with_alpha(
                                    theme.palette.find_highlight,
                                    if base + local_index == self.hit_index {
                                        150
                                    } else {
                                        80
                                    },
                                );
                                paint_glyph_range(
                                    ui,
                                    page_rect,
                                    page_info,
                                    page_text,
                                    range.clone(),
                                    fill,
                                    rotation,
                                );
                            }
                        }
                    }
                    if self.selection.is_some() {
                        if let Some((start, end)) = self.selection_range_on_page(index) {
                            paint_glyph_range(
                                ui,
                                page_rect,
                                page_info,
                                page_text,
                                start..end + 1,
                                theme.palette.accent_tint_strong,
                                rotation,
                            );
                        }
                    }

                    let label = ui.painter().layout_no_wrap(
                        format!("{}", index + 1),
                        theme.font_id(TextRole::Caption),
                        theme.palette.label_tertiary,
                    );
                    ui.painter().galley(
                        egui::Pos2::new(
                            page_rect.right() + 6.0,
                            page_rect.bottom() - label.size().y,
                        ),
                        label,
                        theme.palette.label_tertiary,
                    );
                }
                let mut scrolled_to = None;
                if let Some(page) = self.scroll_to_page.take() {
                    scrolled_to = Some(page);
                    if let (Some(offset), Some((_, height))) = (offsets.get(page), sizes.get(page))
                    {
                        let top = rect.top() + offset;
                        ui.scroll_to_rect(
                            egui::Rect::from_min_size(
                                egui::Pos2::new(rect.left(), top),
                                egui::Vec2::new(rect.width(), *height),
                            ),
                            Some(egui::Align::TOP),
                        );
                    }
                }
                if scrolled_to.is_none() {
                    if let Some((page, _)) = visible_page {
                        self.current_page = page;
                    }
                }
            });
    }
}

fn page_rect_for(
    bounds: egui::Rect,
    sizes: &[(f32, f32)],
    offsets: &[f32],
    page: usize,
) -> egui::Rect {
    let (width, height) = sizes[page];
    let top = bounds.top() + offsets[page];
    egui::Rect::from_min_size(
        egui::Pos2::new(bounds.center().x - width / 2.0, top),
        egui::Vec2::new(width, height),
    )
}

fn page_distance(
    pos: egui::Pos2,
    bounds: egui::Rect,
    offsets: &[f32],
    sizes: &[(f32, f32)],
    page: usize,
) -> f32 {
    let rect = page_rect_for(bounds, sizes, offsets, page);
    let dx = if pos.x < rect.left() {
        rect.left() - pos.x
    } else if pos.x > rect.right() {
        pos.x - rect.right()
    } else {
        0.0
    };
    let dy = if pos.y < rect.top() {
        rect.top() - pos.y
    } else if pos.y > rect.bottom() {
        pos.y - rect.bottom()
    } else {
        0.0
    };
    dx * dx + dy * dy
}

fn rotate_norm(u: f32, v: f32, rotation: u8) -> (f32, f32) {
    match rotation % 4 {
        0 => (u, v),
        1 => (1.0 - v, u),
        2 => (1.0 - u, 1.0 - v),
        _ => (v, 1.0 - u),
    }
}

fn unrotate_norm(du: f32, dv: f32, rotation: u8) -> (f32, f32) {
    match rotation % 4 {
        0 => (du, dv),
        1 => (dv, 1.0 - du),
        2 => (1.0 - du, 1.0 - dv),
        _ => (1.0 - dv, du),
    }
}

fn rotate_rgba(
    rgba: Vec<u8>,
    width: usize,
    height: usize,
    rotation: u8,
) -> (Vec<u8>, usize, usize) {
    let rotation = rotation % 4;
    if rotation == 0 || width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return (rgba, width, height);
    }
    let (new_width, new_height) = if rotation % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    };
    let mut out = vec![0u8; rgba.len()];
    for y in 0..height {
        for x in 0..width {
            let (nx, ny) = match rotation {
                1 => (height - 1 - y, x),
                2 => (width - 1 - x, height - 1 - y),
                _ => (y, width - 1 - x),
            };
            let src = (y * width + x) * 4;
            let dst = (ny * new_width + nx) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    (out, new_width, new_height)
}

fn display_rect_for(
    page_rect: egui::Rect,
    page_info: &PdfPageInfo,
    rect: [f32; 4],
    rotation: u8,
) -> egui::Rect {
    if page_info.width <= 0.0 || page_info.height <= 0.0 {
        return page_rect;
    }
    let corners = [
        (rect[0], rect[1]),
        (rect[2], rect[1]),
        (rect[2], rect[3]),
        (rect[0], rect[3]),
    ];
    let mut min = egui::pos2(f32::INFINITY, f32::INFINITY);
    let mut max = egui::pos2(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in corners {
        let (u, v) = rotate_norm(
            (x / page_info.width).clamp(0.0, 1.0),
            (y / page_info.height).clamp(0.0, 1.0),
            rotation,
        );
        let point = egui::pos2(
            page_rect.left() + u * page_rect.width(),
            page_rect.top() + v * page_rect.height(),
        );
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    egui::Rect::from_min_max(min, max)
}

#[allow(clippy::too_many_arguments)]
fn paint_glyph_range(
    ui: &egui::Ui,
    page_rect: egui::Rect,
    page_info: &PdfPageInfo,
    page_text: &PageText,
    range: std::ops::Range<usize>,
    fill: Color32,
    rotation: u8,
) {
    if page_info.width <= 0.0 || page_info.height <= 0.0 {
        return;
    }
    let painter = ui.painter();
    for glyph in page_text.glyphs.iter().take(range.end).skip(range.start) {
        let points: Vec<egui::Pos2> = glyph
            .quad
            .iter()
            .map(|point| {
                let (u, v) = rotate_norm(
                    (point[0] / page_info.width).clamp(0.0, 1.0),
                    (point[1] / page_info.height).clamp(0.0, 1.0),
                    rotation,
                );
                egui::pos2(
                    page_rect.left() + u * page_rect.width(),
                    page_rect.top() + v * page_rect.height(),
                )
            })
            .collect();
        painter.add(egui::Shape::convex_polygon(
            points,
            fill,
            egui::Stroke::NONE,
        ));
    }
}

fn page_hit_base(page_hits: &[usize], page: usize) -> usize {
    page_hits.iter().take(page).sum()
}

fn show_outline_items(
    ui: &mut egui::Ui,
    theme: &danmo_ui_core::Theme,
    items: &[PdfOutlineItem],
    depth: usize,
    current_page: usize,
    scroll: &mut Option<usize>,
) {
    for item in items {
        let indent = 12.0 * depth as f32;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let label = match item.page {
                Some(page) => format!("{}  ·  第 {} 页", item.title, page + 1),
                None => item.title.clone(),
            };
            let selected = item.page == Some(current_page);
            let response = ui.selectable_label(
                selected,
                egui::RichText::new(label)
                    .font(theme.font_id(TextRole::Caption))
                    .color(if selected {
                        theme.palette.accent
                    } else {
                        theme.palette.label_primary
                    }),
            );
            if response.clicked() {
                if let Some(page) = item.page {
                    *scroll = Some(page);
                }
            }
        });
        if !item.children.is_empty() {
            show_outline_items(ui, theme, &item.children, depth + 1, current_page, scroll);
        }
    }
}

fn hit_page_index(page_hits: &[usize], target: usize) -> Option<usize> {
    let mut remaining = target;
    for (page, count) in page_hits.iter().enumerate() {
        if remaining < *count {
            return Some(page);
        }
        remaining = remaining.saturating_sub(*count);
    }
    None
}

fn ordered_selection(selection: PdfSelection) -> (usize, usize, usize, usize) {
    let forward =
        (selection.anchor_page, selection.anchor) <= (selection.focus_page, selection.focus);
    if forward {
        (
            selection.anchor_page,
            selection.anchor,
            selection.focus_page,
            selection.focus,
        )
    } else {
        (
            selection.focus_page,
            selection.focus,
            selection.anchor_page,
            selection.anchor,
        )
    }
}

fn page_selection_range(
    selection: PdfSelection,
    page: usize,
    glyph_count: usize,
) -> Option<(usize, usize)> {
    if glyph_count == 0 {
        return None;
    }
    let (start_page, start_glyph, end_page, end_glyph) = ordered_selection(selection);
    if page < start_page || page > end_page {
        return None;
    }
    let start = if page == start_page {
        start_glyph.min(glyph_count - 1)
    } else {
        0
    };
    let end = if page == end_page {
        end_glyph.min(glyph_count - 1)
    } else {
        glyph_count - 1
    };
    (start <= end).then_some((start, end))
}

fn selection_text_from(pages: &[&PageText], selection: PdfSelection) -> Option<String> {
    let (start_page, start_glyph, end_page, end_glyph) = ordered_selection(selection);
    if end_page >= pages.len() || start_page >= pages.len() {
        return None;
    }
    if start_glyph >= pages[start_page].glyphs.len() || end_glyph >= pages[end_page].glyphs.len() {
        return None;
    }
    let mut parts = Vec::new();
    for (page, page_text) in pages.iter().enumerate().take(end_page + 1).skip(start_page) {
        let Some((start, end)) = page_selection_range(selection, page, page_text.glyphs.len())
        else {
            continue;
        };
        let text = page_text.selection_text(start, end);
        if !text.is_empty() {
            parts.push(text);
        }
    }
    Some(parts.join("\n"))
}

impl DocumentView for PdfView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        PdfView::show(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pdf");

    #[test]
    fn loads_pages_and_text() {
        let view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        assert_eq!(view.page_count(), 1);
        assert!(
            view.page_text(0)
                .plain_text()
                .contains("DANMO-UI-PDF-SEARCH-TOKEN"),
            "extracted text: {:?}",
            view.page_text(0).plain_text()
        );
    }

    #[test]
    fn renders_a_page() {
        let document = PdfDocument::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        let page = document.render_page(0, 400.0).expect("render");
        assert!(page.width > 300);
        assert!(page.height > 400);
        assert_eq!(page.rgba.len(), (page.width * page.height * 4) as usize);
    }

    #[test]
    fn text_layer_has_glyph_boxes() {
        let view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        let text = view.page_text(0);
        assert!(text.glyphs.len() > 20);
        assert!(text.line_of.iter().any(|line| *line > 0));
        let first = &text.glyphs[0];
        assert!(first.rect[2] > first.rect[0]);
        assert!(view
            .page_text(0)
            .text_of(0..text.glyphs.len())
            .contains("Danmo UI"));
    }

    #[test]
    fn rotates_coordinates_and_buffers() {
        for rotation in 0..4u8 {
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.25, 0.75), (0.6, 0.1)] {
                let (du, dv) = rotate_norm(u, v, rotation);
                let (bu, bv) = unrotate_norm(du, dv, rotation);
                assert!((u - bu).abs() < 1e-6 && (v - bv).abs() < 1e-6);
            }
        }
        let pixels = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let (rotated, width, height) = rotate_rgba(pixels.clone(), 2, 2, 1);
        assert_eq!((width, height), (2, 2));
        assert_eq!(&rotated[0..4], &[9, 10, 11, 12]);
        assert_eq!(&rotated[12..16], &[5, 6, 7, 8]);
        let (back, width, height) = rotate_rgba(rotated, width, height, 3);
        assert_eq!((width, height), (2, 2));
        assert_eq!(back, pixels);
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        assert_eq!(view.rotation(), 0);
        view.rotate_cw();
        assert_eq!(view.rotation(), 1);
        for _ in 0..3 {
            view.rotate_cw();
        }
        assert_eq!(view.rotation(), 0);
    }

    #[test]
    fn page_fit_is_selectable() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        assert_eq!(view.fit(), PdfFit::Width);
        view.set_fit(PdfFit::Page);
        assert_eq!(view.fit(), PdfFit::Page);
        view.set_zoom(1.25);
        assert_eq!(view.zoom(), 1.25);
    }

    #[test]
    fn selection_uses_glyph_range() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        view.select_range(0, 0, 7);
        let selected = view.selection_text().expect("selection");
        assert!(selected.contains("Danmo"), "selected: {selected:?}");
        view.clear_selection();
        assert!(view.selection_text().is_none());
    }

    #[test]
    fn search_cycles_matches_across_pages() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        view.set_search("e");
        let total = view.search_hits();
        assert!(
            total > 1,
            "sample text should contain repeated matches: {total}"
        );
        assert_eq!(view.hit_index(), 0);
        view.next_hit();
        assert_eq!(view.hit_index(), 1);
        view.prev_hit();
        assert_eq!(view.hit_index(), 0);
        view.prev_hit();
        assert_eq!(view.hit_index(), total - 1);
        assert_eq!(hit_page_index(&[2, 0, 3], 0), Some(0));
        assert_eq!(hit_page_index(&[2, 0, 3], 2), Some(2));
        assert_eq!(hit_page_index(&[2, 0, 3], 4), Some(2));
        assert_eq!(hit_page_index(&[2, 0, 3], 5), None);
        assert_eq!(page_hit_base(&[2, 0, 3], 0), 0);
        assert_eq!(page_hit_base(&[2, 0, 3], 2), 2);
    }

    #[test]
    fn selects_words_and_extends_with_anchor() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        let range = view
            .page_text(0)
            .find("Danmo")
            .into_iter()
            .next()
            .expect("Danmo word");
        assert!(view.select_word(0, range.start));
        assert_eq!(view.selection_text().as_deref(), Some("Danmo"));
        let glyph_count = view.page_text(0).glyphs.len();
        view.extend_selection_to(0, (range.end + 1).min(glyph_count - 1));
        let text = view.selection_text().expect("extended selection");
        assert!(
            text.starts_with("Danmo") && text.len() > "Danmo".len(),
            "extended selection: {text:?}"
        );
    }

    #[test]
    fn cross_page_selection_joins_pages() {
        let glyph = |text: &str, x: f32| TextGlyph {
            text: text.to_owned(),
            rect: [x, 0.0, x + 10.0, 10.0],
            quad: [[x, 0.0], [x + 10.0, 0.0], [x + 10.0, 10.0], [x, 10.0]],
            direction: [1.0, 0.0],
        };
        let first = PageText {
            glyphs: vec![glyph("A", 0.0), glyph("B", 10.0)],
            line_of: vec![0, 0],
            space_before: vec![false, false],
            truncated: false,
        };
        let second = PageText {
            glyphs: vec![glyph("C", 0.0), glyph("D", 10.0)],
            line_of: vec![0, 0],
            space_before: vec![false, false],
            truncated: false,
        };
        let selection = PdfSelection {
            anchor_page: 0,
            anchor: 1,
            focus_page: 1,
            focus: 0,
        };
        assert_eq!(
            selection_text_from(&[&first, &second], selection).as_deref(),
            Some("B\nC")
        );
        assert_eq!(page_selection_range(selection, 0, 2), Some((1, 1)));
        assert_eq!(page_selection_range(selection, 1, 2), Some((0, 0)));
        let whole = PdfSelection {
            anchor_page: 0,
            anchor: 0,
            focus_page: 1,
            focus: 1,
        };
        assert_eq!(
            selection_text_from(&[&first, &second], whole).as_deref(),
            Some("AB\nCD")
        );
    }

    #[test]
    fn search_finds_token() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        view.set_search("DANMO-UI-PDF-SEARCH-TOKEN");
        assert_eq!(view.search_hits(), 1);
        assert_eq!(view.search_hit_pages(), &[0]);
    }

    #[test]
    fn zoom_is_clamped() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        view.set_zoom(10.0);
        assert_eq!(view.zoom(), 3.0);
        view.set_zoom(0.01);
        assert_eq!(view.zoom(), 0.5);
    }
}
