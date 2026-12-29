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

#[test]
fn dialog_exit_transition_finishes_before_focus_returns() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut State| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                let _ = danmo_ui_egui::Button::new("背景按钮").show(ui);
                let ctx = ui.ctx().clone();
                danmo_ui_egui::Dialog::new("exit-dialog", "设置").show(
                    &ctx,
                    &mut state.open,
                    |ui| {
                        let _ = danmo_ui_egui::Button::new("确认").show(ui);
                    },
                );
            },
            State { open: true },
        );
    harness.run_steps(20);
    assert!(harness.query_by_label("确认").is_some());

    harness.key_press(Key::Escape);
    harness.step();
    assert!(
        harness.query_by_label("确认").is_some(),
        "the dialog remains visible during its exit transition"
    );
    harness.run_steps(20);
    assert!(harness.query_by_label("确认").is_none());
}

#[test]
fn dialog_exit_transition_blocks_repeat_activation() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut DialogExitState| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                let ctx = ui.ctx().clone();
                danmo_ui_egui::Dialog::new("exit-block", "设置").show(
                    &ctx,
                    &mut state.open,
                    |ui| {
                        if danmo_ui_egui::Button::new("确认").show(ui).clicked() {
                            state.activations += 1;
                        }
                    },
                );
            },
            DialogExitState {
                open: true,
                activations: 0,
            },
        );
    harness.run_steps(20);
    harness.key_press(Key::Escape);
    harness.step();
    assert!(
        harness.query_by_label("确认").is_some(),
        "the dialog remains visible during its exit transition"
    );
    harness.get_by_label("确认").click();
    harness.run_steps(2);
    assert_eq!(harness.state().activations, 0);
}

#[derive(Default)]
struct DialogExitState {
    open: bool,
    activations: usize,
}

#[test]
fn dialog_reduce_motion_skips_exit_transition() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut State| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                danmo_ui_egui::set_reduce_motion(ui.ctx(), true);
                let ctx = ui.ctx().clone();
                danmo_ui_egui::Dialog::new("reduced-dialog", "设置").show(
                    &ctx,
                    &mut state.open,
                    |ui| {
                        let _ = danmo_ui_egui::Button::new("确认").show(ui);
                    },
                );
            },
            State { open: true },
        );
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(harness.query_by_label("确认").is_none());
}
