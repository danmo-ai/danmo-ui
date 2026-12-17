//! Mermaid ER diagram rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
erDiagram
  CUSTOMER {
    string id PK
    string name
  }
  ORDER {
    string id PK
    int customer_id FK
  }
  CUSTOMER ||--o{ ORDER : places
  ORDER ||..|{ LINE_ITEM : contains
```"#;

#[test]
fn er_diagram_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("er · 实体关系布局")
            .next()
            .is_some(),
        "ER caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "ER diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render ER diagram");
    assert!(image.width() > 0);
}
