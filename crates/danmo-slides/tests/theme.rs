//! Slides surface chrome follows the active design theme.

use std::cell::Cell;
use std::rc::Rc;

use danmo_slides::SlidesView;
use danmo_ui_core::Theme;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn slides_follow_theme_switches() {
    let dark = Rc::new(Cell::new(true));
    let dark_render = dark.clone();
    let mut initialized = false;
    let mut view: Option<SlidesView> = None;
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
            let view = view
                .get_or_insert_with(|| SlidesView::from_bytes(SAMPLE.to_vec()).expect("slides"));
            view.show(ui);
        });
    harness.run_steps(5);
    let dark_image = harness.render().expect("render dark slides");
    dark.set(false);
    harness.run_steps(5);
    let light_image = harness.render().expect("render light slides");
    assert_ne!(
        dark_image.as_raw(),
        light_image.as_raw(),
        "Slides surface must repaint when the theme changes"
    );
}
