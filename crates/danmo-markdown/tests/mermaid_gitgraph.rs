//! Mermaid gitGraph rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
gitGraph
  commit id: "c0" tag: "v0"
  branch develop
  commit id: "d1" type: HIGHLIGHT
  checkout main
  merge develop id: "m1" type: REVERSE
  commit
```"#;

#[test]
fn git_graph_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("gitGraph · 提交图布局")
            .next()
            .is_some(),
        "gitGraph caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "gitGraph does not fall back to the placeholder card"
    );
    let image = harness.render().expect("render gitGraph");
    assert!(image.width() > 0);
}
