//! Markdown footnote definitions remain visible.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn footnote_reference_and_definition_render() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 320.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new("正文引用[^note]\n\n[^note]: 脚注说明内容")
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("正文引用")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("脚注说明内容")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("[^note]")
        .next()
        .is_some());
}
