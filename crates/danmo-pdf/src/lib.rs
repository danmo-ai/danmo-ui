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
use danmo_ui_egui::{theme, ControlSize, IconButton, Segmented, TextInput};

mod text;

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
            pages.push(PdfPageInfo {
                width,
                height,
                text,
            });
        }
        Ok(Self {
            pdf,
            pages,
            title: "PDF".to_owned(),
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
    Actual,
}

pub struct PdfView {
    document: PdfDocument,
    meta: DocumentMeta,
    zoom: f32,
    fit: PdfFit,
    current_page: usize,
    textures: HashMap<(usize, u32), TextureHandle>,
    thumbnails: HashMap<usize, TextureHandle>,
    search: String,
    page_hits: Vec<usize>,
    hit_pages: Vec<usize>,
    hit_index: usize,
    show_thumbnails: bool,
    scroll_to_page: Option<usize>,
    selection: Option<PdfSelection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PdfSelection {
    page: usize,
    start: usize,
    end: usize,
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
            current_page: 0,
            textures: HashMap::new(),
            thumbnails: HashMap::new(),
            search: String::new(),
            page_hits: vec![0; page_count],
            hit_pages: Vec::new(),
            hit_index: 0,
            show_thumbnails: true,
            scroll_to_page: None,
            selection: None,
        }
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

    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.page_hits = vec![0; self.page_count()];
        self.hit_pages.clear();
        if !self.search.is_empty() {
            for index in 0..self.page_count() {
                let count = self.document.page_text(index).find(&self.search).len();
                self.page_hits[index] = count;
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

    pub fn show_thumbnails(&self) -> bool {
        self.show_thumbnails
    }

    pub fn set_show_thumbnails(&mut self, show: bool) {
        self.show_thumbnails = show;
    }

    pub fn scroll_to_page(&mut self, page: usize) {
        self.scroll_to_page = Some(page.min(self.page_count().saturating_sub(1)));
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// Select a glyph range on a page (used by selection tests and host integrations).
    pub fn select_range(&mut self, page: usize, start: usize, end: usize) {
        let count = self.document.page_text(page).glyphs.len();
        if count == 0 {
            return;
        }
        self.selection = Some(PdfSelection {
            page: page.min(self.page_count().saturating_sub(1)),
            start: start.min(count - 1),
            end: end.min(count - 1),
        });
        self.current_page = page.min(self.page_count().saturating_sub(1));
    }

    pub fn selection_text(&self) -> Option<String> {
        let selection = self.selection?;
        let text = self.document.page_text(selection.page);
        if selection.start >= text.glyphs.len() || selection.end >= text.glyphs.len() {
            return None;
        }
        Some(text.selection_text(selection.start, selection.end))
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
    ) -> Option<TextureHandle> {
        if target_width < 1.0 {
            return None;
        }
        let bucket = (target_width / 64.0).round().max(1.0) as u32;
        let key = (page, bucket);
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.clone());
        }
        let rendered = self.document.render_page(page, bucket as f32 * 64.0).ok()?;
        let name = format!("danmo-pdf-{page}-{bucket}");
        let texture = ctx.load_texture(name, rendered.color_image(), TextureOptions::LINEAR);
        if self.textures.len() > 24 {
            self.textures.clear();
        }
        self.textures.insert(key, texture.clone());
        Some(texture)
    }

    fn thumbnail_for(&mut self, ctx: &egui::Context, page: usize) -> Option<TextureHandle> {
        if let Some(texture) = self.thumbnails.get(&page) {
            return Some(texture.clone());
        }
        let rendered = self.document.render_page(page, 108.0).ok()?;
        let texture = ctx.load_texture(
            format!("danmo-pdf-thumb-{page}"),
            rendered.color_image(),
            TextureOptions::LINEAR,
        );
        self.thumbnails.insert(page, texture.clone());
        Some(texture)
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let total = self.page_count().max(1);
        ui.horizontal_wrapped(|ui| {
            if IconButton::new(Icon::ChevronLeft, "上一页")
                .enabled(self.current_page > 0)
                .show(ui)
                .clicked()
            {
                self.scroll_to_page(self.current_page.saturating_sub(1));
            }
            ui.label(
                egui::RichText::new(format!("{} / {total}", self.current_page + 1))
                    .size(12.0)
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
                .selected(self.show_thumbnails)
                .show(ui)
                .clicked()
            {
                self.show_thumbnails = !self.show_thumbnails;
            }
            if IconButton::new(Icon::Copy, "复制本页文本")
                .size(ControlSize::Small)
                .show(ui)
                .clicked()
            {
                self.copy_text(ui.ctx());
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                self.zoom = (self.zoom - 0.1).max(0.5);
            }
            ui.label(
                egui::RichText::new(format!("{:.0}%", self.zoom * 100.0))
                    .size(12.0)
                    .monospace()
                    .color(theme.palette.label_secondary),
            );
            if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                self.zoom = (self.zoom + 0.1).min(3.0);
            }
            let fits = [(PdfFit::Width, "宽度"), (PdfFit::Actual, "原始")];
            let mut fit = self.fit;
            if Segmented::new("pdf-fit", &mut fit, &fits)
                .show(ui)
                .changed()
            {
                self.fit = fit;
                self.zoom = 1.0;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.search_hits() > 0 {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} 处 · {} 页",
                            self.search_hits(),
                            self.hit_pages.len()
                        ))
                        .size(11.0)
                        .color(theme.palette.label_tertiary),
                    );
                    if IconButton::new(Icon::ChevronRight, "下一个命中")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                        && !self.hit_pages.is_empty()
                    {
                        self.hit_index = (self.hit_index + 1) % self.hit_pages.len();
                        self.scroll_to_page(self.hit_pages[self.hit_index]);
                    }
                    if IconButton::new(Icon::ChevronLeft, "上一个命中")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                        && !self.hit_pages.is_empty()
                    {
                        self.hit_index =
                            (self.hit_index + self.hit_pages.len() - 1) % self.hit_pages.len();
                        self.scroll_to_page(self.hit_pages[self.hit_index]);
                    }
                }
                let mut query = self.search.clone();
                let response = TextInput::new(&mut query)
                    .placeholder("搜索 PDF 文本…")
                    .icon(Icon::Search)
                    .width(150.0)
                    .show(ui);
                if response.changed() {
                    self.set_search(query);
                }
            });
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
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
        ui.horizontal_top(|ui| {
            if self.show_thumbnails {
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
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(6, 6))
            .show(ui, |ui| {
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
                            if let Some(texture) = self.thumbnail_for(ui.ctx(), page) {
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
        let pane_width = ui.available_width().max(240.0);
        let base_width = match self.fit {
            PdfFit::Width => (pane_width - 44.0).max(200.0),
            PdfFit::Actual => 595.0,
        } * self.zoom;
        let page_width = base_width.min(pane_width - 12.0);

        let sizes: Vec<(f32, f32)> = self
            .document
            .pages()
            .iter()
            .map(|page| {
                let height = if page.width > 0.0 {
                    page_width * page.height / page.width
                } else {
                    page_width
                };
                (page_width, height)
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
            .show_viewport(ui, |ui, viewport| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::new(ui.available_width(), total_height),
                    egui::Sense::hover(),
                );
                let mut visible_page = None;
                for (index, (width, height)) in sizes.iter().enumerate() {
                    let top = rect.top() + offsets.get(index).copied().unwrap_or(0.0);
                    let page_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.center().x - width / 2.0, top),
                        egui::Vec2::new(*width, *height),
                    );
                    let visible = page_rect.bottom() > rect.top() + viewport.min.y
                        && page_rect.top() < rect.top() + viewport.max.y;
                    if visible && visible_page.is_none() {
                        visible_page = Some(index);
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
                    if let Some(texture) = self.texture_for(ui.ctx(), index, width * ppp) {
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
                        (
                            (pos.x - page_rect.left()) / page_rect.width() * page_info.width,
                            (pos.y - page_rect.top()) / page_rect.height() * page_info.height,
                        )
                    };
                    if response.clicked() {
                        self.selection = None;
                        self.current_page = index;
                    }
                    if response.drag_started() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let (x, y) = point_to_view(pos);
                            if let Some(glyph) = page_text.nearest(x, y) {
                                self.selection = Some(PdfSelection {
                                    page: index,
                                    start: glyph,
                                    end: glyph,
                                });
                                self.current_page = index;
                            }
                        }
                    }
                    if response.dragged() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let (x, y) = point_to_view(pos);
                            if let Some(glyph) = page_text.nearest(x, y) {
                                if let Some(selection) = &mut self.selection {
                                    if selection.page == index {
                                        selection.end = glyph;
                                    }
                                } else {
                                    self.selection = Some(PdfSelection {
                                        page: index,
                                        start: glyph,
                                        end: glyph,
                                    });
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
                        for range in page_text.find(&self.search) {
                            paint_glyph_range(
                                ui,
                                page_rect,
                                page_info,
                                page_text,
                                range,
                                theme.palette.warning_surface,
                            );
                        }
                    }
                    if let Some(selection) = self.selection {
                        if selection.page == index {
                            let range = if selection.start <= selection.end {
                                selection.start..selection.end + 1
                            } else {
                                selection.end..selection.start + 1
                            };
                            paint_glyph_range(
                                ui,
                                page_rect,
                                page_info,
                                page_text,
                                range,
                                theme.palette.accent_tint_strong,
                            );
                        }
                    }

                    let label = ui.painter().layout_no_wrap(
                        format!("{}", index + 1),
                        theme.font_id(TextRole::Caption),
                        theme.palette.label_quaternary,
                    );
                    ui.painter().galley(
                        egui::Pos2::new(
                            page_rect.right() + 6.0,
                            page_rect.bottom() - label.size().y,
                        ),
                        label,
                        theme.palette.label_quaternary,
                    );
                }
                if let Some(page) = self.scroll_to_page.take() {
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
                if let Some(page) = visible_page {
                    self.current_page = page;
                }
            });
    }
}

fn paint_glyph_range(
    ui: &egui::Ui,
    page_rect: egui::Rect,
    page_info: &PdfPageInfo,
    page_text: &PageText,
    range: std::ops::Range<usize>,
    fill: Color32,
) {
    if page_info.width <= 0.0 || page_info.height <= 0.0 {
        return;
    }
    let scale_x = page_rect.width() / page_info.width;
    let scale_y = page_rect.height() / page_info.height;
    let painter = ui.painter();
    for glyph in page_text.glyphs.iter().take(range.end).skip(range.start) {
        let points: Vec<egui::Pos2> = glyph
            .quad
            .iter()
            .map(|point| {
                egui::pos2(
                    page_rect.left() + point[0] * scale_x,
                    page_rect.top() + point[1] * scale_y,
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
    fn selection_uses_glyph_range() {
        let mut view = PdfView::from_bytes(SAMPLE.to_vec()).expect("load pdf");
        view.select_range(0, 0, 7);
        let selected = view.selection_text().expect("selection");
        assert!(selected.contains("Danmo"), "selected: {selected:?}");
        view.clear_selection();
        assert!(view.selection_text().is_none());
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
