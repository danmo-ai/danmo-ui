//! Mermaid xychart-beta rendering through the Markdown surface.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"```mermaid
xychart-beta
    title "季度收入"
    x-axis [一月, 二月, 三月, 四月]
    y-axis "收入" 0 --> 5000
    bar [1200, 2400, 3600, 4500]
    line "趋势" [1300, 2300, 3500, 4600]
```"#;

#[test]
fn xychart_renders_instead_of_fallback() {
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
            .query_all_by_label_contains("xychart · 坐标图布局")
            .next()
            .is_some(),
        "xychart caption is shown"
    );
    assert!(
        harness
            .query_all_by_label_contains("暂不支持该语法")
            .next()
            .is_none(),
        "xychart does not fall back to the placeholder card"
    );
    let image = harness.render().expect("render xychart");
    assert!(image.width() > 0);
    assert!(image.height() > 0);
}

#[test]
fn xychart_renders_auto_range_negative_values() {
    const NEGATIVE: &str = r#"```mermaid
xychart-beta
    line [-12, 4, 18, -3]
```"#;
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 420.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(NEGATIVE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("xychart · 坐标图布局")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("暂不支持该语法")
        .next()
        .is_none());
    let image = harness.render().expect("render negative xychart");
    assert!(image.width() > 0);
}
