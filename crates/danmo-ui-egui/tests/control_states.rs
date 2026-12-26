//! Cross-widget disabled and loading-state behaviour.

use danmo_ui_egui::{Button, Checkbox, IconButton, Segmented, Select, Slider, Switch};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct State {
    checked: bool,
    switched: bool,
    slider: f32,
    selected: usize,
    activations: usize,
}

#[test]
fn disabled_form_controls_do_not_change_or_activate() {
    let mut installed = false;
    let options = [(0usize, "甲"), (1usize, "乙")];
    let mut harness = Harness::builder().with_size([640.0, 360.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            Checkbox::new(&mut state.checked, "禁用复选")
                .enabled(false)
                .show(ui);
            Switch::new(&mut state.switched, "禁用开关")
                .enabled(false)
                .show(ui);
            Slider::new(&mut state.slider)
                .label("禁用滑块")
                .enabled(false)
                .show(ui);
            Select::new("disabled-select", &mut state.selected, &options)
                .label("禁用选择器")
                .enabled(false)
                .show(ui);
            Segmented::new("disabled-segmented", &mut state.selected, &options)
                .enabled(false)
                .show(ui);
            if Button::new("加载提交").loading(true).show(ui).clicked() {
                state.activations += 1;
            }
            if IconButton::new(danmo_ui_core::Icon::Refresh, "加载刷新")
                .loading(true)
                .show(ui)
                .clicked()
            {
                state.activations += 1;
            }
        },
        State::default(),
    );
    harness.run_steps(2);

    for label in [
        "禁用复选",
        "禁用开关",
        "禁用滑块: 0.00",
        "甲",
        "乙",
        "加载提交",
        "加载刷新",
    ] {
        if harness.query_by_label(label).is_some() {
            harness.get_by_label(label).click();
            harness.run_steps(2);
        }
    }

    let state = harness.state();
    assert!(!state.checked);
    assert!(!state.switched);
    assert_eq!(state.slider, 0.0);
    assert_eq!(state.selected, 0);
    assert_eq!(state.activations, 0);
}
