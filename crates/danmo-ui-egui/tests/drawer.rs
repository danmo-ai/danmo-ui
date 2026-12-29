//! Drawer focus trap and focus restoration.

use egui::Key;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct State {
    open: bool,
}

#[test]
fn drawer_traps_tab_focus_and_restores_it_on_close() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([720.0, 520.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            let _ = danmo_ui_egui::Button::new("背景按钮").show(ui);
            let _ = danmo_ui_egui::Button::new("打开抽屉").show(ui);
            danmo_ui_egui::Drawer::right("focus-trap", &mut state.open)
                .title("设置")
                .show(ui.ctx(), |ui| {
                    let _ = danmo_ui_egui::Button::new("抽屉内按钮").show(ui);
                });
        },
        State::default(),
    );
    harness.run_steps(2);

    harness.get_by_label("背景按钮").focus();
    harness.run_steps(2);
    assert!(harness.get_by_label("背景按钮").is_focused());

    harness.state_mut().open = true;
    harness.run_steps(2);
    assert!(
        harness.get_by_label("关闭抽屉").is_focused(),
        "opening the drawer moves focus into it"
    );

    for _ in 0..6 {
        harness.key_press(Key::Tab);
        harness.run_steps(2);
        assert!(
            !harness.get_by_label("背景按钮").is_focused(),
            "tab must not escape to background controls"
        );
        assert!(
            !harness.get_by_label("打开抽屉").is_focused(),
            "tab must not escape to background buttons"
        );
        assert!(
            harness.get_by_label("关闭抽屉").is_focused()
                || harness.get_by_label("抽屉内按钮").is_focused(),
            "focus stays on a drawer control"
        );
    }

    harness.key_press(Key::Escape);
    harness.run_steps(40);
    assert!(harness.query_by_label("抽屉内按钮").is_none());
    assert!(
        harness.get_by_label("背景按钮").is_focused(),
        "closing the drawer returns focus to the previous control"
    );
}

#[test]
fn drawer_default_spring_exits_before_content_leaves() {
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
                danmo_ui_egui::Drawer::right("default-spring", &mut state.open)
                    .title("设置")
                    .show(ui.ctx(), |ui| {
                        let _ = danmo_ui_egui::Button::new("抽屉内按钮").show(ui);
                    });
            },
            State { open: true },
        );
    harness.run_steps(30);
    assert!(harness.query_by_label("抽屉内按钮").is_some());
    harness.key_press(Key::Escape);
    harness.step();
    assert!(
        harness.query_by_label("抽屉内按钮").is_some(),
        "the default SNAPPY drawer stays visible during its exit"
    );
    harness.run_steps(40);
    assert!(harness.query_by_label("抽屉内按钮").is_none());
}

#[test]
fn drawer_reduce_motion_skips_exit_transition() {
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
                danmo_ui_egui::Drawer::right("reduced-drawer", &mut state.open)
                    .title("设置")
                    .show(ui.ctx(), |ui| {
                        let _ = danmo_ui_egui::Button::new("抽屉内按钮").show(ui);
                    });
            },
            State { open: true },
        );
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(harness.query_by_label("抽屉内按钮").is_none());
}
