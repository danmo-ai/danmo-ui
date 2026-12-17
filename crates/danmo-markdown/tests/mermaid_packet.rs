//! Mermaid packet diagram rendering and links through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
packet-beta title "TCP Header"
  0-15: "Source Port"
  16-31: "Destination Port"
  32-63: "Sequence Number"
  click "Source Port" "https://example.com/port"
```"#;

#[test]
fn packet_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 420.0])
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
            .query_all_by_label_contains("packet · 报文布局")
            .next()
            .is_some(),
        "packet caption is shown"
    );
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
    let image = harness.render().expect("render packet");
    assert!(image.width() > 0);
    assert!(image.height() > 0);
}

#[test]
fn packet_field_click_link_opens_url() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 420.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/port")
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
    assert_eq!(opened, Some(("https://example.com/port".to_owned(), true)));
}
