//! Mermaid flowchart click links through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
flowchart LR
  A[文档] --> B[完成]
  click A "https://example.com/docs"
```"#;

#[test]
fn flowchart_click_link_opens_url() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 320.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    let link = harness.get_by_label_contains("https://example.com/docs");
    link.click();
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
        Some(("https://example.com/docs".to_owned(), true)),
        "clicking a Mermaid link opens its URL in a new tab"
    );
}

#[test]
fn class_diagram_click_link_opens_url() {
    const SOURCE: &str = r#"```mermaid
classDiagram
  class Service
  Service --> Repo
  click Service "https://example.com/service"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/service")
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
        Some(("https://example.com/service".to_owned(), true))
    );
}

#[test]
fn state_diagram_click_link_opens_url() {
    const SOURCE: &str = r#"```mermaid
stateDiagram-v2
  [*] --> Draft
  Draft --> Done
  click Draft "https://example.com/draft"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/draft")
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
    assert_eq!(opened, Some(("https://example.com/draft".to_owned(), true)));
}

#[test]
fn er_diagram_click_link_opens_url() {
    const SOURCE: &str = r#"```mermaid
erDiagram
  CUSTOMER ||--o{ ORDER : places
  click CUSTOMER "https://example.com/customer"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/customer")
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
        Some(("https://example.com/customer".to_owned(), true))
    );
}

#[test]
fn sequence_diagram_click_link_opens_url() {
    const SOURCE: &str = r#"```mermaid
sequenceDiagram
  participant A as Alice
  participant B
  A->>B: hi
  click A "https://example.com/alice"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/alice")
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
    assert_eq!(opened, Some(("https://example.com/alice".to_owned(), true)));
}

#[test]
fn block_diagram_click_link_opens_url() {
    const SOURCE: &str = r#"```mermaid
block-beta
  columns 2
  a["Frontend"] b["Backend"]
  click a "https://example.com/frontend"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness
        .get_by_label_contains("https://example.com/frontend")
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
        Some(("https://example.com/frontend".to_owned(), true))
    );
}

#[test]
fn additional_diagram_types_open_click_links() {
    let sources = [
        (
            r#"```mermaid
pie title Pets
 "Dogs" : 60
 "Cats" : 40
 click Dogs "https://example.com/pie"
```"#,
            "https://example.com/pie",
        ),
        (
            r#"```mermaid
quadrantChart
 A: [0.3, 0.6]
 B: [0.8, 0.2]
 click A "https://example.com/quadrant"
```"#,
            "https://example.com/quadrant",
        ),
        (
            r#"```mermaid
sankey-beta
 A,B,10
 B,C,5
 click A "https://example.com/sankey"
```"#,
            "https://example.com/sankey",
        ),
        (
            r#"```mermaid
gitGraph
 commit id: "c0"
 commit id: "c1"
 click c0 "https://example.com/gitgraph"
```"#,
            "https://example.com/gitgraph",
        ),
        (
            r#"```mermaid
gantt
 dateFormat YYYY-MM-DD
 section Build
 API :api, 2026-12-01, 3d
 click api "https://example.com/gantt"
```"#,
            "https://example.com/gantt",
        ),
        (
            r#"```mermaid
mindmap
  root((Mindmap))
    origins[Origins]
  click origins "https://example.com/mindmap"
```"#,
            "https://example.com/mindmap",
        ),
        (
            r#"```mermaid
journey
  section Work
    Make tea: 5: Me
  click "Make tea" "https://example.com/journey"
```"#,
            "https://example.com/journey",
        ),
        (
            r#"```mermaid
timeline
  2002 : LinkedIn
  click LinkedIn "https://example.com/timeline"
```"#,
            "https://example.com/timeline",
        ),
    ];
    for (source, url) in sources {
        let source = source.to_owned();
        let mut view: Option<MarkdownView> = None;
        let mut harness = Harness::builder()
            .with_size([720.0, 420.0])
            .build_ui(move |ui| {
                let view = view.get_or_insert_with(|| {
                    danmo_ui_egui::install(ui.ctx());
                    MarkdownView::new(source.clone())
                });
                view.show(ui);
            });
        harness.run_steps(4);
        harness.get_by_label_contains(url).click();
        harness.step();
        let opened = harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some((open.url.clone(), open.new_tab)),
                _ => None,
            });
        assert_eq!(opened, Some((url.to_owned(), true)), "clicking {url}");
    }
}
