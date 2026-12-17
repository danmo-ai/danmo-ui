//! CodeView bracket matching positions.

use danmo_code_view::{CodeView, Language};
use egui::Key;
use egui_kittest::Harness;

fn harness(view: CodeView) -> Harness<'static, CodeView> {
    let mut installed = false;
    Harness::builder().with_size([640.0, 360.0]).build_ui_state(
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
fn matches_brackets_across_lines_and_nested_pairs() {
    let mut view = CodeView::new("fn main() {\n    let x = [1];\n}", Language::Rust);
    view.begin_edit();
    assert_eq!(
        view.matching_brackets(),
        Some(((2, 0), (0, 10))),
        "closing brace jumps to matching opening brace"
    );
    let mut simple = CodeView::new("()", Language::Rust);
    simple.begin_edit();
    simple.go_to_line(1);
    assert_eq!(
        simple.matching_brackets(),
        Some(((0, 0), (0, 1))),
        "opening parenthesis matches its close"
    );
    let mut unmatched = CodeView::new("a(b", Language::Plain);
    unmatched.begin_edit();
    assert_eq!(unmatched.matching_brackets(), None);
}

#[test]
fn matches_nested_brackets_around_caret() {
    let mut view = CodeView::new("( [x] )", Language::Rust);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(
        harness.state().matching_brackets(),
        Some(((0, 6), (0, 0))),
        "cursor before closing parenthesis matches outer open"
    );
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(
        harness.state().matching_brackets(),
        Some(((0, 4), (0, 2))),
        "cursor before closing bracket matches inner open"
    );
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert!(harness.state().matching_brackets().is_some());
}
