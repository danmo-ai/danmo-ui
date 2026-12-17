//! Image document surface.
//!
//! Decoding happens once on open. The view owns a texture and provides a
//! fitted stage, explicit zoom, pointer-wheel zoom and drag panning; product
//! file APIs, paths and persistence deliberately stay with the host.

use egui::{
    Color32, Context, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Ui, Vec2, WidgetInfo,
};

use danmo_document_core::{DocumentKind, DocumentMeta, DocumentView};
use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{theme, IconButton};

#[derive(Debug)]
pub struct ImageError(pub String);

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImageError {}

pub struct ImageView {
    texture: TextureHandle,
    natural: Vec2,
    bytes: usize,
    meta: DocumentMeta,
    fit_window: bool,
    zoom: f32,
    pan: Vec2,
}

impl ImageView {
    pub fn from_bytes(ctx: &Context, bytes: Vec<u8>) -> Result<Self, ImageError> {
        let byte_len = bytes.len();
        let decoded = image::load_from_memory(&bytes)
            .map_err(|error| ImageError(format!("无法解码图像：{error}")))?;
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        if width == 0 || height == 0 {
            return Err(ImageError("图像尺寸无效".to_owned()));
        }
        let natural = Vec2::new(width as f32, height as f32);
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            rgba.as_raw(),
        );
        let texture = ctx.load_texture("danmo-image-document", image, Default::default());
        let meta = DocumentMeta::new(
            "image",
            "Image",
            DocumentKind::Image {
                mime: "image/*".to_owned(),
            },
        );
        Ok(Self {
            texture,
            natural,
            bytes: byte_len,
            meta,
            fit_window: true,
            zoom: 1.0,
            pan: Vec2::ZERO,
        })
    }

    pub fn natural_size(&self) -> Vec2 {
        self.natural
    }

    pub fn byte_len(&self) -> usize {
        self.bytes
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.1, 8.0);
        if !self.fit_window {
            self.clamp_pan_to_natural();
        }
    }

    pub fn fit_window(&self) -> bool {
        self.fit_window
    }

    pub fn fit_to_window(&mut self) {
        self.fit_window = true;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub fn actual_size(&mut self) {
        self.fit_window = false;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    fn scale(&self, stage: Rect) -> f32 {
        let fit = (stage.width() / self.natural.x)
            .min(stage.height() / self.natural.y)
            .max(0.001);
        if self.fit_window {
            fit * self.zoom
        } else {
            self.zoom
        }
    }

    fn clamp_pan_to_natural(&mut self) {
        let max = self.natural * 4.0;
        self.pan = self.pan.clamp(-max, max);
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        ui.horizontal(|ui| {
            if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                self.set_zoom(self.zoom / 1.2);
            }
            ui.label(
                RichText::new(format!("{:.0}%", self.zoom * 100.0))
                    .font(theme.font_id(TextRole::MonoSmall))
                    .color(theme.palette.label_secondary),
            );
            if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                self.set_zoom(self.zoom * 1.2);
            }
            let (toggle_icon, toggle_label) = if self.fit_window {
                (Icon::ActualSize, "原始大小")
            } else {
                (Icon::FitWindow, "适应窗口")
            };
            if IconButton::new(toggle_icon, toggle_label)
                .show(ui)
                .clicked()
            {
                if self.fit_window {
                    self.actual_size();
                } else {
                    self.fit_to_window();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} × {} · {}",
                        self.natural.x.round(),
                        self.natural.y.round(),
                        human_bytes(self.bytes)
                    ))
                    .font(theme.font_id(TextRole::Caption))
                    .color(theme.palette.label_tertiary),
                );
            });
        });
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        self.toolbar(ui);
        ui.add_space(6.0);
        let available = ui.available_size().max(Vec2::new(120.0, 120.0));
        let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(theme.radius.control),
            theme.palette.surface_inset,
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(theme.radius.control),
            Stroke::new(1.0, theme.palette.border_hairline),
            egui::StrokeKind::Inside,
        );

        if response.hovered() {
            let delta = ui.input(|input| input.smooth_scroll_delta().y);
            if delta != 0.0 {
                self.set_zoom(self.zoom * (delta * 0.002).exp());
            }
        }
        if response.double_clicked() {
            if self.fit_window {
                self.actual_size();
            } else {
                self.fit_to_window();
            }
        }
        if response.clicked() {
            response.request_focus();
        }
        if response.has_focus() {
            let pan_step = 48.0;
            let keys = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals),
                    input.key_pressed(egui::Key::Minus),
                    input.key_pressed(egui::Key::Num0),
                    input.key_pressed(egui::Key::F),
                    input.key_pressed(egui::Key::ArrowLeft),
                    input.key_pressed(egui::Key::ArrowRight),
                    input.key_pressed(egui::Key::ArrowUp),
                    input.key_pressed(egui::Key::ArrowDown),
                )
            });
            if keys.0 {
                self.set_zoom(self.zoom * 1.2);
            }
            if keys.1 {
                self.set_zoom(self.zoom / 1.2);
            }
            if keys.2 {
                self.actual_size();
            }
            if keys.3 {
                self.fit_to_window();
            }
            let mut delta = Vec2::ZERO;
            if keys.4 {
                delta.x -= pan_step;
            }
            if keys.5 {
                delta.x += pan_step;
            }
            if keys.6 {
                delta.y -= pan_step;
            }
            if keys.7 {
                delta.y += pan_step;
            }
            if delta != Vec2::ZERO {
                self.pan += delta;
                self.clamp_pan_to_natural();
            }
        }
        if response.dragged() {
            self.pan += response.drag_delta();
            self.clamp_pan_to_natural();
        }

        let scale = self.scale(rect);
        self.clamp_pan(rect);
        let size = self.natural * scale;
        let center = rect.center() + self.pan;
        let image_rect = Rect::from_center_size(center, size);
        painter.image(
            self.texture.id(),
            image_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if size.x > rect.width() || size.y > rect.height() {
            response.clone().on_hover_cursor(egui::CursorIcon::Grab);
        }
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::Image,
                true,
                format!(
                    "图像查看器，{} × {}，滚轮或 +/- 缩放，拖拽或方向键平移，双击或 0/F 在适应与原始间切换",
                    self.natural.x.round(),
                    self.natural.y.round()
                ),
            )
        });
    }

    fn clamp_pan(&mut self, rect: Rect) {
        let size = self.natural * self.scale(rect);
        let overflow = ((size - rect.size()) / 2.0 + Vec2::splat(24.0)).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-overflow, overflow);
    }
}

impl DocumentView for ImageView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn show(&mut self, ui: &mut Ui) {
        ImageView::show(self, ui);
    }
}

fn human_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Live pixel-stream stage (screencast frames): one reused texture, fitted
/// paint. Decoding errors keep the previous frame; the host owns transport,
/// status chrome and session semantics.
pub struct FrameView {
    texture: Option<TextureHandle>,
    natural: Vec2,
    frames: u64,
    errors: u64,
}

impl Default for FrameView {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameView {
    pub fn new() -> Self {
        Self {
            texture: None,
            natural: Vec2::ZERO,
            frames: 0,
            errors: 0,
        }
    }

    pub fn has_frame(&self) -> bool {
        self.texture.is_some()
    }

    pub fn frame_count(&self) -> u64 {
        self.frames
    }

    pub fn error_count(&self) -> u64 {
        self.errors
    }

    /// Decode and upload one frame, reusing the texture when dimensions match.
    pub fn update(&mut self, ctx: &Context, bytes: &[u8]) -> Result<(), ImageError> {
        let decoded = match image::load_from_memory(bytes) {
            Ok(decoded) => decoded,
            Err(error) => {
                self.errors += 1;
                return Err(ImageError(format!("无法解码帧：{error}")));
            }
        };
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        if width == 0 || height == 0 {
            self.errors += 1;
            return Err(ImageError("帧尺寸无效".to_owned()));
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            rgba.as_raw(),
        );
        match &mut self.texture {
            Some(texture) if texture.resolution() == image.resolution() => {
                texture.set(image, Default::default());
            }
            _ => {
                self.texture =
                    Some(ctx.load_texture("danmo-image-frame", image, Default::default()));
            }
        }
        self.natural = Vec2::new(width as f32, height as f32);
        self.frames += 1;
        Ok(())
    }

    /// Fit the current frame into the available rect; returns the painted rect.
    pub fn show(&mut self, ui: &mut Ui) -> Option<Rect> {
        let texture = self.texture.as_ref()?;
        let avail = ui.available_size();
        if self.natural.x <= 0.0 || self.natural.y <= 0.0 || avail.x <= 0.0 || avail.y <= 0.0 {
            return None;
        }
        let scale = (avail.x / self.natural.x).min(avail.y / self.natural.y);
        let size = self.natural * scale;
        let rect = Rect::from_center_size(ui.available_rect_before_wrap().center(), size);
        // Occupy layout so hosts (windows/panels) size to the frame.
        let response = ui.allocate_rect(rect, Sense::hover());
        ui.painter().image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, format!("实时帧 {}", self.frames))
        });
        Some(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        image::ImageEncoder::write_image(
            encoder,
            &[255, 0, 0, 255, 0, 255, 0, 255],
            2,
            1,
            image::ColorType::Rgba8.into(),
        )
        .expect("encode sample");
        bytes
    }

    #[test]
    fn decodes_and_clamps_zoom() {
        let ctx = Context::default();
        let mut view = ImageView::from_bytes(&ctx, sample_png()).expect("decode");
        assert_eq!(view.natural_size(), Vec2::new(2.0, 1.0));
        assert_eq!(view.byte_len(), sample_png().len());
        view.set_zoom(100.0);
        assert_eq!(view.zoom(), 8.0);
        view.set_zoom(0.0);
        assert_eq!(view.zoom(), 0.1);
        view.actual_size();
        assert!(!view.fit_window());
        view.fit_to_window();
        assert!(view.fit_window());
    }

    #[test]
    fn rejects_invalid_bytes() {
        let ctx = Context::default();
        assert!(ImageView::from_bytes(&ctx, b"not an image".to_vec()).is_err());
    }

    #[test]
    fn keyboard_zooms_pans_and_toggles_fit() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        use std::cell::RefCell;
        use std::rc::Rc;

        let mut large = Vec::new();
        image::ImageEncoder::write_image(
            image::codecs::png::PngEncoder::new(&mut large),
            &vec![200u8; 800 * 600 * 4],
            800,
            600,
            image::ColorType::Rgba8.into(),
        )
        .expect("encode large sample");
        let view = Rc::new(RefCell::new(None::<ImageView>));
        let handle = view.clone();
        let mut harness = Harness::builder()
            .with_size([400.0, 300.0])
            .build_ui(move |ui| {
                danmo_ui_egui::install(ui.ctx());
                let mut slot = handle.borrow_mut();
                let view = slot.get_or_insert_with(|| {
                    ImageView::from_bytes(&ui.ctx().clone(), large.clone()).expect("decode")
                });
                view.show(ui);
            });
        harness.run_steps(2);
        harness.get_by_label_contains("图像查看器").click();
        harness.step();
        harness.get_by_label("原始大小").click();
        harness.run_steps(2);
        assert!(
            !view.borrow().as_ref().expect("view").fit_window(),
            "toolbar icon switches to actual size"
        );
        harness.get_by_label("适应窗口").click();
        harness.run_steps(2);
        assert!(
            view.borrow().as_ref().expect("view").fit_window(),
            "toolbar icon fits the image again"
        );
        harness.get_by_label_contains("图像查看器").click();
        harness.step();
        harness.key_press(egui::Key::Plus);
        harness.run_steps(2);
        assert!(
            view.borrow().as_ref().expect("view").zoom() > 1.0,
            "+ zooms in"
        );
        harness.key_press(egui::Key::Num0);
        harness.run_steps(2);
        assert!(
            !view.borrow().as_ref().expect("view").fit_window(),
            "0 switches to actual size"
        );
        harness.key_press(egui::Key::ArrowRight);
        harness.run_steps(2);
        assert!(
            view.borrow().as_ref().expect("view").pan.x > 0.0,
            "arrow keys pan"
        );
        harness.key_press(egui::Key::F);
        harness.run_steps(2);
        assert!(
            view.borrow().as_ref().expect("view").fit_window(),
            "F fits the image again"
        );
    }

    #[test]
    fn pan_stays_bounded() {
        let ctx = Context::default();
        let mut view = ImageView::from_bytes(&ctx, sample_png()).expect("decode");
        view.pan = Vec2::new(100_000.0, -100_000.0);
        view.clamp_pan(Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 100.0)));
        assert!(view.pan.x.abs() < 100_000.0);
        assert!(view.pan.y.abs() < 100_000.0);
    }
}
