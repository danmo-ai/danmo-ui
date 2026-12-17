//! Dialog focus management.

use egui::Key;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct State {
    open: bool,
}

#[test]
fn dialog_traps_tab_focus_and_restores_it_on_close() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([720.0, 520.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            let _ = danmo_ui_egui::Button::new("背景按钮").show(ui);
            let ctx = ui.ctx().clone();
            danmo_ui_egui::Dialog::new("focus-dialog", "设置").show(&ctx, &mut state.open, |ui| {
                let _ = danmo_ui_egui::Button::new("确认").show(ui);
            });
        },
        State::default(),
    );
    harness.run_steps(2);

    harness.get_by_label("背景按钮").focus();
    harness.run_steps(2);
    assert!(harness.get_by_label("背景按钮").is_focused());

    harness.state_mut().open = true;
    harness.run_steps(3);
    assert!(
        harness.get_by_label("关闭").is_focused(),
        "opening the dialog moves focus to its close button"
    );

    for _ in 0..4 {
        harness.key_press(Key::Tab);
        harness.run_steps(2);
        assert!(!harness.get_by_label("背景按钮").is_focused());
        assert!(
            harness.get_by_label("关闭").is_focused() || harness.get_by_label("确认").is_focused(),
            "focus stays inside the dialog"
        );
    }

    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("确认").is_none());
    assert!(
        harness.get_by_label("背景按钮").is_focused(),
        "closing the dialog restores the previous focus"
    );
}
