//! Chrome-less WebView surface for plugin-provided application workbenches.

use std::sync::{Arc, Mutex};

use danmo_ui_egui::{Button, Notice};
use egui::Ui;

/// A plugin application surface. The native product owns navigation and handles
/// the small typed IPC stream; the web page never receives a shell capability.
pub struct ExtensionView {
    id: egui::Id,
    url: String,
    initialization_script: String,
    view: Option<wry::WebView>,
    placeholder: Option<egui::Rect>,
    messages: Arc<Mutex<Vec<String>>>,
    loaded: Arc<Mutex<bool>>,
    error: Option<String>,
    retry: bool,
}

impl ExtensionView {
    pub fn new(
        id_source: impl std::hash::Hash + std::fmt::Debug,
        url: impl Into<String>,
        initialization_script: impl Into<String>,
    ) -> Self {
        Self {
            id: egui::Id::unique(id_source),
            url: url.into(),
            initialization_script: initialization_script.into(),
            view: None,
            placeholder: None,
            messages: Arc::new(Mutex::new(Vec::new())),
            loaded: Arc::new(Mutex::new(false)),
            error: None,
            retry: false,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(error) = self.error.clone() {
            self.placeholder = None;
            Notice::danger("工作台加载失败")
                .body(error.as_str())
                .show(ui);
            if Button::new("重新加载").show(ui).clicked() {
                self.retry = true;
            }
            return;
        }
        let response = ui.add(egui::EmbeddedView::new(self.id));
        self.placeholder = Some(response.rect);
    }

    pub fn take_messages(&mut self) -> Vec<String> {
        self.messages
            .lock()
            .map(|mut messages| std::mem::take(&mut *messages))
            .unwrap_or_default()
    }

    pub fn sync(
        &mut self,
        window: &impl wry::raw_window_handle::HasWindowHandle,
        ctx: &egui::Context,
        output: &egui::PlatformOutput,
    ) {
        let shown = output
            .embedded_views
            .iter()
            .find(|view| view.id == self.id)
            .map(|view| view.visible);
        let Some(shown) = shown else {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        };
        if shown.width() <= 0.0 || shown.height() <= 0.0 {
            return;
        }
        if self.loaded.lock().map(|loaded| *loaded).unwrap_or(false) {
            if let Ok(mut loaded) = self.loaded.lock() {
                *loaded = false;
            }
            self.error = None;
        }
        if self.retry {
            self.retry = false;
            self.view = None;
            self.error = None;
        }
        if self.error.is_some() || egui::Popup::is_any_open(ctx) {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            return;
        }
        if self.view.is_none() {
            let messages = Arc::clone(&self.messages);
            let wake = ctx.clone();
            let loaded = Arc::clone(&self.loaded);
            let wake_load = ctx.clone();
            let allowed_url = self.url.clone();
            let builder = wry::WebViewBuilder::new()
                .with_url(self.url.clone())
                .with_initialization_script(self.initialization_script.clone())
                .with_ipc_handler(move |request| {
                    if let Ok(mut messages) = messages.lock() {
                        messages.push(request.body().clone());
                    }
                    wake.request_repaint();
                })
                .with_on_page_load_handler(move |event, _url| {
                    if matches!(event, wry::PageLoadEvent::Finished) {
                        if let Ok(mut loaded) = loaded.lock() {
                            *loaded = true;
                        }
                        wake_load.request_repaint();
                    }
                })
                .with_navigation_handler(move |url| url == allowed_url)
                .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Deny)
                .with_download_started_handler(|_url, _path| false);
            match builder.build_as_child(window) {
                Ok(view) => self.view = Some(view),
                Err(error) => {
                    self.error = Some(error.to_string());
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
}
