//! Slider geometry: the track and its value row span the available width.

use danmo_ui_egui::{install, Slider};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn default_slider_spans_available_width() {
    let mut value = 40.0_f32;
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([560.0, 200.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            Slider::new(&mut value)
                .range(0.0, 100.0)
                .step(1.0)
                .label("采样温度")
                .show(ui);
        });
    harness.run();

    let rect = harness.get_by_role(egui::Role::Slider).rect();
    assert!(
        rect.width() >= 520.0,
        "slider should fill the 560pt row instead of stopping at 360pt, got {}",
        rect.width()
    );
}

#[test]
fn value_sits_inline_on_the_control_row() {
    let mut value = 10.0_f32;
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([560.0, 200.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            Slider::new(&mut value)
                .range(0.0, 1000.0)
                .step(1.0)
                .show(ui);
        });
    harness.run();

    let rect = harness.get_by_role(egui::Role::Slider).rect();
    assert!(
        (rect.height() - 28.0).abs() < 0.5,
        "slider row should match the 28pt input height, got {}",
        rect.height()
    );
    assert!(
        rect.width() < 530.0,
        "track should reserve room for the inline value, got {}",
        rect.width()
    );
    assert!(
        rect.width() >= 490.0,
        "track should only give up the inline value slot, got {}",
        rect.width()
    );
}
