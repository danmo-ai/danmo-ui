//! Text input behaviour: the clear button empties the field and keeps focus.

use std::cell::RefCell;
use std::rc::Rc;

use danmo_ui_egui::TextInput;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn input_harness(initial: &str) -> (Harness<'static, ()>, Rc<RefCell<String>>) {
    let value = Rc::new(RefCell::new(initial.to_owned()));
    let handle = value.clone();
    let mut installed = false;
    let harness = Harness::builder().build_ui(move |ui| {
        if !installed {
            danmo_ui_egui::install(ui.ctx());
            installed = true;
        }
        TextInput::new(&mut handle.borrow_mut())
            .accessible_name("项目名称")
            .show(ui);
    });
    (harness, value)
}

#[test]
fn clear_button_empties_the_field_and_keeps_focus() {
    let (mut harness, value) = input_harness("danmo-work");
    harness.run();

    harness.get_by_label("清除").click();
    harness.run();

    assert_eq!(*value.borrow(), "", "the clear button empties the value");
    assert!(
        harness.ctx.memory(|memory| memory.focused().is_some()),
        "focus stays inside the field after clearing"
    );
}

#[test]
fn quiet_search_input_keeps_clear_behavior_and_accessible_name() {
    let value = Rc::new(RefCell::new("weather".to_owned()));
    let handle = value.clone();
    let mut installed = false;
    let mut harness = Harness::builder().build_ui(move |ui| {
        if !installed {
            danmo_ui_egui::install(ui.ctx());
            installed = true;
        }
        TextInput::new(&mut handle.borrow_mut())
            .accessible_name("搜索会话")
            .quiet(true)
            .show(ui);
    });
    harness.run();

    assert!(harness.query_by_label("搜索会话").is_some());
    harness.get_by_label("清除").click();
    harness.run();
    assert_eq!(*value.borrow(), "");
}

#[test]
fn clear_button_is_hidden_for_empty_values() {
    let (mut harness, _value) = input_harness("");
    harness.run();

    assert!(
        harness.query_by_label("清除").is_none(),
        "an empty field has nothing to clear"
    );
}
