//! Character-level selection and search locate through the Markdown surface.

use std::cell::RefCell;
use std::rc::Rc;

use danmo_markdown::MarkdownView;
use egui::{Key, Modifiers, OutputCommand, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn drag_selection_is_captured_copied_and_cleared() {
    let view = Rc::new(RefCell::new(MarkdownView::new(
        "Alpha beta gamma\n\nSecond paragraph here",
    )));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 360.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(3);
    assert!(view.borrow().selected_text().is_none());

    let rect = harness.get_by_label("Alpha beta gamma").rect();
    let start = Pos2::new(rect.left() + 1.0, rect.center().y);
    let end = Pos2::new(rect.left() + rect.width() * 0.55, rect.center().y);
    harness.hover_at(start);
    harness.step();
    harness.drag_at(start);
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();

    let selected = view
        .borrow()
        .selected_text()
        .expect("selection is captured");
    assert!(
        selected.starts_with("Alpha"),
        "drag selection should start at the press point: {selected:?}"
    );
    assert!(view.borrow().has_selection());

    // Native integrations translate Cmd/Ctrl+C into `Event::Copy`.
    harness.event(egui::Event::Copy);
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
    assert_eq!(copied.as_deref(), Some(selected.as_str()));

    assert!(view.borrow_mut().copy_selection());
    harness.step();
    let copied_again = harness
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    assert_eq!(copied_again.as_deref(), Some(selected.as_str()));

    view.borrow_mut().clear_selection();
    harness.step();
    assert!(view.borrow().selected_text().is_none());
    assert!(!view.borrow().has_selection());
}

#[test]
fn drag_selection_spans_blocks() {
    let view = Rc::new(RefCell::new(MarkdownView::new(
        "First block line\n\nSecond block line",
    )));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 360.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(3);

    let first = harness.get_by_label("First block line").rect();
    let second = harness.get_by_label("Second block line").rect();
    let start = Pos2::new(first.left() + 1.0, first.center().y);
    let end = Pos2::new(second.left() + second.width() * 0.5, second.center().y);
    harness.hover_at(start);
    harness.step();
    harness.drag_at(start);
    harness.step();
    harness.hover_at(Pos2::new(start.x, first.bottom() + 4.0));
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();

    let selected = view
        .borrow()
        .selected_text()
        .expect("cross-block selection is captured");
    assert!(
        selected.contains("block line") && selected.contains("Second"),
        "selection should cover both blocks: {selected:?}"
    );
}

#[test]
fn double_click_selects_word_and_shift_arrow_extends() {
    let view = Rc::new(RefCell::new(MarkdownView::new("Alpha beta gamma")));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 240.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(3);
    let rect = harness.get_by_label("Alpha beta gamma").rect();
    let pos = Pos2::new(rect.left() + 1.0, rect.center().y);
    harness.hover_at(pos);
    harness.step();
    for _ in 0..2 {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
    }
    harness.step();
    harness.step();
    let word = view
        .borrow()
        .selected_text()
        .expect("double click selects a word");
    assert!(
        word.contains("Alpha"),
        "double click should select the word under the pointer: {word:?}"
    );

    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    harness.step();
    let extended = view
        .borrow()
        .selected_text()
        .expect("shift+arrow keeps a selection");
    assert!(
        extended.starts_with(&word) && extended.chars().count() > word.chars().count(),
        "shift+right should extend the selection: {word:?} -> {extended:?}"
    );
}

#[test]
fn search_moves_current_match_highlight() {
    let mut view = MarkdownView::new("alpha one\n\nalpha two\n\ntail paragraph");
    view.set_search("alpha");
    let view = Rc::new(RefCell::new(view));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 420.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(4);
    assert_eq!(view.borrow().search_hits(), 2);
    assert_eq!(view.borrow().search_index(), 0);
    let first = harness.render().expect("render first match");

    view.borrow_mut().search_next();
    assert_eq!(view.borrow().search_index(), 1);
    harness.run_steps(4);
    let second = harness.render().expect("render second match");
    assert_ne!(
        first.as_raw(),
        second.as_raw(),
        "moving to the next match must repaint the current highlight"
    );
}

#[test]
fn independent_insertion_point_and_anchor_focus_state() {
    let view = Rc::new(RefCell::new(MarkdownView::new(
        "Alpha beta gamma

Second block",
    )));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 360.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(3);
    assert!(view.borrow().insertion_point().is_none());
    assert!(view.borrow().selection_state().is_none());

    let rect = harness.get_by_label("Alpha beta gamma").rect();
    let start = Pos2::new(rect.left() + 1.0, rect.center().y);
    let end = Pos2::new(rect.left() + rect.width() * 0.5, rect.center().y);
    harness.hover_at(start);
    harness.step();
    harness.drag_at(start);
    harness.step();
    harness.drop_at(start);
    harness.step();
    harness.step();

    let point = view
        .borrow()
        .insertion_point()
        .expect("a click places the insertion point");
    assert_eq!(point.block, 0);
    assert_eq!(point.offset, 0);
    assert!(
        view.borrow().selection_state().is_none(),
        "a collapsed click is not a selection range"
    );

    harness.drag_at(start);
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();
    let selection = view
        .borrow()
        .selection_state()
        .expect("drag exposes anchor/focus state");
    assert!(!selection.is_collapsed());
    let (start_pos, end_pos) = selection.ordered();
    assert_eq!(start_pos.block, 0);
    assert_eq!(start_pos.offset, 0);
    assert!(end_pos.offset > 0);
    assert_eq!(
        view.borrow().insertion_point(),
        Some(selection.focus),
        "the moving focus is also the insertion point"
    );

    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.step();
    let extended = view
        .borrow()
        .selection_state()
        .expect("keyboard extension keeps anchor/focus state");
    assert_eq!(extended.anchor, selection.anchor);
    assert!(extended.focus < selection.focus);
    assert_eq!(view.borrow().insertion_point(), Some(extended.focus));

    view.borrow_mut().clear_selection();
    harness.step();
    assert!(view.borrow().insertion_point().is_none());
    assert!(view.borrow().selection_state().is_none());
}

#[test]
fn keyboard_select_all_copy_and_escape_clear_selection() {
    let view = Rc::new(RefCell::new(MarkdownView::new(
        "Alpha beta

Second block",
    )));
    let render_view = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 360.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            render_view.borrow_mut().show(ui);
        });
    harness.run_steps(3);
    let rect = harness.get_by_label("Alpha beta").rect();
    let pos = Pos2::new(rect.left() + 1.0, rect.center().y);
    harness.hover_at(pos);
    harness.step();
    harness.drag_at(pos);
    harness.step();
    harness.drop_at(pos);
    harness.step();
    harness.step();
    assert!(view.borrow().insertion_point().is_some());

    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    let selection = view
        .borrow()
        .selection_state()
        .expect("select all spans the rendered blocks");
    assert_eq!(selection.anchor.block, 0);
    assert_eq!(selection.anchor.offset, 0);
    assert_eq!(selection.focus.block, 1);
    let text = view.borrow().selected_text().expect("selected text");
    assert!(text.contains("Alpha beta") && text.contains("Second block"));

    harness.event(egui::Event::Key {
        key: Key::C,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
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
    assert_eq!(copied.as_deref(), Some(text.as_str()));

    harness.key_press(Key::Escape);
    harness.step();
    assert!(view.borrow().selection_state().is_none());
    assert!(view.borrow().insertion_point().is_none());
}
