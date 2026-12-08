//! Interaction tests for the workflow shell example.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness() -> (
    Harness<'static, ()>,
    Rc<RefCell<Option<workflow_shell::WorkflowShell>>>,
) {
    let app: Rc<RefCell<Option<workflow_shell::WorkflowShell>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let shell =
                guard.get_or_insert_with(|| workflow_shell::WorkflowShell::new_headless(ui.ctx()));
            shell.show_ui(ui);
        });
    (harness, app)
}

#[test]
fn composer_sends_and_streams() {
    let (mut harness, app) = harness();
    harness.run_steps(3);
    let initial = app.borrow().as_ref().unwrap().message_count();

    harness.get_by_role(Role::MultilineTextInput).focus();
    harness.run_steps(1);
    harness
        .get_by_role(Role::MultilineTextInput)
        .type_text("继续");
    harness.run_steps(3);
    harness.get_by_label("发送").click();
    harness.run_steps(3);

    {
        let shell = app.borrow();
        let shell = shell.as_ref().unwrap();
        assert_eq!(shell.message_count(), initial + 2);
        assert!(shell.draft().is_empty());
        assert!(shell.is_streaming());
    }

    harness.run_steps(200);
    assert!(!app.borrow().as_ref().unwrap().is_streaming());
}

#[test]
fn inspector_toggle_works() {
    let (mut harness, app) = harness();
    harness.run_steps(3);
    assert!(app.borrow().as_ref().unwrap().inspector_open());

    harness.get_by_label("隐藏检查器").click();
    harness.run_steps(3);
    assert!(!app.borrow().as_ref().unwrap().inspector_open());

    harness.get_by_label("打开检查器").click();
    harness.run_steps(3);
    assert!(app.borrow().as_ref().unwrap().inspector_open());
}

#[test]
fn command_palette_toggles_inspector() {
    let (mut harness, app) = harness();
    harness.run_steps(3);
    assert!(app.borrow().as_ref().unwrap().inspector_open());

    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(3);
    harness.get_by_label("切换检查器").click();
    harness.run_steps(3);

    assert!(!app.borrow().as_ref().unwrap().inspector_open());
}

#[test]
fn key_labels_are_exposed() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    for label in [
        "Danmo Work",
        "新建会话",
        "发送",
        "隐藏检查器",
        "read_file",
        "Turn #128",
    ] {
        assert!(
            harness.query_all_by_label(label).next().is_some(),
            "missing accessible label: {label}"
        );
    }
}
