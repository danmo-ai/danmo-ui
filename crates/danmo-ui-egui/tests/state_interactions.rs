//! Disabled state and overlay exit interaction regressions.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct DisabledRowsState {
    activations: usize,
}

#[test]
fn disabled_menu_items_and_list_rows_do_not_click() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([480.0, 240.0]).build_ui_state(
        move |ui, state: &mut DisabledRowsState| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            if danmo_ui_egui::menu_item(ui, "禁用菜单项", None, None, false).clicked() {
                state.activations += 1;
            }
            ui.add_enabled_ui(false, |ui| {
                if danmo_ui_egui::menu_item(ui, "父级禁用菜单项", None, None, true).clicked()
                {
                    state.activations += 1;
                }
            });
            if danmo_ui_egui::ListRow::new("禁用列表行")
                .enabled(false)
                .show(ui)
                .clicked()
            {
                state.activations += 1;
            }
            ui.add_enabled_ui(false, |ui| {
                if danmo_ui_egui::ListRow::new("父级禁用列表行")
                    .show(ui)
                    .clicked()
                {
                    state.activations += 1;
                }
            });
        },
        DisabledRowsState::default(),
    );
    harness.run_steps(2);

    for label in [
        "禁用菜单项",
        "父级禁用菜单项",
        "禁用列表行",
        "父级禁用列表行",
    ] {
        harness.get_by_label(label).click();
        harness.run_steps(2);
    }

    assert_eq!(harness.state().activations, 0);
}

#[derive(Default)]
struct DrawerState {
    open: bool,
    activations: usize,
}

#[test]
fn drawer_content_does_not_click_while_exiting() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut DrawerState| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                danmo_ui_egui::Drawer::right("exit-interactions", &mut state.open).show(
                    ui.ctx(),
                    |ui| {
                        if danmo_ui_egui::Button::new("退场按钮").show(ui).clicked() {
                            state.activations += 1;
                        }
                    },
                );
            },
            DrawerState {
                open: true,
                activations: 0,
            },
        );
    harness.run_steps(40);

    harness.state_mut().open = false;
    harness.step();
    assert!(
        harness.query_by_label("退场按钮").is_some(),
        "the drawer is still visible during its exit animation"
    );

    harness.get_by_label("退场按钮").click();
    harness.run_steps(2);
    assert_eq!(harness.state().activations, 0);
}
