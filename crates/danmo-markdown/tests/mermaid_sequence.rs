//! Mermaid sequence diagram rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
sequenceDiagram
  participant A as 客户端
  participant B as 服务端
  A->>B: 请求数据
  B-->>A: 返回结果
  Note over A,B: 握手完成
  loop 轮询
    A->>A: 心跳
  end
```"#;

#[test]
fn sequence_diagram_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("sequence · 时序布局")
            .next()
            .is_some(),
        "sequence caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "sequence diagrams do not fall back to the placeholder card"
    );
    let image = harness.render().expect("render sequence diagram");
    assert!(image.width() > 0);
}

#[test]
fn sequence_activations_and_autonumber_render_instead_of_fallback() {
    let source = r#"```mermaid
sequenceDiagram
  autonumber
  participant A as 客户端
  participant B as 服务端
  A->>+B: 请求数据
  B-->>-A: 返回结果
  activate B
  deactivate B
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 480.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(source)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("sequence · 时序布局")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
}
