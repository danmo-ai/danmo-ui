//! Mermaid requirement diagram rendering and links through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
requirementDiagram
  requirement login_req {
    id: 1
    text: 用户登录必须经过校验
    risk: high
    verifymethod: test
  }
  element auth_service {
    type: service
  }
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  class login_req hot
  click login_req "https://example.com/req"
  auth_service - satisfies -> login_req
```"#;

#[test]
fn requirement_diagram_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("requirement · 需求图布局")
            .next()
            .is_some(),
        "requirement caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "requirement diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render requirement diagram");
    assert!(image.width() > 0);
    assert!(image.height() > 0);
}

#[test]
fn requirement_diagram_click_link_opens_url() {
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
    harness
        .get_by_label_contains("https://example.com/req")
        .click();
    harness.step();
    let opened =
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some((open.url.clone(), open.new_tab)),
                _ => None,
            });
    assert_eq!(opened, Some(("https://example.com/req".to_owned(), true)));
}
