//! Mermaid flowchart custom styles through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
flowchart LR
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  A[开始]:::hot --> B[处理]
  style B fill:#eef,stroke-width:2px
  linkStyle default stroke:#888
  linkStyle 0 stroke:#0a0,stroke-dasharray:5
```"#;

#[test]
fn styled_flowchart_renders_instead_of_fallback() {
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
    assert!(
        harness
            .query_all_by_label_contains("flowchart · 自动布局")
            .next()
            .is_some(),
        "styled flowchart caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "styled flowcharts do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render styled flowchart");
    assert!(image.width() > 0);
}

#[test]
fn styled_class_and_state_diagrams_render_instead_of_fallback() {
    for source in [
        r#"```mermaid
erDiagram
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  CUSTOMER ||--o{ ORDER : places
  class CUSTOMER hot
  style ORDER fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
block-beta
  columns 2
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  a["A"] b["B"]
  class a hot
  style b fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
classDiagram
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  class Service
  Service --> Repo
  cssClass Service hot
  style Repo fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
stateDiagram-v2
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  [*] --> Draft
  Draft --> Done
  class Draft hot
  style Done fill:#eef,stroke-width:2px
```"#,
    ] {
        let source = source.to_owned();
        let mut view: Option<MarkdownView> = None;
        let mut harness = Harness::builder()
            .with_size([720.0, 360.0])
            .build_ui(move |ui| {
                let view = view.get_or_insert_with(|| {
                    danmo_ui_egui::install(ui.ctx());
                    MarkdownView::new(source.clone())
                });
                view.show(ui);
            });
        harness.run_steps(4);
        assert!(
            harness
                .query_all_by_label_contains("暂不支持该语法")
                .next()
                .is_none(),
            "styled class/state diagrams do not fall back"
        );
        let image = harness.render().expect("render styled diagram");
        assert!(image.width() > 0);
    }
}

#[test]
fn additional_diagram_types_render_custom_styles() {
    let sources = [
        r#"```mermaid
pie title Pets
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 "Dogs" : 60
 "Cats" : 40
 class Dogs hot
 style Cats fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
quadrantChart
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 A: [0.3, 0.6]
 B: [0.8, 0.2]
 class A hot
 style B fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
sankey-beta
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 A,B,10
 B,C,5
 class A hot
 style B fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
gitGraph
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 commit id: "c0"
 commit id: "c1"
 class c0 hot
 style c1 fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
gantt
 dateFormat YYYY-MM-DD
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 section Build
 API :api, 2026-12-01, 3d
 Launch :milestone, m1, 2026-12-05, 0d
 class api hot
 style m1 fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
mindmap
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  root((Mindmap))
    origins[Origins]:::hot
    tools[Tools]
  style tools fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
journey
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  section Work
    Make tea: 5: Me
    Code: 4: Me
  class Code hot
  style "Make tea" fill:#eef,stroke-width:2px
```"#,
        r#"```mermaid
timeline
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  2002 : LinkedIn
  2004 : Facebook
  class LinkedIn hot
  style Facebook fill:#eef,stroke-width:2px
```"#,
    ];
    for source in sources {
        let label = source.to_owned();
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
        assert!(
            harness
                .query_all_by_label_contains("暂不支持该语法")
                .next()
                .is_none(),
            "styled diagram falls back: {label}"
        );
        let image = harness.render().expect("render styled diagram");
        assert!(image.width() > 0);
    }
}

#[test]
fn flowchart_subgraphs_and_edge_labels_render_instead_of_fallback() {
    let source = r#"```mermaid
flowchart LR
  subgraph core [Core]
    A[Load] -->|ok| B[Parse]
    B -- failed --> C[Retry]
  end
  click A "https://example.com/load"
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 320.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(source)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("flowchart · 自动布局")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
    assert!(harness
        .query_all_by_label_contains("https://example.com/load")
        .next()
        .is_some());
}
