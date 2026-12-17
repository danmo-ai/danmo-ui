//! Sheet surface chrome follows the active design theme.

use std::cell::Cell;
use std::rc::Rc;

use danmo_sheet::SheetView;
use danmo_ui_core::Theme;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn sheet_follows_theme_switches() {
    let dark = Rc::new(Cell::new(true));
    let dark_render = dark.clone();
    let mut initialized = false;
    let mut view: Option<SheetView> = None;
    let mut harness = Harness::builder()
        .with_size([900.0, 620.0])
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
                view.get_or_insert_with(|| SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet"));
            view.show(ui);
        });
    harness.run_steps(4);
    let dark_image = harness.render().expect("render dark sheet");
    dark.set(false);
    harness.run_steps(4);
    let light_image = harness.render().expect("render light sheet");
    assert_ne!(
        dark_image.as_raw(),
        light_image.as_raw(),
        "Sheet surface must repaint when the theme changes"
    );
}
