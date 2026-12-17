//! SplitPane keyboard resizing.

use danmo_ui_egui::SplitPane;
use egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn split_pane_divider_resizes_with_keyboard() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([800.0, 600.0]).build_ui_state(
        move |ui, width: &mut f32| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            SplitPane::horizontal("keyboard-split", width).show(
                ui,
                |ui| {
                    ui.label("第一栏");
                },
                |ui| {
                    ui.label("第二栏");
                },
            );
        },
        240.0_f32,
    );
    harness.run_steps(2);

    harness.get_by_role(Role::Splitter).focus();
    harness.run_steps(2);
    assert!(harness.get_by_role(Role::Splitter).is_focused());

    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert!((*harness.state() - 264.0).abs() < 0.01);

    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::ArrowLeft);
    harness.run_steps(2);
    assert!((*harness.state() - 256.0).abs() < 0.01);

    harness.key_press(Key::Home);
    harness.run_steps(2);
    assert!((*harness.state() - 180.0).abs() < 0.01);

    harness.key_press(Key::End);
    harness.run_steps(2);
    let end_width = *harness.state();
    assert!(
        end_width > 520.0 && end_width < 553.0,
        "end moves the split to the maximum allowed width: {end_width}"
    );
}
