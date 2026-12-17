//! Markdown re-renders with the active design theme.

use std::cell::Cell;
use std::rc::Rc;

use danmo_markdown::MarkdownView;
use danmo_ui_core::Theme;
use egui_kittest::Harness;

#[test]
fn markdown_follows_theme_switches() {
    let dark = Rc::new(Cell::new(true));
    let dark_render = dark.clone();
    let mut initialized = false;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 560.0])
        .build_ui(move |ui| {
            if !initialized {
                danmo_ui_egui::install(ui.ctx());
                initialized = true;
            }
            let theme = if dark_render.get() {
                Theme::dark()
            } else {
                Theme::light()
            };
            danmo_ui_egui::apply_theme(ui.ctx(), &theme);
            let view = view.get_or_insert_with(|| {
                MarkdownView::new(
                    "# 主题标题\n\n正文段落与 [链接](https://example.com)。\n\n| 列 A | 列 B |\n| --- | --- |\n| 1 | 2 |\n\n```rust\nlet answer = 42; // 注释\n```\n\n```mermaid\nflowchart LR\n  A[开始] --> B[结束]\n```\n\n```diff\n- old\n+ new\n```",
                )
            });
            view.show(ui);
        });
    harness.run_steps(4);
    let dark_image = harness.render().expect("render dark markdown");
    dark.set(false);
    harness.run_steps(4);
    let light_image = harness.render().expect("render light markdown");
    assert_ne!(
        dark_image.as_raw(),
        light_image.as_raw(),
        "Markdown must repaint when the theme changes"
    );
}
