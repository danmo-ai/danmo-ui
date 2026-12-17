//! Markdown selection actions in the workbench toolbar.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, OutputCommand, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn markdown_selection_toolbar_copies_and_clears() {
    let app: Rc<RefCell<Option<document_workbench::Workbench>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let workbench =
                guard.get_or_insert_with(|| document_workbench::Workbench::new_headless(ui.ctx()));
            workbench.show_ui(ui);
        });
    harness.run_steps(3);

    let rect = harness.get_by_label("danmo-work UI 层重构").rect();
    let start = Pos2::new(rect.left() + 1.0, rect.center().y);
    let end = Pos2::new(rect.left() + rect.width() * 0.5, rect.center().y);
    harness.hover_at(start);
    harness.step();
    harness.drag_at(start);
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();

    assert!(
        harness
            .query_all_by_label_contains("复制选区")
            .next()
            .is_some(),
        "selection actions appear once text is selected"
    );
    harness.get_by_label("复制选区").click();
    harness.step();
    let copied =
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
    assert!(
        copied.as_deref().is_some_and(|text| text.contains("danmo")),
        "copy selection writes the selected text to the clipboard: {copied:?}"
    );

    harness.get_by_label("清除选区").click();
    harness.step();
    harness.step();
    assert!(
        harness
            .query_all_by_label_contains("复制选区")
            .next()
            .is_none(),
        "clearing the selection removes the toolbar actions"
    );
}

#[test]
fn markdown_selection_toolbar_is_keyboard_accessible() {
    let app: Rc<RefCell<Option<document_workbench::Workbench>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let workbench =
                guard.get_or_insert_with(|| document_workbench::Workbench::new_headless(ui.ctx()));
            workbench.show_ui(ui);
        });
    harness.run_steps(3);

    let rect = harness.get_by_label("danmo-work UI 层重构").rect();
    let start = Pos2::new(rect.left() + 1.0, rect.center().y);
    let end = Pos2::new(rect.left() + rect.width() * 0.5, rect.center().y);
    harness.hover_at(start);
    harness.step();
    harness.drag_at(start);
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();

    // The toolbar actions are real buttons: focus them and activate from the keyboard.
    harness.get_by_label("复制选区").focus();
    harness.step();
    assert!(harness.get_by_label("复制选区").is_focused());
    harness.key_down(Key::Enter);
    harness.step();
    let copied =
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            });
    assert!(
        copied.as_deref().is_some_and(|text| text.contains("danmo")),
        "Enter on the focused copy action copies the selection: {copied:?}"
    );

    harness.key_up(Key::Enter);
    harness.step();
    harness.get_by_label("清除选区").focus();
    harness.step();
    assert!(harness.get_by_label("清除选区").is_focused());
    harness.key_down(Key::Space);
    harness.step();
    harness.key_up(Key::Space);
    harness.step();
    harness.step();
    assert!(
        harness
            .query_all_by_label_contains("复制选区")
            .next()
            .is_none(),
        "Space on the focused clear action removes the selection"
    );
}
