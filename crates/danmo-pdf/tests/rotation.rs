//! PDF page rotation through the surface toolbar.

use danmo_pdf::PdfView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pdf");

#[test]
fn rotate_button_turns_the_page_and_repaints() {
    let mut installed = false;
    let view = PdfView::from_bytes(SAMPLE.to_vec()).expect("pdf");
    let mut harness = Harness::builder().with_size([760.0, 620.0]).build_ui_state(
        move |ui, view: &mut PdfView| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            view.show(ui);
        },
        view,
    );
    harness.run_steps(4);
    let before = harness.render().expect("render before").as_raw().clone();
    harness.get_by_label("旋转页面").click();
    harness.run_steps(4);
    assert_eq!(harness.state().rotation(), 1);
    let after = harness.render().expect("render after").as_raw().clone();
    assert_ne!(before, after, "rotated page must repaint");
    harness.get_by_label("旋转页面").click();
    harness.run_steps(4);
    assert_eq!(harness.state().rotation(), 2);
}
