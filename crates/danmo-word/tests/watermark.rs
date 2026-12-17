//! Word text watermark presets through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_and_removes_watermark() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1320.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut WordView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("水印").click();
    harness.run_steps(2);
    harness.get_by_label("草稿").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().watermark_text().as_deref(),
        Some("DRAFT")
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("水印").click();
    harness.run_steps(2);
    harness.get_by_label("移除水印").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().watermark_text(), None);
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
