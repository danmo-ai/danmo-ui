//! Remote image loader behaviour.

use std::sync::Arc;

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = "![远程图](https://example.com/a.png)";

#[test]
fn loader_supplies_remote_texture() {
    let loader = Arc::new(|_url: &str| {
        Some(egui::ColorImage::filled(
            [4, 4],
            egui::Color32::from_rgb(0x0a, 0x84, 0xff),
        ))
    });
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 420.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE).with_image_loader(loader.clone())
            });
            view.show(ui);
        });
    harness.run_steps(6);

    assert!(harness
        .query_all_by_label_contains("未配置加载器")
        .next()
        .is_none());
    assert!(harness
        .query_all_by_label_contains("加载失败")
        .next()
        .is_none());
}

#[test]
fn missing_loader_keeps_a_clear_fallback() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 420.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(6);

    assert!(harness
        .query_all_by_label_contains("未配置加载器")
        .next()
        .is_some());
}
