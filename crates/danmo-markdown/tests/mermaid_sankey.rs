//! Mermaid sankey-beta rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
sankey-beta
  AI,Research,30
  AI,Product,50
  AI,Infra,20
  Research,Models,18
  Research,Papers,12
  Product,Features,40
  Product,Support,10
  Infra,Compute,20
```"#;

#[test]
fn sankey_diagram_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 520.0])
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
            .query_all_by_label_contains("sankey · 桑基图布局")
            .next()
            .is_some(),
        "sankey caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "sankey diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render sankey diagram");
    assert!(image.width() > 0);
}
