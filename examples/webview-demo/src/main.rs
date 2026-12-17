//! Shows a wry web view inside an eframe window, sized by an egui rect.

use danmo_webview::WebViewPanel;

const PAGE: &str = r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<title>Danmo WebView</title>
<style>
  :root { color-scheme: dark; }
  body { margin: 0; font: 15px/1.6 -apple-system, "PingFang SC", system-ui, sans-serif;
         background: #141416; color: #ececef; display: grid; place-items: center; min-height: 100vh; }
  main { max-width: 620px; padding: 48px; }
  h1 { font-size: 28px; margin: 0 0 8px; }
  p { color: #a4a4ad; margin: 0 0 16px; }
  code { background: #242428; border-radius: 6px; padding: 2px 6px; }
  a { color: #7aa7ff; }
</style>
</head>
<body>
<main>
  <h1>Danmo WebView</h1>
  <p>这是 wry 子 WebView，位置和大小由 egui 的 <code>EmbeddedView</code> 矩形驱动。</p>
  <p>可在地址栏输入网址跳转，或用工具栏后退 / 前进 / 刷新。</p>
  <p><a href="https://betteroffice.dev">betteroffice.dev</a></p>
</main>
</body>
</html>"#;

struct Demo {
    panel: WebViewPanel,
    window: Option<eframe::EmbeddedViews>,
}

impl Demo {
    fn new() -> Self {
        Self {
            panel: WebViewPanel::with_html(PAGE),
            window: None,
        }
    }
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.window = Some(frame.embedded_views().clone());
        ui.painter()
            .rect_filled(ui.max_rect(), 0, egui::Color32::from_rgb(0x14, 0x14, 0x16));
        self.panel.show(ui);
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(window) = &self.window {
            self.panel.sync(window, ctx, &output.platform_output);
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 720.0])
            .with_min_inner_size([640.0, 420.0])
            .with_title("Danmo WebView"),
        ..Default::default()
    };
    eframe::run_native(
        "Danmo WebView",
        options,
        Box::new(|_cc| Ok(Box::new(Demo::new()))),
    )
}
