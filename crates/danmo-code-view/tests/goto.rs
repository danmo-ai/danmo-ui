//! CodeView go-to-line bar navigation.

use danmo_code_view::{CodeView, Language};
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn sample_source() -> String {
    (0..30).map(|index| format!("line {index}\n")).collect()
}

fn harness(view: CodeView) -> Harness<'static, CodeView> {
    let mut installed = false;
    Harness::builder().with_size([720.0, 420.0]).build_ui_state(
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
fn goto_bar_jumps_to_line_and_validates_range() {
    let mut view = CodeView::new(sample_source(), Language::Plain);
    view.begin_edit();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::G);
    harness.run_steps(3);
    assert!(harness.state().goto_open());
    let input = harness.get_by_role_and_label(Role::TextInput, "跳转到行");
    input.click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "跳转到行")
        .type_text("12");
    harness.run_steps(2);
    harness.get_by_label("跳转").click();
    harness.run_steps(3);
    assert!(!harness.state().goto_open());
    assert_eq!(harness.state().edit_caret(), (11, 0));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::G);
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::TextInput, "跳转到行")
        .type_text("0");
    harness.run_steps(2);
    harness.get_by_label("跳转").click();
    harness.run_steps(3);
    assert!(harness.state().goto_open());
    assert!(harness.query_all_by_label_contains("行号").next().is_some());
    harness.get_by_label("关闭跳转").click();
    harness.run_steps(2);
    assert!(!harness.state().goto_open());
}

#[test]
fn goto_selects_line_in_preview_mode() {
    let view = CodeView::new(sample_source(), Language::Plain);
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::G);
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::TextInput, "跳转到行")
        .type_text("8");
    harness.run_steps(2);
    harness.get_by_label("跳转").click();
    harness.run_steps(3);
    assert_eq!(harness.state().selected_range(), Some((7, 7)));
    assert_eq!(harness.state().selected_text().as_deref(), Some("line 7"));
    assert!(!harness.state().goto_open());
}
