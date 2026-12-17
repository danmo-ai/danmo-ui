//! PDF viewer chrome follows the active design theme.

use std::cell::Cell;
use std::rc::Rc;

use danmo_pdf::PdfView;
use danmo_ui_core::Theme;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pdf");

#[test]
fn pdf_follows_theme_switches() {
    let dark = Rc::new(Cell::new(true));
    let dark_render = dark.clone();
    let mut initialized = false;
    let mut view: Option<PdfView> = None;
    let mut harness = Harness::builder()
        .with_size([820.0, 620.0])
        .build_ui(move |ui| {
            if !initialized {
                danmo_ui_egui::install(ui.ctx());
                initialized = true;
            }
            let theme = if dark_render.get() {
                Theme::dark()
            } else {
                Theme::light()
            };
            danmo_ui_egui::apply_theme(ui.ctx(), &theme);
            let view =
                view.get_or_insert_with(|| PdfView::from_bytes(SAMPLE.to_vec()).expect("pdf"));
            view.show(ui);
        });
    harness.run_steps(4);
    let dark_image = harness.render().expect("render dark pdf");
    dark.set(false);
    harness.run_steps(4);
    let light_image = harness.render().expect("render light pdf");
    assert_ne!(
        dark_image.as_raw(),
        light_image.as_raw(),
        "PDF viewer must repaint when the theme changes"
    );
}
