//! Mermaid pie chart rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
pie title 模型调用分布
  "Sonnet" : 640
  "GPT" : 240
  "本地" : 120
```"#;

#[test]
fn pie_chart_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 480.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(
        harness
            .query_all_by_label_contains("pie · 饼图布局")
            .next()
            .is_some(),
        "pie caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "pie charts do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render pie chart");
    assert!(image.width() > 0);
}
