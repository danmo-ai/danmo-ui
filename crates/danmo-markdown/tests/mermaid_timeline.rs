//! Mermaid timeline rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
timeline
  title 产品里程碑
  section 启动
  2025 Q4 : 立项 : 设计系统
  2026 Q1 : 组件库
  section 交付
  2026 Q2 : 原生应用 : 文档 Surface
```"#;

#[test]
fn timeline_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 560.0])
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
            .query_all_by_label_contains("timeline · 时间线布局")
            .next()
            .is_some(),
        "timeline caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "timelines do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render timeline");
    assert!(image.width() > 0);
}
