//! Interaction tests for the document workbench.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness() -> (
    Harness<'static, ()>,
    Rc<RefCell<Option<document_workbench::Workbench>>>,
) {
    let app: Rc<RefCell<Option<document_workbench::Workbench>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let workbench =
                guard.get_or_insert_with(|| document_workbench::Workbench::new_headless(ui.ctx()));
            workbench.show_ui(ui);
        });
    (harness, app)
}

fn active(app: &Rc<RefCell<Option<document_workbench::Workbench>>>) -> usize {
    app.borrow().as_ref().expect("workbench").active_doc()
}

#[test]
fn command_palette_opens_documents() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    assert_eq!(active(&app), 0);

    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.step();
    harness.step();
    let nodes = harness.get_all_by_role(Role::TextInput);
    nodes.last().expect("palette search").type_text("runtime");
    harness.step();
    harness.step();
    harness.get_by_label("打开：runtime.rs").click();
    harness.step();
    harness.step();
    assert_eq!(active(&app), 1);
}

#[test]
fn search_reports_hits() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    harness.get_by_role(Role::TextInput).click();
    harness.step();
    harness.step();
    harness.get_by_role(Role::TextInput).type_text("模型");
    harness.step();
    harness.step();
    let guard = app.borrow();
    let app = guard.as_ref().unwrap();
    println!("query={:?} hits={}", app.search_query(), app.search_hits());
    assert!(app.search_hits() > 0);
}
