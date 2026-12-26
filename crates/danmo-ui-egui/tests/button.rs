//! Button activation, selection metadata and disabled behaviour.

use danmo_ui_core::Icon;
use danmo_ui_egui::{Button, IconButton, MenuButton};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct State {
    activations: usize,
}

#[test]
fn disabled_buttons_and_menu_triggers_do_not_activate() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([480.0, 160.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            if Button::new("禁用按钮").enabled(false).show(ui).clicked() {
                state.activations += 1;
            }
            if IconButton::new(Icon::Close, "禁用图标")
                .enabled(false)
                .show(ui)
                .clicked()
            {
                state.activations += 1;
            }
            if Button::new("加载按钮").loading(true).show(ui).clicked() {
                state.activations += 1;
            }
            if IconButton::new(Icon::Refresh, "加载图标")
                .loading(true)
                .show(ui)
                .clicked()
            {
                state.activations += 1;
            }
            if MenuButton::new("禁用菜单")
                .icon(Icon::MoreHorizontal)
                .icon_only(true)
                .enabled(false)
                .show(ui, |ui| {
                    let _ = Button::new("不应出现").show(ui);
                })
                .clicked()
            {
                state.activations += 1;
            }
        },
        State::default(),
    );
    harness.run_steps(2);

    harness.get_by_label("禁用按钮").click();
    harness.get_by_label("禁用图标").click();
    harness.get_by_label("禁用菜单").click();
    harness.get_by_label("加载按钮").click();
    harness.get_by_label("加载图标").click();
    harness.run_steps(3);

    assert_eq!(harness.state().activations, 0);
    assert!(harness.query_by_label("不应出现").is_none());
}
