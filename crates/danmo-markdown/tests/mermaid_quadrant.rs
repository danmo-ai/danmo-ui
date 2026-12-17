//! Mermaid quadrantChart rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
quadrantChart
  title 活动触达与参与度
  x-axis 低触达 --> 高触达
  y-axis 低参与 --> 高参与
  quadrant-1 重点扩展
  quadrant-2 需要推广
  quadrant-3 重新评估
  quadrant-4 可以改进
  活动 A: [0.3, 0.6]
  活动 B: [0.45, 0.23]
  活动 C: [0.78, 0.82]
```"#;

#[test]
fn quadrant_chart_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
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
            .query_all_by_label_contains("quadrant · 象限布局")
            .next()
            .is_some(),
        "quadrant caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "quadrant charts do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render quadrant chart");
    assert!(image.width() > 0);
}
