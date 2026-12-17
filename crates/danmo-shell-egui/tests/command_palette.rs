//! Command palette focus entry and restoration.

use danmo_shell_egui::{CommandPalette, CommandPaletteState};
use danmo_ui_core::{Command, CommandRegistry};
use danmo_ui_egui::Button;
use egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

struct State {
    palette: CommandPaletteState,
    registry: CommandRegistry,
}

#[test]
fn palette_traps_focus_and_restores_it_on_close() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("open", "打开文件"));
    registry.register(Command::new("save", "保存文件"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
    };
    let mut installed = false;
    let mut harness = Harness::builder().with_size([720.0, 520.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            let _ = Button::new("背景按钮").show(ui);
            let ctx = ui.ctx().clone();
            let chosen = CommandPalette::new(&mut state.palette).show(&ctx, &state.registry);
            let _ = chosen;
        },
        state,
    );
    harness.run_steps(2);

    harness.get_by_label("背景按钮").focus();
    harness.run_steps(2);
    assert!(harness.get_by_label("背景按钮").is_focused());

    harness.state_mut().palette.open();
    harness.run_steps(3);
    let search = harness.get_by_role(Role::TextInput);
    assert!(search.is_focused(), "opening focuses the command search");

    for _ in 0..4 {
        harness.key_press(Key::Tab);
        harness.run_steps(2);
        assert!(
            !harness.get_by_label("背景按钮").is_focused(),
            "tab stays inside the palette modal"
        );
    }

    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert!(!harness.state().palette.is_open());
    assert!(
        harness.get_by_label("背景按钮").is_focused(),
        "closing the palette restores the previous focus"
    );
}
