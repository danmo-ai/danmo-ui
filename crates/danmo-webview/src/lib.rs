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

use danmo_ui_core::Icon;
use danmo_ui_egui::{
    menu_item, theme, Badge, Button, ControlSize, EmptyState, IconButton, MenuButton, Notice,
    TextInput, Tone,
};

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
    loading: bool,
    placeholder: Option<egui::Rect>,
    ipc: Arc<Mutex<Vec<String>>>,
    picking: bool,
    picked: Option<ElementPick>,
    annotations: Vec<Annotation>,
    annotation_draft: String,
    next_annotation_id: usize,
}

enum Page {
    Url(String),
    Html(String),
}

/// An element picked inside the page for an in-place annotation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementPick {
    pub selector: String,
    pub label: String,
    pub text: String,
    /// Page-space x, y, width, height.
    pub rect: [f32; 4],
}

/// A saved element annotation.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub id: usize,
    pub url: String,
    pub pick: ElementPick,
    pub note: String,
}

const ANNOTATE_JS: &str = include_str!("annotate.js");

fn parse_pick_message(message: &str) -> Option<ElementPick> {
    let value: serde_json::Value = serde_json::from_str(message).ok()?;
    if value.get("type")?.as_str()? != "pick" {
        return None;
    }
    let rect = value.get("rect")?.as_array()?;
    let number = |index: usize| rect.get(index)?.as_f64().map(|value| value as f32);
    Some(ElementPick {
        selector: value.get("selector")?.as_str()?.to_owned(),
        label: value.get("label")?.as_str()?.to_owned(),
        text: value.get("text")?.as_str()?.to_owned(),
        rect: [number(0)?, number(1)?, number(2)?, number(3)?],
    })
}

impl WebViewPanel {
    /// A panel that opens `url` when the host attaches it.
    pub fn new(url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            id: egui::Id::unique(("danmo-webview", url.clone())),
            address: url.clone(),
            page: Page::Url(url.clone()),
            history: vec![url.clone()],
            forward: Vec::new(),
            view: None,
            loaded: LoadedUrl::default(),
            error: None,
            loading: !url.is_empty() && url != "about:blank",
            placeholder: None,
            ipc: Arc::new(Mutex::new(Vec::new())),
            picking: false,
            picked: None,
            annotations: Vec::new(),
            annotation_draft: String::new(),
            next_annotation_id: 1,
        }
    }

    /// A panel that opens inline `html`, with no address to fetch.
    pub fn with_html(html: impl Into<String>) -> Self {
        let mut panel = Self::new("about:blank");
        panel.address.clear();
        panel.page = Page::Html(html.into());
        panel.history.clear();
        panel.loading = false;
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

    pub fn annotations(&self) -> &[Annotation] {
        &self.annotations
    }

    pub fn remove_annotation(&mut self, id: usize) {
        self.annotations.retain(|annotation| annotation.id != id);
    }

    pub fn is_picking(&self) -> bool {
        self.picking
    }

    pub fn set_picking(&mut self, picking: bool) {
        self.picking = picking;
        if !picking {
            self.picked = None;
        }
        if let Some(view) = &self.view {
            let _ = view.evaluate_script(&format!(
                "{ANNOTATE_JS};window.__danmoAnnotate({});",
                if picking { "true" } else { "false" }
            ));
        }
    }

    fn drain_ipc(&mut self, ctx: &egui::Context) {
        let messages = self
            .ipc
            .lock()
            .map(|mut queue| std::mem::take(&mut *queue))
            .unwrap_or_default();
        for message in messages {
            if let Some(pick) = parse_pick_message(&message) {
                self.picked = Some(pick);
                self.picking = false;
                self.annotation_draft.clear();
                ctx.request_repaint();
            } else if message.contains("\"cancel\"") {
                self.set_picking(false);
                ctx.request_repaint();
            }
        }
    }

    fn annotation_editor(&mut self, ui: &mut Ui) {
        let Some(pick) = self.picked.clone() else {
            return;
        };
        let theme = theme(ui.ctx());
        let mut save = false;
        let mut cancel = false;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.accent_tint_strong))
            .corner_radius(egui::CornerRadius::same(theme.radius.card))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    Badge::new("元素批注")
                        .tone(Tone::Accent)
                        .bordered(false)
                        .show(ui);
                    ui.label(
                        RichText::new(pick.label.as_str())
                            .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                            .color(theme.palette.label_secondary),
                    );
                });
                ui.label(
                    RichText::new(pick.selector.as_str())
                        .font(theme.font_id(danmo_ui_core::TextRole::MonoSmall))
                        .color(theme.palette.label_tertiary),
                );
                if !pick.text.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(pick.text.as_str())
                                .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                .color(theme.palette.label_secondary),
                        )
                        .truncate(),
                    );
                }
                ui.add_space(6.0);
                TextInput::new(&mut self.annotation_draft)
                    .multiline(3)
                    .placeholder("写下批注…")
                    .accessible_name("批注内容")
                    .show(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::primary("保存批注")
                            .enabled(!self.annotation_draft.trim().is_empty())
                            .show(ui)
                            .clicked()
                        {
                            save = true;
                        }
                        if Button::new("取消").show(ui).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if save {
            self.annotations.push(Annotation {
                id: self.next_annotation_id,
                url: self.address.clone(),
                pick,
                note: self.annotation_draft.trim().to_owned(),
            });
            self.next_annotation_id += 1;
            self.annotation_draft.clear();
            self.set_picking(false);
        } else if cancel {
            self.annotation_draft.clear();
            self.set_picking(false);
        }
        ui.add_space(6.0);
    }

    fn annotation_list(&mut self, ui: &mut Ui) {
        if self.annotations.is_empty() || self.picked.is_some() {
            return;
        }
        let theme = theme(ui.ctx());
        let mut remove = None;
        ui.horizontal(|ui| {
            Badge::new(format!("{} 条批注", self.annotations.len()))
                .tone(Tone::Accent)
                .bordered(false)
                .show(ui);
        });
        egui::ScrollArea::vertical()
            .id_salt("danmo-webview-annotations")
            .max_height(132.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for annotation in &self.annotations {
                    egui::Frame::new()
                        .fill(theme.palette.surface_inset)
                        .corner_radius(egui::CornerRadius::same(theme.radius.button))
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(annotation.pick.label.as_str())
                                        .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                        .color(theme.palette.label_secondary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if IconButton::new(Icon::Trash, "删除批注")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            remove = Some(annotation.id);
                                        }
                                    },
                                );
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(annotation.note.as_str())
                                        .font(theme.font_id(danmo_ui_core::TextRole::Body))
                                        .color(theme.palette.label_primary),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(4.0);
                }
            });
        if let Some(id) = remove {
            self.remove_annotation(id);
        }
        ui.add_space(6.0);
    }

    /// Why the platform view could not be created, if it failed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Show the address bar and reserve the rest of `ui` for the web view.
    pub fn show(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let mut go = false;
        let mut stop = false;
        let mut copy = false;
        let mut external = false;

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
                    if self.loading {
                        if IconButton::new(Icon::Stop, "停止加载").show(ui).clicked() {
                            stop = true;
                        }
                    } else if IconButton::new(Icon::Refresh, "刷新")
                        .enabled(has_view)
                        .show(ui)
                        .clicked()
                    {
                        self.loading = true;
                        if let Some(view) = &self.view {
                            let _ = view.evaluate_script("location.reload()");
                        }
                    }
                    if IconButton::new(Icon::Pointer, "批注元素")
                        .selected(self.picking)
                        .enabled(
                            has_view && !self.address.is_empty() && self.address != "about:blank",
                        )
                        .show(ui)
                        .clicked()
                    {
                        self.set_picking(!self.picking);
                    }
                    ui.add_space(4.0);
                    let (icon, tip, color) = if self.address.starts_with("https://") {
                        (Icon::Lock, "安全连接 · HTTPS", theme.palette.success)
                    } else if self.address.starts_with("http://") {
                        (Icon::Alert, "未加密连接 · HTTP", theme.palette.warning)
                    } else {
                        (Icon::File, "本地或内嵌页面", theme.palette.label_tertiary)
                    };
                    let (slot, security) =
                        ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
                    icon.paint(
                        ui.painter(),
                        egui::Rect::from_center_size(slot.center(), egui::Vec2::splat(14.0)),
                        color,
                    );
                    security.on_hover_text(tip);
                    let field_width = (ui.available_width() - 76.0).max(80.0);
                    let field = TextInput::new(&mut self.address)
                        .placeholder("输入网址")
                        .accessible_name("浏览器地址")
                        .clearable(false)
                        .width(field_width)
                        .show(ui);
                    if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    if IconButton::new(Icon::ArrowRight, "打开")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        go = true;
                    }
                    MenuButton::new("浏览器操作")
                        .icon_only(true)
                        .show(ui, |ui| {
                            if menu_item(ui, "复制网址", Some(Icon::Copy), None, true).clicked()
                            {
                                copy = true;
                            }
                            if menu_item(
                                ui,
                                "在系统浏览器中打开",
                                Some(Icon::ExternalLink),
                                None,
                                true,
                            )
                            .clicked()
                            {
                                external = true;
                            }
                        });
                });
            });

        if stop {
            if let Some(view) = &self.view {
                let _ = view.evaluate_script("window.stop()");
            }
            self.loading = false;
        }
        if go {
            let address = normalize_address(&self.address);
            if address_allowed(&address) {
                self.address = address.clone();
                self.navigate(address);
            } else {
                self.error = Some("不支持该地址协议".to_owned());
            }
        }
        if copy {
            ui.ctx().copy_text(self.address.clone());
        }
        if external && address_allowed(&self.address) {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(self.address.clone()));
        }

        if let Some(error) = &self.error {
            Notice::danger("无法打开页面").body(error.as_str()).show(ui);
        }

        self.drain_ipc(ui.ctx());
        self.annotation_editor(ui);
        self.annotation_list(ui);

        if self.address.is_empty() || self.address == "about:blank" {
            let rect = ui.available_rect_before_wrap();
            ui.allocate_exact_size(rect.size(), egui::Sense::hover());
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::centered_and_justified(
                        egui::Direction::TopDown,
                    )),
                |ui| {
                    EmptyState::new(Icon::ExternalLink, "输入网址开始浏览")
                        .description("支持 HTTPS、本地文件和内嵌 HTML。")
                        .show(ui);
                },
            );
            self.placeholder = None;
            return;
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
            self.loading = false;
            self.record_navigation(url);
            if self.picking {
                if let Some(view) = &self.view {
                    let _ = view
                        .evaluate_script(&format!("{ANNOTATE_JS};window.__danmoAnnotate(true);"));
                }
            }
            ctx.request_repaint();
        }
        self.drain_ipc(ctx);
        if egui::Popup::is_any_open(ctx) {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if self.view.is_none() {
            let loaded = Arc::clone(&self.loaded);
            let ipc = Arc::clone(&self.ipc);
            let builder = wry::WebViewBuilder::new()
                .with_ipc_handler(move |request| {
                    if let Ok(mut queue) = ipc.lock() {
                        queue.push(request.body().clone());
                    }
                })
                .with_on_page_load_handler(move |event, url| {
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
        self.loading = true;
        self.error = None;
        self.picking = false;
        self.picked = None;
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
            self.loading = true;
            if let Some(view) = &self.view {
                let _ = view.load_url(&url);
            }
        }
    }

    fn forward(&mut self) {
        let Some(url) = self.forward.pop() else {
            return;
        };
        self.history.push(url.clone());
        self.address = url.clone();
        self.loading = true;
        if let Some(view) = &self.view {
            let _ = view.load_url(&url);
        }
    }

    /// The rect the panel reserved on the last pass, for hosts that clip overlays.
    pub fn placeholder_rect(&self) -> Option<egui::Rect> {
        self.placeholder
    }
}

/// An address as the web view takes it: a bare host gets `https://`, a file path
/// becomes a `file://` URL, and blanks stay blank.
pub fn address_allowed(address: &str) -> bool {
    let lower = address.trim().to_ascii_lowercase();
    !(lower.starts_with("javascript:") || lower.starts_with("vbscript:"))
}

pub fn normalize_address(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("vbscript:") {
        return trimmed.to_owned();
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
        assert_eq!(
            normalize_address("javascript:alert(1)"),
            "javascript:alert(1)"
        );
        assert!(!address_allowed(&normalize_address("javascript:alert(1)")));
    }

    #[test]
    fn page_loads_update_the_address_and_history() {
        let mut panel = WebViewPanel::new("https://a.dev");
        panel.record_navigation("https://a.dev/page".to_owned());
        assert_eq!(panel.address(), "https://a.dev/page");
        assert_eq!(panel.history.len(), 2);
    }

    #[test]
    fn parses_element_pick_messages() {
        let pick = parse_pick_message(
            r##"{"type":"pick","selector":"#main","label":"div#main","text":"hello","rect":[1,2,3,4]}"##,
        )
        .expect("pick");
        assert_eq!(pick.selector, "#main");
        assert_eq!(pick.rect, [1.0, 2.0, 3.0, 4.0]);
        assert!(parse_pick_message(r##"{"type":"cancel"}"##).is_none());
    }

    #[test]
    fn dangerous_schemes_are_blocked() {
        assert!(!address_allowed("javascript:alert(1)"));
        assert!(!address_allowed("VBScript:msgbox(1)"));
        assert!(address_allowed("https://example.com"));
        assert!(address_allowed("file:///tmp/a.html"));
    }

    #[test]
    fn navigation_tracks_loading_until_page_finishes() {
        let mut panel = WebViewPanel::new("about:blank");
        assert!(!panel.loading);
        panel.navigate("https://example.com");
        assert!(panel.loading);
        *panel.loaded.lock().unwrap() = Some("https://example.com/".to_owned());
        if let Some(url) = panel.loaded.lock().ok().and_then(|mut url| url.take()) {
            panel.loading = false;
            panel.record_navigation(url);
        }
        assert!(!panel.loading);
        assert_eq!(panel.address(), "https://example.com/");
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
