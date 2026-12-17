//! Mermaid gantt rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
gantt
  title 项目排期
  dateFormat YYYY-MM-DD
  section 设计
  线框图 :a1, 2026-12-01, 3d
  评审 :crit, after a1, 2d
  section 开发
  API :done, 2026-12-05, 2026-12-09
  发布 :milestone, m1, 2026-12-10, 0d
```"#;

#[test]
fn gantt_chart_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("gantt · 甘特图布局")
            .next()
            .is_some(),
        "gantt caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "gantt charts do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render gantt chart");
    assert!(image.width() > 0);
}
