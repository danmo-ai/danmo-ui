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
    chosen: Option<String>,
}

#[test]
fn palette_traps_focus_and_restores_it_on_close() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("open", "打开文件"));
    registry.register(Command::new("save", "保存文件"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
        chosen: None,
    };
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
                let _ = Button::new("背景按钮").show(ui);
                let ctx = ui.ctx().clone();
                if let Some(chosen) =
                    CommandPalette::new(&mut state.palette).show(&ctx, &state.registry)
                {
                    state.chosen = Some(chosen.as_str().to_owned());
                }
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
    harness.step();
    assert!(
        harness.query_by_role(Role::TextInput).is_some(),
        "the palette remains visible during its exit transition"
    );
    harness.run_steps(20);
    assert!(!harness.state().palette.is_open());
    assert!(
        harness.query_by_role(Role::TextInput).is_none(),
        "the palette leaves after the exit transition"
    );
    assert!(
        harness.get_by_label("背景按钮").is_focused(),
        "closing the palette restores the previous focus"
    );
}

#[test]
fn palette_home_end_move_the_highlight_and_enter_runs_it() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("open", "打开文件"));
    registry.register(Command::new("save", "保存文件"));
    registry.register(Command::new("close", "关闭文件"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
        chosen: None,
    };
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
                let ctx = ui.ctx().clone();
                if let Some(chosen) =
                    CommandPalette::new(&mut state.palette).show(&ctx, &state.registry)
                {
                    state.chosen = Some(chosen.as_str().to_owned());
                }
            },
            state,
        );
    harness.run_steps(2);
    harness.state_mut().palette.open();
    harness.run_steps(3);
    assert!(harness.get_by_role(Role::TextInput).is_focused());

    harness.key_press(Key::End);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    assert_eq!(harness.state().chosen.as_deref(), Some("close"));
    assert!(!harness.state().palette.is_open());
    harness.run_steps(20);
    assert!(harness.query_by_role(Role::TextInput).is_none());

    harness.state_mut().chosen = None;
    harness.state_mut().palette.open();
    harness.run_steps(3);
    harness.key_press(Key::End);
    harness.run_steps(2);
    harness.key_press(Key::Home);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    assert_eq!(harness.state().chosen.as_deref(), Some("open"));
}

#[test]
fn palette_reduce_motion_skips_exit_transition() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("open", "打开文件"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
        chosen: None,
    };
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
                let _ = CommandPalette::new(&mut state.palette).show(&ctx, &state.registry);
            },
            state,
        );
    harness.state_mut().palette.open();
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(harness.query_by_role(Role::TextInput).is_none());
}

#[test]
fn palette_keeps_focus_moved_by_the_chosen_command() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("focus", "聚焦搜索"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
        chosen: None,
    };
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
                let background = Button::new("背景按钮").show(ui);
                let target = Button::new("命令目标").show(ui);
                let ctx = ui.ctx().clone();
                if let Some(chosen) =
                    CommandPalette::new(&mut state.palette).show(&ctx, &state.registry)
                {
                    state.chosen = Some(chosen.as_str().to_owned());
                    target.request_focus();
                }
                let _ = background;
            },
            state,
        );
    harness.run_steps(2);
    harness.get_by_label("背景按钮").focus();
    harness.run_steps(2);
    harness.state_mut().palette.open();
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(20);
    assert_eq!(harness.state().chosen.as_deref(), Some("focus"));
    assert!(
        harness.get_by_label("命令目标").is_focused(),
        "a command that moves focus keeps that focus after the palette exits"
    );
    assert!(!harness.get_by_label("背景按钮").is_focused());
}

#[test]
fn palette_keyboard_selection_survives_a_resting_pointer() {
    let mut registry = CommandRegistry::default();
    registry.register(Command::new("open", "打开文件"));
    registry.register(Command::new("save", "保存文件"));
    registry.register(Command::new("close", "关闭文件"));
    let state = State {
        palette: CommandPaletteState::new(),
        registry,
        chosen: None,
    };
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
                let ctx = ui.ctx().clone();
                if let Some(chosen) =
                    CommandPalette::new(&mut state.palette).show(&ctx, &state.registry)
                {
                    state.chosen = Some(chosen.as_str().to_owned());
                }
            },
            state,
        );
    harness.run_steps(2);
    harness.state_mut().palette.open();
    harness.run_steps(3);
    harness.get_by_label("打开文件").hover();
    harness.run_steps(2);
    harness.key_press(Key::End);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    assert_eq!(
        harness.state().chosen.as_deref(),
        Some("close"),
        "End still selects the last command while the pointer rests on another row"
    );
}
