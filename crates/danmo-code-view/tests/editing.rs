use danmo_code_view::{CodeView, Language};
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness(view: CodeView) -> Harness<'static, CodeView> {
    let mut installed = false;
    Harness::builder().with_size([640.0, 400.0]).build_ui_state(
        move |ui, view: &mut CodeView| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            view.show(ui);
        },
        view,
    )
}

#[test]
fn edit_mode_edits_in_place_in_the_code_view() {
    let mut view = CodeView::new("hello\nworld\n", Language::Plain);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    let input = harness.get_by_role(Role::TextInput);
    assert_eq!(input.value().as_deref(), Some("hello\nworld\n"));
    input.type_text("!");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "hello\nworld\n!");
    assert!(harness.state().is_editing());
    assert_eq!(harness.state().source(), "hello\nworld\n");
    harness.state_mut().cancel_edit();
    assert_eq!(harness.state().source(), "hello\nworld\n");
    assert!(!harness.state().is_editing());
}

#[test]
fn edit_mode_auto_indents_and_toggles_comments() {
    let mut view = CodeView::new("fn main() {", Language::Rust);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("x");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "fn main() {\n    x");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "fn main() {\n    // x");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "fn main() {\n    x");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "fn main() {\n    // x");
}

#[test]
fn edit_mode_indents_and_outdents_selected_lines() {
    let mut view = CodeView::new("a\nb\n", Language::Rust);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.key_press(Key::Tab);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "    a\n    b\n");
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "a\nb\n");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "// a\n// b\n");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "a\nb\n");
}

#[test]
fn edit_mode_handles_keys_selection_and_undo() {
    let mut view = CodeView::new("abc", Language::Plain);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("X");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "abXc");
    harness.key_press(Key::End);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("def");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "abXc\ndef");
    harness.key_press(Key::Backspace);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "abXc\nde");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "abXc\ndef");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("new");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "new");
}

#[test]
fn edit_mode_moves_duplicates_and_deletes_lines() {
    let mut view = CodeView::new("alpha\nbeta\ngamma", Language::Plain);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "alpha\ngamma\nbeta");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::D);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "alpha\ngamma\ngamma\nbeta");
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::K);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "alpha\ngamma\nbeta");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "alpha\ngamma\ngamma\nbeta");
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "alpha\ngamma\nbeta\ngamma");
}

#[test]
fn edit_mode_auto_pairs_brackets_and_quotes() {
    let mut view = CodeView::new("", Language::Rust);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.get_by_role(Role::TextInput).type_text("(");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "()");
    harness.get_by_role(Role::TextInput).type_text("x");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)");
    harness.get_by_role(Role::TextInput).type_text(")");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)");
    harness.get_by_role(Role::TextInput).type_text("\"");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)\"\"");
    harness.get_by_role(Role::TextInput).type_text("y");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)\"y\"");
    harness.get_by_role(Role::TextInput).type_text("\"");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)\"y\"");
    harness.key_press(Key::End);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("[");
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)\"y\"[]");
    harness.key_press(Key::Backspace);
    harness.run_steps(2);
    assert_eq!(harness.state().edit_buffer(), "(x)\"y\"");
}
