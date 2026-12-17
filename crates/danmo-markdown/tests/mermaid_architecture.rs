//! Mermaid architecture diagram rendering and links.

use danmo_markdown::MarkdownView;
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
architecture-beta
  group api(cloud)[API]
  service db(database)[Database] in api
  service server(server)[Server] in api
  db:L -- R:server
  click db "https://example.com/db"
```"#;

#[test]
fn architecture_renders_instead_of_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 480.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("architecture · 架构布局")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
    let image = harness.render().expect("render architecture");
    assert!(image.width() > 0);
    assert!(image.height() > 0);
}

#[test]
fn architecture_node_click_link_opens_url() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([760.0, 480.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/db")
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
    assert_eq!(opened, Some(("https://example.com/db".to_owned(), true)));
}
