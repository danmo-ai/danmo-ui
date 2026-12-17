//! In-surface CodeView search bar interactions.

use danmo_code_view::{CodeView, Language};
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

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
fn shortcut_opens_search_bar_and_navigates_hits() {
    let view = CodeView::new("alpha\nbeta alpha\ngamma\n", Language::Plain);
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    assert!(harness.state().search_open());
    let input = harness.get_by_role_and_label(Role::TextInput, "查找源码");
    input.click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "查找源码")
        .type_text("alpha");
    harness.run_steps(3);
    assert_eq!(harness.state().search_hits(), 2);
    assert_eq!(harness.state().active_match(), Some((1, 2)));
    harness.get_by_label("下一个匹配").click();
    harness.run_steps(2);
    assert_eq!(harness.state().active_match(), Some((2, 2)));
    harness.get_by_label("上一个匹配").click();
    harness.run_steps(2);
    assert_eq!(harness.state().active_match(), Some((1, 2)));
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(!harness.state().search_open());
    assert_eq!(harness.state().search_hits(), 0);
}

#[test]
fn replace_in_edit_buffer_replaces_current_and_all() {
    let mut view = CodeView::new("alpha beta alpha\ngamma alpha\n", Language::Plain);
    view.begin_edit();
    view.open_search();
    let mut harness = harness(view);
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::TextInput, "查找源码")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "查找源码")
        .type_text("alpha");
    harness.run_steps(3);
    assert_eq!(harness.state().search_hits(), 3);
    harness.get_by_label("替换").click();
    harness.run_steps(2);
    assert!(harness.state().replace_open());
    harness
        .get_by_role_and_label(Role::TextInput, "替换为")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "替换为")
        .type_text("X");
    harness.run_steps(2);
    harness.get_by_label("替换当前").click();
    harness.run_steps(3);
    assert_eq!(harness.state().edit_buffer(), "X beta alpha\ngamma alpha\n");
    harness.get_by_label("全部替换").click();
    harness.run_steps(3);
    assert_eq!(harness.state().edit_buffer(), "X beta X\ngamma X\n");
    assert!(harness
        .query_all_by_label_contains("已替换 2 处")
        .next()
        .is_some());
}
