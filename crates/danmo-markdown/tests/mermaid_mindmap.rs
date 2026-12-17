//! Mermaid mindmap rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
mindmap
  root((产品规划))
    设计系统
      组件令牌
      动效
    文档表面
      Markdown
      Office
    工程
      性能
      可访问性
```"#;

#[test]
fn mindmap_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("mindmap · 思维导图布局")
            .next()
            .is_some(),
        "mindmap caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "mindmaps do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render mindmap");
    assert!(image.width() > 0);
}
