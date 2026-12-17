//! Mermaid block-beta rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
block-beta
  columns 3
  client["Client"] space api["API"]
  block:services["Services"]
    columns 3
    auth(("Auth")) cache{{"Cache"}} queue["Queue"]
  end
  block:storage["Storage"]
    columns 2
    db["Database"] blob["Blob Store"]
  end
  client --> api
  api --> auth
  api --> cache
  auth --> db
```"#;

#[test]
fn block_diagram_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("block · 块图布局")
            .next()
            .is_some(),
        "block caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "block diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render block diagram");
    assert!(image.width() > 0);
}
