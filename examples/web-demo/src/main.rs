//! Browser entry point for the Danmo design system demo.

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("web-demo runs in the browser: cd examples/web-demo && trunk serve");
    eprintln!("On the desktop use: cargo run -p native-demo");
}

#[cfg(target_arch = "wasm32")]
fn main() {
    // The browser entry point is the wasm-bindgen `start` function.
}

#[cfg(target_arch = "wasm32")]
mod web {
    use danmo_ui_core::ThemeMode;
    use danmo_ui_egui::fonts;
    use web_demo::{Demo, Page};

    const WEB_FONT: &[u8] = include_bytes!("../assets/DanmoSansSC.ttf");
    const WEB_FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/DanmoSansSC-SemiBold.ttf");

    #[wasm_bindgen::prelude::wasm_bindgen(start)]
    pub async fn start() -> Result<(), wasm_bindgen::JsValue> {
        use wasm_bindgen::{JsCast, JsValue};

        console_error_panic_hook::set_once();
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("no document"))?;
        if let Some(loading) = document.get_element_by_id("loading") {
            loading.remove();
        }
        let canvas = document
            .get_element_by_id("danmo_canvas")
            .ok_or_else(|| JsValue::from_str("missing #danmo_canvas"))?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .map_err(|_| JsValue::from_str("#danmo_canvas is not a canvas"))?;
        let options = eframe::WebOptions {
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        };
        eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(WebDemo::new(&cc.egui_ctx)))),
            )
            .await
    }

    fn query_param(name: &str) -> Option<String> {
        let search = web_sys::window()?.location().search().ok()?;
        search
            .trim_start_matches('?')
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    }

    fn system_reduces_transparency() -> bool {
        web_sys::window()
            .and_then(|w| w.match_media("(prefers-reduced-transparency: reduce)").ok())
            .flatten()
            .is_some_and(|query| query.matches())
    }

    struct WebDemo {
        demo: Demo,
        url: String,
    }

    impl WebDemo {
        fn new(ctx: &egui::Context) -> Self {
            let mut demo = Demo::new(ctx);
            fonts::install_embedded_fonts(
                ctx,
                fonts::EmbeddedFont {
                    name: "danmo-web-cjk",
                    bytes: WEB_FONT.to_vec(),
                    index: 0,
                },
                Some(fonts::EmbeddedFont {
                    name: "danmo-web-cjk-semibold",
                    bytes: WEB_FONT_SEMIBOLD.to_vec(),
                    index: 0,
                }),
            );
            if let Some(id) = query_param("theme") {
                demo.set_theme(ctx, &id);
            }
            let mode = match query_param("mode").as_deref() {
                Some("light") => ThemeMode::Light,
                Some("dark") => ThemeMode::Dark,
                _ => danmo_ui_egui::system_theme_mode(ctx).unwrap_or(ThemeMode::Light),
            };
            demo.set_mode(ctx, mode);
            if let Some(page) = query_param("section").and_then(|s| Page::from_slug(&s)) {
                demo.open(page);
            }
            match query_param("drawer").as_deref() {
                Some("left") => demo.gallery.open_drawer(true),
                Some("right") => demo.gallery.open_drawer(false),
                _ => {}
            }
            demo.set_reduce_transparency(system_reduces_transparency());
            Self {
                demo,
                url: String::new(),
            }
        }

        fn sync_url(&mut self) {
            let mode = if self.demo.theme_mode().is_dark() {
                "dark"
            } else {
                "light"
            };
            let href = format!(
                "?section={}&theme={}&mode={mode}",
                self.demo.page().slug(),
                self.demo.theme_id()
            );
            if href == self.url {
                return;
            }
            if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
                let _ =
                    history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&href));
            }
            self.url = href;
        }
    }

    impl eframe::App for WebDemo {
        fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.demo.show_ui(root);
            self.sync_url();
        }
    }
}
