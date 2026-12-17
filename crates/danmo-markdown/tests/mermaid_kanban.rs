//! Mermaid kanban rendering and links through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
kanban
  todo[待办]
    task1[设计接口]
    task2[补充测试]
  done[已完成]
    task3[发布版本]
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  class task1 hot
  click task1 "https://example.com/design"
```"#;

#[test]
fn kanban_renders_instead_of_fallback() {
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
    assert!(
        harness
            .query_all_by_label_contains("kanban · 看板布局")
            .next()
            .is_some(),
        "kanban caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "kanban does not fall back to the placeholder card"
    );
    let image = harness.render().expect("render kanban");
    assert!(image.width() > 0);
    assert!(image.height() > 0);
}

#[test]
fn kanban_card_click_link_opens_url() {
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
        .get_by_label_contains("https://example.com/design")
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
    assert_eq!(
        opened,
        Some(("https://example.com/design".to_owned(), true))
    );
}
