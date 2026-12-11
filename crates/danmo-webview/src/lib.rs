//! An embedded platform web view for Danmo desktop surfaces.
//!
//! egui cannot paint a web page, so the panel reserves a rect with
//! [`egui::EmbeddedView`] and the host moves a [wry] child web view there every
//! pass. The host creates the view once from its window handle and calls
//! [`WebViewPanel::sync`] from `eframe::App::output_hook`.
//!
//! Native only: the crate compiles for desktop targets, not wasm.

use std::sync::{Arc, Mutex};

use egui::{CornerRadius, RichText, Ui};

/// The page the platform view last reported as loaded.
type LoadedUrl = Arc<Mutex<Option<String>>>;

use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{theme, IconButton};

/// A web view with an address bar, shown in the rect the panel reserves.
pub struct WebViewPanel {
    /// Identifies the view in `PlatformOutput::embedded_views`.
    id: egui::Id,
    /// What the address bar shows; edited by the user.
    address: String,
    /// The page the view was created with.
    page: Page,
    history: Vec<String>,
    forward: Vec<String>,
    view: Option<wry::WebView>,
    /// Written by the platform view's page-load handler, drained by the panel.
    loaded: LoadedUrl,
    error: Option<String>,
    placeholder: Option<egui::Rect>,
}

enum Page {
    Url(String),
    Html(String),
}

impl WebViewPanel {
    /// A panel that opens `url` when the host attaches it.
    pub fn new(url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            id: egui::Id::unique(("danmo-webview", url.clone())),
            address: url.clone(),
            page: Page::Url(url.clone()),
            history: vec![url],
            forward: Vec::new(),
            view: None,
            loaded: LoadedUrl::default(),
            error: None,
            placeholder: None,
        }
    }

    /// A panel that opens inline `html`, with no address to fetch.
    pub fn with_html(html: impl Into<String>) -> Self {
        let mut panel = Self::new("about:blank");
        panel.address.clear();
        panel.page = Page::Html(html.into());
        panel.history.clear();
        panel
    }

    /// The egui id this panel reserves in the platform output.
    pub fn id(&self) -> egui::Id {
        self.id
    }

    /// The address the bar shows.
    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn is_attached(&self) -> bool {
        self.view.is_some()
    }

    /// Why the platform view could not be created, if it failed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Show the address bar and reserve the rest of `ui` for the web view.
    pub fn show(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let mut go = false;

        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let has_view = self.view.is_some();
                    if IconButton::new(Icon::ChevronLeft, "后退")
                        .enabled(has_view && self.history.len() > 1)
                        .show(ui)
                        .clicked()
                    {
                        self.back();
                    }
                    if IconButton::new(Icon::ChevronRight, "前进")
                        .enabled(has_view && !self.forward.is_empty())
                        .show(ui)
                        .clicked()
                    {
                        self.forward();
                    }
                    if IconButton::new(Icon::Refresh, "刷新")
                        .enabled(has_view)
                        .show(ui)
                        .clicked()
                    {
                        if let Some(view) = &self.view {
                            let _ = view.evaluate_script("location.reload()");
                        }
                    }
                    ui.add_space(4.0);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.address)
                            .hint_text("输入网址")
                            .font(theme.font_id(TextRole::Body))
                            // Leave room for the trailing "打开" icon button; a
                            // full-width field pushed it past the frame and made
                            // resizable side panels grow every frame.
                            .desired_width((ui.available_width() - 36.0).max(80.0))
                            .margin(egui::Margin::symmetric(8, 4)),
                    );
                    if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    if IconButton::new(Icon::ArrowRight, "打开").show(ui).clicked() {
                        go = true;
                    }
                });
            });

        if go {
            let address = normalize_address(&self.address);
            self.address = address.clone();
            self.navigate(address);
        }

        if let Some(error) = &self.error {
            egui::Frame::new()
                .fill(theme.palette.danger_surface)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(RichText::new(error).size(11.5).color(theme.palette.danger));
                });
        }

        let response = ui.add(egui::EmbeddedView::new(self.id));
        self.placeholder = Some(response.rect);
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::ZERO,
            egui::Stroke::new(1.0, theme.palette.border_hairline),
            egui::StrokeKind::Inside,
        );
    }

    /// Create the platform view once, then follow the rect egui reported.
    pub fn sync(
        &mut self,
        window: &impl wry::raw_window_handle::HasWindowHandle,
        ctx: &egui::Context,
        output: &egui::PlatformOutput,
    ) {
        let Some(shown) = output
            .embedded_views
            .iter()
            .find(|view| view.id == self.id)
            .map(|view| view.visible)
        else {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        };
        if shown.width() <= 0.0 || shown.height() <= 0.0 {
            return;
        }
        if let Some(url) = self.loaded.lock().ok().and_then(|mut url| url.take()) {
            self.record_navigation(url);
            ctx.request_repaint();
        }
        if egui::Popup::is_any_open(ctx) {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if self.view.is_none() {
            let loaded = Arc::clone(&self.loaded);
            let builder =
                wry::WebViewBuilder::new().with_on_page_load_handler(move |event, url| {
                    if matches!(event, wry::PageLoadEvent::Finished) {
                        if let Ok(mut slot) = loaded.lock() {
                            *slot = Some(url);
                        }
                    }
                });
            let builder = match &self.page {
                Page::Url(url) => builder.with_url(url.clone()),
                Page::Html(html) => builder.with_html(html.clone()),
            };
            match builder.build_as_child(window) {
                Ok(view) => {
                    self.view = Some(view);
                    self.error = None;
                }
                Err(error) => {
                    self.error = Some(format!("无法创建 WebView：{error}"));
                    return;
                }
            }
        }
        let Some(view) = &self.view else {
            return;
        };
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(shown.left() as f64, shown.top() as f64)
                .into(),
            size: wry::dpi::LogicalSize::new(shown.width() as f64, shown.height() as f64).into(),
        };
        let _ = view.set_bounds(bounds);
        let _ = view.set_visible(true);
    }

    /// Keep the address bar and history in step with a page the view loaded.
    fn record_navigation(&mut self, url: String) {
        self.address = url.clone();
        if self.history.last() != Some(&url) {
            self.history.push(url);
            self.forward.clear();
        }
    }

    /// Load a URL in the view, replacing its current page.
    pub fn navigate(&mut self, url: impl Into<String>) {
        let url = url.into();
        self.address = url.clone();
        self.page = Page::Url(url.clone());
        if self.history.last() != Some(&url) {
            self.history.push(url.clone());
            self.forward.clear();
        }
        if let Some(view) = &self.view {
            if let Err(error) = view.load_url(&url) {
                self.error = Some(format!("无法加载 {url}：{error}"));
            }
        }
    }

    fn back(&mut self) {
        if self.history.len() < 2 {
            return;
        }
        let current = self.history.pop().unwrap_or_default();
        self.forward.push(current);
        if let Some(url) = self.history.last().cloned() {
            self.address = url.clone();
            if let Some(view) = &self.view {
                let _ = view.evaluate_script("history.back()");
            }
        }
    }

    fn forward(&mut self) {
        let Some(url) = self.forward.pop() else {
            return;
        };
        self.history.push(url.clone());
        self.address = url;
        if let Some(view) = &self.view {
            let _ = view.evaluate_script("history.forward()");
        }
    }

    /// The rect the panel reserved on the last pass, for hosts that clip overlays.
    pub fn placeholder_rect(&self) -> Option<egui::Rect> {
        self.placeholder
    }
}

/// An address as the web view takes it: a bare host gets `https://`, a file path
/// becomes a `file://` URL, and blanks stay blank.
pub fn normalize_address(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains("://") || trimmed.starts_with("about:") || trimmed.starts_with("data:") {
        return trimmed.to_owned();
    }
    if trimmed.starts_with('/') || trimmed.starts_with("./") || trimmed.starts_with("../") {
        return format!("file://{trimmed}");
    }
    format!("https://{trimmed}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_get_a_scheme() {
        assert_eq!(
            normalize_address("betteroffice.dev"),
            "https://betteroffice.dev"
        );
        assert_eq!(normalize_address("  https://a.dev "), "https://a.dev");
        assert_eq!(normalize_address("about:blank"), "about:blank");
        assert_eq!(
            normalize_address("./docs/index.html"),
            "file://./docs/index.html"
        );
        assert_eq!(normalize_address(""), "");
    }

    #[test]
    fn page_loads_update_the_address_and_history() {
        let mut panel = WebViewPanel::new("https://a.dev");
        panel.record_navigation("https://a.dev/page".to_owned());
        assert_eq!(panel.address(), "https://a.dev/page");
        assert_eq!(panel.history.len(), 2);
    }

    #[test]
    fn panels_track_their_address() {
        let panel = WebViewPanel::new("https://a.dev");
        assert_eq!(panel.address(), "https://a.dev");
        assert_eq!(
            panel.id(),
            egui::Id::unique(("danmo-webview", "https://a.dev"))
        );
    }
}
