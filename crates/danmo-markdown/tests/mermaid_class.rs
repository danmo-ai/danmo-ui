//! Mermaid class diagram rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
classDiagram
  class Animal {
    +String name
    +eat()
  }
  class Dog {
    +bark()
  }
  Animal <|-- Dog
  Dog --> Food : likes
  Dog *-- Toy
```"#;

#[test]
fn class_diagram_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("class · 类图布局")
            .next()
            .is_some(),
        "class caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "class diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render class diagram");
    assert!(image.width() > 0);
}

#[test]
fn class_annotation_renders_instead_of_fallback() {
    let source = r#"```mermaid
classDiagram
 class Shape {
   <<interface>>
   +area()
 }
 Shape <|-- Circle
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(source)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("class · 类图布局")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
}
