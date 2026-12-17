//! CodeView case-sensitive and whole-word search options.

use danmo_code_view::{CodeView, Language};
use egui::Role;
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
fn search_options_filter_matches_and_replacements() {
    let mut view = CodeView::new("Alpha alpha alpha_beta alpha", Language::Plain);
    view.set_search("alpha");
    assert_eq!(view.search_hits(), 4);
    view.set_search_case_sensitive(true);
    assert!(view.search_case_sensitive());
    assert_eq!(view.search_hits(), 3);
    view.set_search_whole_word(true);
    assert!(view.search_whole_word());
    assert_eq!(view.search_hits(), 2);
    view.begin_edit();
    let replaced = view.replace_edit("alpha", "X", true).expect("replace all");
    assert_eq!(replaced, 2);
    assert_eq!(view.edit_buffer(), "Alpha X alpha_beta X");
    view.set_search_case_sensitive(false);
    view.set_search_whole_word(false);
    assert_eq!(view.search_hits(), 2);
}

#[test]
fn find_bar_toggles_case_and_whole_word() {
    let view = CodeView::new("Alpha alpha alpha_beta alpha", Language::Plain);
    let mut harness = harness(view);
    harness.run_steps(3);
    harness.state_mut().open_search();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::TextInput, "查找源码")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "查找源码")
        .type_text("alpha");
    harness.run_steps(3);
    assert_eq!(harness.state().search_hits(), 4);
    harness.get_by_label("区分大小写").click();
    harness.run_steps(3);
    assert!(harness.state().search_case_sensitive());
    assert_eq!(harness.state().search_hits(), 3);
    harness.get_by_label("全词匹配").click();
    harness.run_steps(3);
    assert!(harness.state().search_whole_word());
    assert_eq!(harness.state().search_hits(), 2);
    harness.get_by_label("区分大小写").click();
    harness.run_steps(3);
    assert!(!harness.state().search_case_sensitive());
    assert_eq!(harness.state().search_hits(), 3);
}
