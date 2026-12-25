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
    assert!(app.search_hits() > 0);
}

fn narrow_harness() -> Harness<'static, ()> {
    let app: Rc<RefCell<Option<document_workbench::Workbench>>> = Rc::new(RefCell::new(None));
    Harness::builder()
        .with_size([720.0, 640.0])
        .build_ui(move |ui| {
            let mut guard = app.borrow_mut();
            let workbench =
                guard.get_or_insert_with(|| document_workbench::Workbench::new_headless(ui.ctx()));
            workbench.show_ui(ui);
        })
}

#[test]
fn narrow_window_opens_the_file_drawer_from_the_toggle() {
    let mut harness = narrow_harness();
    harness.run_steps(3);
    assert!(harness.query_by_label("工作区").is_none());

    harness.get_by_label("切换文件栏").click();
    harness.run_steps(20);
    assert!(harness.query_by_label("工作区").is_some());

    harness.get_by_label("切换文件栏").click();
    harness.run_steps(20);
    assert!(harness.query_by_label("工作区").is_none());

    harness.get_by_label("切换文件栏").click();
    harness.run_steps(20);
    assert!(harness.query_by_label("工作区").is_some());
}

#[test]
fn inspector_can_be_hidden_and_restored() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    // 1280px keeps the file rail, but the inspector no longer docks beside a
    // 768pt content column. The toggle still opens it as a drawer.
    assert!(harness.query_by_label("能力与写回策略").is_none());

    harness.get_by_label("切换检查器").click();
    harness.run_steps(30);
    assert!(harness.query_by_label("能力与写回策略").is_some());

    harness.key_press(Key::Escape);
    harness.run_steps(30);
    assert!(harness.query_by_label("能力与写回策略").is_none());
}

#[test]
fn sheet_tabs_switch_worksheets() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    app.borrow_mut().as_mut().expect("workbench").open_doc(5);
    harness.step();
    harness.step();
    assert_eq!(app.borrow().as_ref().unwrap().sheet_active(), 0);

    harness.get_by_label("季度数据").click();
    harness.step();
    harness.step();
    assert_eq!(app.borrow().as_ref().unwrap().sheet_active(), 1);
}

#[test]
fn pdf_search_finds_pages() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    app.borrow_mut().as_mut().expect("workbench").open_doc(3);
    harness.step();
    harness.step();

    let search = harness.get_by_role_and_label(Role::TextInput, "搜索 PDF 文本");
    search.click();
    harness.step();
    harness
        .get_by_role_and_label(Role::TextInput, "搜索 PDF 文本")
        .type_text("DANMO-UI-PDF-SEARCH-TOKEN");
    harness.step();
    harness.step();
    assert!(app.borrow().as_ref().unwrap().pdf_search_hits() > 0);
}

#[test]
fn markdown_find_next_moves_current_match() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    for _ in 0..3 {
        harness.step();
    }
    harness.get_by_role(Role::TextInput).click();
    harness.step();
    harness.get_by_role(Role::TextInput).type_text("文档");
    harness.step();
    harness.step();

    let before = app.borrow().as_ref().unwrap().markdown_search_index();
    harness.get_by_label("下一个匹配").click();
    harness.step();
    harness.step();
    let after = app.borrow().as_ref().unwrap().markdown_search_index();
    assert_ne!(before, after);
}
