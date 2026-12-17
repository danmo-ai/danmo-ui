//! Mermaid journey rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
journey
  title 用户旅程
  section 进入工作区
    打开项目: 5: 用户
    等待索引: 3: 用户, 系统
  section 完成交付
    查看差异: 4: 用户
```"#;

#[test]
fn journey_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("journey · 旅程布局")
            .next()
            .is_some(),
        "journey caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "journeys do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render journey");
    assert!(image.width() > 0);
}
