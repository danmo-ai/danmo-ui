//! An embedded platform web view for Danmo desktop surfaces.
//!
//! egui cannot paint a web page, so the panel reserves a rect with
//! [`egui::EmbeddedView`] and the host moves a [wry] child web view there every
//! pass. The host creates the view once from its window handle and calls
//! [`WebViewPanel::sync`] from `eframe::App::output_hook`.
//!
//! Native only: the crate compiles for desktop targets, not wasm.

mod annotate;
mod chrome;
mod extension;

pub use extension::ExtensionView;

use std::sync::{Arc, Mutex};

use egui::{CornerRadius, Ui};

/// The page the platform view last reported as loaded.
type LoadedUrl = Arc<Mutex<Option<String>>>;

use danmo_ui_egui::theme;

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
    /// Last failure from injecting script into the page, shown beside the
    /// navigation error until the next successful script run.
    script_error: Option<String>,
    loading: bool,
    placeholder: Option<egui::Rect>,
    ipc: Arc<Mutex<Vec<String>>>,
    picking: bool,
    picked: Option<ElementPick>,
    annotations: Vec<Annotation>,
    annotation_draft: String,
    next_annotation_id: usize,
    /// The draft field asks for keyboard focus on the next pass.
    focus_draft: bool,
    /// The annotation currently ringed in the page, so scripts only run on change.
    shown_annotation: Option<usize>,
    /// Text the person handed to the composer from the annotation list.
    pending_send: Option<String>,
    /// Accent for the in-page picker, refreshed from the theme every pass.
    accent: String,
    dark: bool,
    zoom: f64,
    find_open: bool,
    find_query: String,
    find_focus: bool,
    find_case_sensitive: bool,
    find_current: usize,
    find_total: usize,
    find_result: Arc<Mutex<Option<FindResult>>>,
    browser: Arc<Mutex<BrowserEvents>>,
    notice: Option<String>,
    /// The address field asks for keyboard focus on the next pass.
    focus_address: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FindResult {
    current: usize,
    total: usize,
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
const FIND_JS: &str = include_str!("find.js");

#[derive(Default)]
struct BrowserEvents {
    external: Vec<String>,
    notice: Option<String>,
}

/// A theme colour as `#rrggbb`, for scripts injected into the page.
fn hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn parse_find_result(raw: &str) -> Option<FindResult> {
    let mut value: serde_json::Value = serde_json::from_str(raw).ok()?;
    if let serde_json::Value::String(inner) = &value {
        value = serde_json::from_str(inner).ok()?;
    }
    let total = value.get("total")?.as_u64()? as usize;
    let index = value.get("index")?.as_i64()?;
    Some(FindResult {
        current: if index < 0 { 0 } else { index as usize },
        total,
    })
}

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
            script_error: None,
            loading: !url.is_empty() && url != "about:blank",
            placeholder: None,
            ipc: Arc::new(Mutex::new(Vec::new())),
            picking: false,
            picked: None,
            annotations: Vec::new(),
            annotation_draft: String::new(),
            next_annotation_id: 1,
            focus_draft: false,
            shown_annotation: None,
            pending_send: None,
            accent: String::new(),
            dark: true,
            zoom: 1.0,
            find_open: false,
            find_query: String::new(),
            find_focus: false,
            find_case_sensitive: false,
            find_current: 0,
            find_total: 0,
            find_result: Arc::new(Mutex::new(None)),
            browser: Arc::new(Mutex::new(BrowserEvents::default())),
            notice: None,
            focus_address: false,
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

    /// Current page zoom factor (`1.0` is 100%).
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// Set the page zoom factor, clamped to 50%–300%.
    pub fn set_zoom(&mut self, zoom: f64) {
        let zoom = zoom.clamp(0.5, 3.0);
        if (zoom - self.zoom).abs() < 1e-3 {
            return;
        }
        self.zoom = zoom;
        if let Some(view) = &self.view {
            if let Err(error) = view.zoom(zoom) {
                self.notice = Some(format!("页面缩放失败：{error}"));
            }
        }
    }

    pub fn is_attached(&self) -> bool {
        self.view.is_some()
    }

    /// Open the platform print dialog for the current page.
    pub fn print_page(&mut self) {
        let Some(view) = &self.view else {
            self.notice = Some("页面尚未加载，无法打印".to_owned());
            return;
        };
        match view.print() {
            Ok(()) => self.notice = Some("已打开打印对话框".to_owned()),
            Err(error) => self.notice = Some(format!("打印页面失败：{error}")),
        }
    }

    /// Whether the in-page find bar is open.
    pub fn find_open(&self) -> bool {
        self.find_open
    }

    /// The current in-page find query.
    pub fn find_query(&self) -> &str {
        &self.find_query
    }

    /// Whether find matching is case-sensitive.
    pub fn find_case_sensitive(&self) -> bool {
        self.find_case_sensitive
    }

    /// The active match (zero-based) and total matches.
    pub fn find_position(&self) -> (usize, usize) {
        (self.find_current, self.find_total)
    }

    /// Open the in-page find bar and focus its input.
    pub fn open_find(&mut self) {
        self.find_open = true;
        self.find_focus = true;
    }

    /// Close the in-page find bar and clear page highlights.
    pub fn close_find(&mut self) {
        self.find_open = false;
        self.find_query.clear();
        self.find_focus = false;
        self.find_current = 0;
        self.find_total = 0;
        if let Some(view) = &self.view {
            let _ = view.evaluate_script("window.__danmoFind && window.__danmoFind.clear();");
        }
    }

    fn drain_find_result(&mut self) {
        if let Ok(mut slot) = self.find_result.lock() {
            if let Some(result) = slot.take() {
                self.find_current = result.current;
                self.find_total = result.total;
            }
        }
    }

    fn eval_find_script(&mut self, ctx: &egui::Context, script: &str) {
        let Some(view) = &self.view else {
            self.find_current = 0;
            self.find_total = 0;
            return;
        };
        let slot = Arc::clone(&self.find_result);
        let wake = ctx.clone();
        let result = view.evaluate_script_with_callback(script, move |raw| {
            if let Some(result) = parse_find_result(&raw) {
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some(result);
                }
            }
            wake.request_repaint();
        });
        match result {
            Ok(()) => self.script_error = None,
            Err(error) => {
                self.script_error = Some(format!("页面脚本执行失败：{error}"));
            }
        }
    }

    fn run_find_query(&mut self, ctx: &egui::Context) {
        let query = serde_json::to_string(&self.find_query).unwrap_or_else(|_| "\"\"".to_owned());
        let case_sensitive = self.find_case_sensitive;
        let script =
            format!("{FIND_JS}\nwindow.__danmoFind.query({query}, false, {case_sensitive})");
        self.eval_find_script(ctx, &script);
    }

    fn run_find_step(&mut self, ctx: &egui::Context, direction: i32) {
        let script = format!("window.__danmoFind && window.__danmoFind.step({direction})");
        self.eval_find_script(ctx, &script);
    }

    pub fn annotations(&self) -> &[Annotation] {
        &self.annotations
    }

    pub fn remove_annotation(&mut self, id: usize) {
        self.annotations.retain(|annotation| annotation.id != id);
        if self.shown_annotation == Some(id) {
            self.shown_annotation = None;
            self.run_script("window.__danmoClearHighlight && window.__danmoClearHighlight();");
        }
    }

    pub fn is_picking(&self) -> bool {
        self.picking
    }

    pub fn set_picking(&mut self, picking: bool) {
        self.picking = picking;
        if !picking {
            self.picked = None;
            self.focus_draft = false;
        }
        self.shown_annotation = None;
        let script = self.annotate_script(picking);
        self.run_script(&script);
    }

    /// Inject `script` into the page, recording any failure instead of
    /// swallowing it.
    fn run_script(&mut self, script: &str) {
        let result = self.view.as_ref().map(|view| view.evaluate_script(script));
        match result {
            Some(Ok(())) => self.script_error = None,
            Some(Err(error)) => {
                self.script_error = Some(format!("页面脚本执行失败：{error}"));
            }
            None => {}
        }
    }

    /// Take the prompt the annotation list handed to the host composer, if any.
    pub fn take_send_request(&mut self) -> Option<String> {
        self.pending_send.take()
    }

    /// The in-page picker entry point: inject the script, then turn it on/off
    /// with the theme accent so the spotlight matches the app chrome.
    fn annotate_script(&self, on: bool) -> String {
        let accent = if self.accent.is_empty() {
            "#3b82f6"
        } else {
            self.accent.as_str()
        };
        format!(
            "{ANNOTATE_JS}\nwindow.__danmoAnnotate({}, {{accent: \"{accent}\", dark: {}}});",
            if on { "true" } else { "false" },
            self.dark
        )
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
                self.focus_draft = true;
                ctx.request_repaint();
            } else if message.contains("\"cancel\"") {
                self.set_picking(false);
                ctx.request_repaint();
            }
        }
    }

    /// Why the platform view could not be created, if it failed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Show the address bar and reserve the rest of `ui` for the web view.
    pub fn show(&mut self, ui: &mut Ui) {
        self.drain_browser_events(ui.ctx());
        self.drain_find_result();
        if ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::F)) {
            self.open_find();
        }
        if ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::L)) {
            self.focus_address();
        }
        let theme = theme(ui.ctx());
        self.accent = hex(theme.palette.accent);
        self.dark = theme.mode.is_dark();

        let outcome = self.show_toolbar(ui);
        if let Some(zoom) = outcome.zoom_request {
            self.set_zoom(zoom);
        }
        if outcome.toggle_find {
            if self.find_open {
                self.close_find();
            } else {
                self.open_find();
            }
        }
        if outcome.print_page {
            self.print_page();
        }
        if self.find_open {
            self.show_find_bar(ui);
        }
        if outcome.stop {
            self.run_script("window.stop()");
            self.loading = false;
        }
        if outcome.go {
            let address = normalize_address(&self.address);
            if address_allowed(&address) {
                self.address = address.clone();
                self.navigate(address);
            } else {
                self.error = Some("不支持该地址协议".to_owned());
            }
        }
        if outcome.copy {
            ui.ctx().copy_text(self.address.clone());
        }
        if outcome.external && address_allowed(&self.address) {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(self.address.clone()));
        }

        self.show_notices(ui);
        self.show_pick_banner(ui);

        self.drain_ipc(ui.ctx());
        if self.picked.is_some() || !self.annotations.is_empty() {
            ui.add_space(6.0);
            self.annotation_editor(ui);
            self.annotation_list(ui);
        }

        if self.show_failure(ui) {
            return;
        }
        if self.show_blank(ui) {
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
                self.run_script(&format!("{ANNOTATE_JS};window.__danmoAnnotate(true);"));
            }
            ctx.request_repaint();
        }
        self.drain_ipc(ctx);
        self.drain_browser_events(ctx);
        if self.error.is_some() || egui::Popup::is_any_open(ctx) {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if self.view.is_none() {
            let loaded = Arc::clone(&self.loaded);
            let ipc = Arc::clone(&self.ipc);
            // The page runs on its own compositor: a pick or a finished load
            // queues state that egui only drains on its next frame, so ask for
            // one instead of waiting for unrelated input.
            let wake = ctx.clone();
            let wake_load = ctx.clone();
            let browser_nav = Arc::clone(&self.browser);
            let wake_nav = ctx.clone();
            let browser_window = Arc::clone(&self.browser);
            let wake_window = ctx.clone();
            let browser_download = Arc::clone(&self.browser);
            let wake_download = ctx.clone();
            let browser_completed = Arc::clone(&self.browser);
            let wake_completed = ctx.clone();
            let builder = wry::WebViewBuilder::new()
                .with_ipc_handler(move |request| {
                    if let Ok(mut queue) = ipc.lock() {
                        queue.push(request.body().clone());
                    }
                    wake.request_repaint();
                })
                .with_on_page_load_handler(move |event, url| {
                    if matches!(event, wry::PageLoadEvent::Finished) {
                        if let Ok(mut slot) = loaded.lock() {
                            *slot = Some(url);
                        }
                        wake_load.request_repaint();
                    }
                })
                .with_navigation_handler(move |url| {
                    if navigation_allowed(&url) {
                        true
                    } else {
                        push_browser_notice(
                            &browser_nav,
                            &wake_nav,
                            format!("已拦截不支持的地址：{url}"),
                        );
                        false
                    }
                })
                .with_new_window_req_handler(move |url, _features| {
                    if external_open_allowed(&url) {
                        if let Ok(mut events) = browser_window.lock() {
                            events.external.push(url);
                        }
                    } else {
                        push_browser_notice(
                            &browser_window,
                            &wake_window,
                            format!("已拦截新窗口请求：{url}"),
                        );
                    }
                    wake_window.request_repaint();
                    wry::NewWindowResponse::Deny
                })
                .with_download_started_handler(move |url, _path| {
                    if download_allowed(&url) {
                        push_browser_notice(
                            &browser_download,
                            &wake_download,
                            format!("开始下载：{url}"),
                        );
                        true
                    } else {
                        push_browser_notice(
                            &browser_download,
                            &wake_download,
                            format!("已拦截下载：{url}"),
                        );
                        false
                    }
                })
                .with_download_completed_handler(move |url, _path, success| {
                    let message = if success {
                        format!("下载完成：{url}")
                    } else {
                        format!("下载失败：{url}")
                    };
                    push_browser_notice(&browser_completed, &wake_completed, message);
                });
            let builder = match &self.page {
                Page::Url(url) => builder.with_url(url.clone()),
                Page::Html(html) => builder.with_html(html.clone()),
            };
            match builder.build_as_child(window) {
                Ok(view) => {
                    let _ = view.zoom(self.zoom);
                    self.view = Some(view);
                    self.error = None;
                }
                Err(error) => {
                    self.loading = false;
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

    fn drain_browser_events(&mut self, ctx: &egui::Context) {
        let (external, notice) = self
            .browser
            .lock()
            .map(|mut events| (std::mem::take(&mut events.external), events.notice.take()))
            .unwrap_or_default();
        for url in external {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        if let Some(notice) = notice {
            self.notice = Some(notice);
        }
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
        self.script_error = None;
        self.notice = None;
        self.find_current = 0;
        self.find_total = 0;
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
                if let Err(error) = view.load_url(&url) {
                    self.error = Some(format!("无法加载 {url}：{error}"));
                }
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
            if let Err(error) = view.load_url(&url) {
                self.error = Some(format!("无法加载 {url}：{error}"));
            }
        }
    }

    /// The rect the panel reserved on the last pass, for hosts that clip overlays.
    pub fn placeholder_rect(&self) -> Option<egui::Rect> {
        self.placeholder
    }
}

fn push_browser_notice(events: &Arc<Mutex<BrowserEvents>>, wake: &egui::Context, message: String) {
    if let Ok(mut guard) = events.lock() {
        guard.notice = Some(message);
    }
    wake.request_repaint();
}

/// Whether an in-page navigation may stay inside the embedded view.
pub fn navigation_allowed(url: &str) -> bool {
    address_allowed(url)
}

/// Whether a new-window request should be handed to the system browser.
pub fn external_open_allowed(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    address_allowed(url)
        && (lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("mailto:"))
}

/// Whether a download request may proceed.
pub fn download_allowed(url: &str) -> bool {
    address_allowed(url)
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
    #[test]
    fn annotate_script_passes_node_tests() {
        let path =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/annotate.test.mjs");
        let Ok(status) = std::process::Command::new("node")
            .arg("--test")
            .arg(&path)
            .status()
        else {
            return;
        };
        assert!(status.success(), "annotate.js node tests failed");
    }

    use super::*;

    #[test]
    fn find_script_passes_node_tests() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/find.test.mjs");
        let Ok(status) = std::process::Command::new("node")
            .arg("--test")
            .arg(&path)
            .status()
        else {
            return;
        };
        assert!(status.success(), "find.js node tests failed");
    }

    #[test]
    fn print_without_view_reports_a_notice() {
        let mut panel = WebViewPanel::new("https://a.dev");
        panel.print_page();
        assert!(panel
            .notice
            .as_deref()
            .is_some_and(|notice| notice.contains("尚未加载")));
    }

    #[test]
    fn parses_find_results() {
        let result = parse_find_result(r#"{"index":1,"total":4}"#).expect("result");
        assert_eq!(
            result,
            FindResult {
                current: 1,
                total: 4
            }
        );
        let none = parse_find_result(r#"{"index":-1,"total":0}"#).expect("empty");
        assert_eq!(
            none,
            FindResult {
                current: 0,
                total: 0
            }
        );
        assert!(parse_find_result("not-json").is_none());
    }

    #[test]
    fn find_bar_opens_types_and_closes() {
        use egui::{Key, Modifiers, Role};
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://a.dev");
        let mut harness = Harness::builder().with_size([760.0, 560.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
        harness.run_steps(2);
        assert!(harness.state().find_open());
        harness
            .get_by_role_and_label(Role::TextInput, "页面内查找")
            .click();
        harness.run_steps(1);
        harness
            .get_by_role_and_label(Role::TextInput, "页面内查找")
            .type_text("hello");
        harness.run_steps(2);
        assert_eq!(harness.state().find_query(), "hello");
        harness.get_by_label("Aa").click();
        harness.run_steps(2);
        assert!(harness.state().find_case_sensitive());
        harness.get_by_label("关闭查找").click();
        harness.run_steps(2);
        assert!(!harness.state().find_open());
        assert_eq!(harness.state().find_query(), "");
    }

    #[test]
    fn zoom_is_clamped_and_tracked() {
        let mut panel = WebViewPanel::new("https://a.dev");
        assert_eq!(panel.zoom(), 1.0);
        panel.set_zoom(1.5);
        assert_eq!(panel.zoom(), 1.5);
        panel.set_zoom(10.0);
        assert_eq!(panel.zoom(), 3.0);
        panel.set_zoom(0.1);
        assert_eq!(panel.zoom(), 0.5);
    }

    #[test]
    fn zoom_menu_updates_page_zoom() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://a.dev");
        let mut harness = Harness::builder().with_size([640.0, 560.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        harness.get_by_label("浏览器操作").click();
        harness.run_steps(2);
        harness.get_by_label("放大").click();
        harness.run_steps(2);
        assert!((harness.state().zoom() - 1.1).abs() < 1e-6);
        harness.get_by_label("浏览器操作").click();
        harness.run_steps(2);
        harness.get_by_label("重置缩放").click();
        harness.run_steps(2);
        assert!((harness.state().zoom() - 1.0).abs() < 1e-6);
    }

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
    fn inline_html_is_not_treated_as_a_blank_address() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::with_html("<h1>Inline</h1>");
        let mut harness = Harness::builder().with_size([520.0, 420.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        assert!(
            harness
                .query_all_by_label_contains("输入网址开始浏览")
                .next()
                .is_none(),
            "inline HTML must reserve the page area instead of the blank start page"
        );
        assert!(harness.state().placeholder_rect().is_some());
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

    #[test]
    fn picks_open_the_editor_with_focus() {
        let mut panel = WebViewPanel::new("https://a.dev/pricing");
        panel.ipc.lock().unwrap().push(pick_message(
            "button.primary",
            "button.primary",
            "开始配置",
        ));
        panel.drain_ipc(&egui::Context::default());
        let pick = panel.picked.clone().expect("pick opens the editor");
        assert_eq!(pick.selector, "button.primary");
        assert!(!panel.is_picking());
        assert!(panel.focus_draft);
    }

    #[test]
    fn saving_a_note_returns_to_element_selection() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://a.dev/pricing");
        let ipc = Arc::clone(&panel.ipc);
        let mut harness = Harness::builder().with_size([480.0, 640.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        ipc.lock()
            .unwrap()
            .push(pick_message("button.primary", "button.primary", "开始配置"));
        harness.run_steps(2);
        harness.get_by_label("批注内容").type_text("改成主按钮");
        harness.run_steps(2);
        harness.get_by_label("保存批注").click();
        harness.run_steps(3);
        assert_eq!(harness.state().annotations().len(), 1);
        assert!(
            harness.state().is_picking(),
            "saving keeps selection armed for the next element"
        );
        assert!(harness
            .query_all_by_label_contains("点击页面中的元素")
            .next()
            .is_some());
    }

    #[test]
    fn editor_can_hand_the_note_to_the_composer() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://a.dev/pricing");
        let ipc = Arc::clone(&panel.ipc);
        let mut harness = Harness::builder().with_size([520.0, 680.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        ipc.lock()
            .unwrap()
            .push(pick_message("button.primary", "button.primary", "开始配置"));
        harness.run_steps(2);
        harness
            .get_by_label("批注内容")
            .type_text("把按钮文案改成「开始使用」");
        harness.run_steps(2);
        harness.get_by_label("填入输入框").click();
        harness.run_steps(2);
        let prompt = harness
            .state_mut()
            .take_send_request()
            .expect("the editor hands the note to the host");
        assert!(prompt.contains("把按钮文案改成「开始使用」"));
        assert!(prompt.contains("文本: 「开始配置」"));
        assert_eq!(harness.state().annotations().len(), 1);
    }

    #[test]
    fn narrow_panel_keeps_the_address_and_page_tools() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("about:blank");
        let mut harness = Harness::builder().with_size([420.0, 560.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        assert!(harness.query_all_by_label("浏览器地址").next().is_some());
        assert!(harness.query_all_by_label("后退").next().is_some());
        assert!(harness.query_all_by_label("批注元素").next().is_some());
        assert!(harness.query_all_by_label("浏览器操作").next().is_some());
        assert!(harness.query_all_by_label("输入网址").next().is_some());
        let address = harness.get_by_label("浏览器地址").rect();
        let find = harness.get_by_label("页面内查找").rect();
        assert!(
            address.width() >= 140.0 && find.left() > address.right(),
            "address field stayed narrow: {address:?}"
        );
        assert!(
            find.left() - address.right() < 20.0,
            "address field left a gap before page tools: address {address:?} find {find:?}"
        );
        harness.get_by_label("输入网址").click();
        harness.run_steps(2);
        assert!(
            harness.get_by_label("浏览器地址").is_focused(),
            "the blank page focuses the address field"
        );
    }

    #[test]
    fn annotate_script_carries_the_theme() {
        let mut panel = WebViewPanel::new("https://a.dev");
        panel.accent = "#7c9cff".to_owned();
        panel.dark = false;
        let on = panel.annotate_script(true);
        assert!(on.contains("accent: \"#7c9cff\""));
        assert!(on.contains("dark: false"));
        assert!(on.contains("__danmoAnnotate(true"));
        assert!(panel
            .annotate_script(false)
            .contains("__danmoAnnotate(false"));
    }

    #[test]
    fn annotations_become_a_composer_prompt() {
        let mut panel = WebViewPanel::new("https://a.dev/pricing");
        panel.annotations.push(annotation(
            1,
            "https://a.dev/pricing",
            "button.primary",
            "body > main > button.primary",
            "把按钮文案改成「开始使用」",
        ));
        panel.annotations.push(annotation(
            2,
            "https://a.dev/pricing",
            "nav.tabs",
            "body > header > nav.tabs",
            "与右侧搜索框对齐",
        ));
        let prompt = panel.annotation_prompt();
        assert!(prompt.contains("页面: https://a.dev/pricing"));
        assert!(prompt.contains(
            "`body > main > button.primary` (button.primary) — 把按钮文案改成「开始使用」"
        ));
        assert!(prompt.contains("2. `body > header > nav.tabs`"));
        assert_eq!(prompt.matches("页面:").count(), 1);
        panel.pending_send = Some(prompt);
        assert!(panel.take_send_request().is_some());
        assert!(panel.take_send_request().is_none());
    }

    #[test]
    fn editor_saves_and_the_list_deletes() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://a.dev/pricing");
        let ipc = Arc::clone(&panel.ipc);
        let mut harness = Harness::builder().with_size([640.0, 700.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);

        ipc.lock().unwrap().push(pick_message(
            "body > main > button.primary",
            "button.primary",
            "开始配置",
        ));
        harness.run_steps(2);
        harness
            .get_by_label("批注内容")
            .type_text("把按钮文案改成「开始使用」");
        harness.run_steps(2);
        harness.get_by_label("保存批注").click();
        harness.run_steps(3);

        {
            let state = harness.state();
            assert_eq!(state.annotations().len(), 1);
            assert_eq!(state.annotations()[0].note, "把按钮文案改成「开始使用」");
            assert!(state.picked.is_none(), "saving closes the editor");
        }

        harness.get_by_label("填入输入框").click();
        harness.run_steps(2);
        let prompt = harness
            .state_mut()
            .take_send_request()
            .expect("the list hands its notes to the host");
        assert!(prompt.contains("把按钮文案改成「开始使用」"));

        harness.get_by_label("删除第 1 条批注").click();
        harness.run_steps(2);
        assert!(harness.state().annotations().is_empty());
    }

    fn preview(name: &str, harness: &mut egui_kittest::Harness<'_, WebViewPanel>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/previews");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.png"));
        harness.render().expect("render").save(&path).unwrap();
        println!("wrote {}", path.display());
    }

    fn pick_message(selector: &str, label: &str, text: &str) -> String {
        format!(
            r##"{{"type":"pick","selector":{selector:?},"label":{label:?},"text":{text:?},"rect":[24,40,320,44]}}"##
        )
    }

    fn annotation(id: usize, url: &str, label: &str, selector: &str, note: &str) -> Annotation {
        Annotation {
            id,
            url: url.to_owned(),
            pick: ElementPick {
                selector: selector.to_owned(),
                label: label.to_owned(),
                text: String::new(),
                rect: [0.0; 4],
            },
            note: note.to_owned(),
        }
    }

    #[test]
    #[ignore = "renders annotation preview PNGs for manual visual review"]
    fn preview_annotation_states() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut installed = false;
        let panel = WebViewPanel::new("https://betteroffice.dev/docs/getting-started");
        let ipc = Arc::clone(&panel.ipc);
        let mut harness = Harness::builder().with_size([660.0, 620.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                egui::Frame::new()
                    .fill(danmo_ui_egui::theme(ui.ctx()).palette.bg_base)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        panel.show(ui);
                    });
            },
            panel,
        );
        harness.run_steps(2);
        preview("annotate-idle", &mut harness);

        ipc.lock().unwrap().push(pick_message(
            "body > main > section.hero > button.primary",
            "button.primary",
            "开始配置",
        ));
        harness.run_steps(2);
        preview("annotate-editor", &mut harness);

        harness
            .get_by_label("批注内容")
            .type_text("把按钮文案改成「开始使用」");
        harness.run_steps(2);
        harness.get_by_label("保存批注").click();
        harness.run_steps(3);
        {
            let panel = harness.state_mut();
            panel.annotations.push(annotation(
                2,
                &panel.address.clone(),
                "nav.tabs",
                "body > header > nav.tabs",
                "与右侧搜索框对齐",
            ));
            panel.annotations.push(annotation(
                3,
                &panel.address.clone(),
                "section.hero h1",
                "body > main > section.hero > h1",
                "标题字重降到 600",
            ));
        }
        harness.run_steps(2);
        preview("annotate-list", &mut harness);

        harness.get_by_label("浏览器操作").hover();
        for step in 0..40 {
            harness.input_mut().time = Some(10.0 + step as f64 * 0.05);
            harness.step();
        }
        preview("annotate-tooltip", &mut harness);

        harness.get_by_label("填入输入框").click();
        harness.run_steps(2);
        let prompt = harness.state_mut().take_send_request();
        assert!(
            prompt
                .as_deref()
                .is_some_and(|prompt| prompt.contains("把按钮文案改成「开始使用」")),
            "send request carries the notes: {prompt:?}"
        );
    }

    #[test]
    fn browser_policies_block_dangerous_schemes() {
        assert!(navigation_allowed("https://a.dev/page"));
        assert!(navigation_allowed("file:///tmp/a.html"));
        assert!(!navigation_allowed("javascript:alert(1)"));
        assert!(external_open_allowed("https://a.dev"));
        assert!(external_open_allowed("mailto:hi@a.dev"));
        assert!(!external_open_allowed("file:///tmp/a.html"));
        assert!(!external_open_allowed("javascript:alert(1)"));
        assert!(download_allowed("https://a.dev/file.zip"));
        assert!(!download_allowed("vbscript:msgbox(1)"));
    }

    #[test]
    fn external_requests_and_notices_are_drained() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let panel = WebViewPanel::new("https://a.dev");
        let browser = Arc::clone(&panel.browser);
        let mut installed = false;
        let mut harness = Harness::builder().with_size([640.0, 620.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        {
            let mut events = browser.lock().unwrap();
            events.external.push("https://b.dev/docs".to_owned());
            events.notice = Some("开始下载：https://a.dev/file.zip".to_owned());
        }
        harness.step();
        assert!(
            harness
                .query_all_by_label_contains("开始下载：https://a.dev/file.zip")
                .next()
                .is_some(),
            "download notice is shown"
        );
        let opened = harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some((open.url.clone(), open.new_tab)),
                _ => None,
            });
        assert_eq!(opened, Some(("https://b.dev/docs".to_owned(), true)));
    }

    #[test]
    fn failure_page_offers_retry_and_external_open() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut panel = WebViewPanel::new("https://a.dev");
        panel.error = Some("连接超时".to_owned());
        let mut installed = false;
        let mut harness = Harness::builder().with_size([640.0, 560.0]).build_ui_state(
            move |ui, panel: &mut WebViewPanel| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                panel.show(ui);
            },
            panel,
        );
        harness.run_steps(2);
        assert!(harness
            .query_all_by_label_contains("无法打开页面")
            .next()
            .is_some());
        assert!(harness
            .query_all_by_label_contains("连接超时")
            .next()
            .is_some());
        harness.get_by_label("在系统浏览器中打开").click();
        harness.step();
        let opened = harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            });
        assert_eq!(opened.as_deref(), Some("https://a.dev"));
        harness.get_by_label("重试加载").click();
        harness.step();
        assert!(harness.state().error().is_none());
    }
}
