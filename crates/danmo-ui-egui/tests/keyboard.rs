//! Keyboard navigation for composite controls.

use std::cell::RefCell;
use std::rc::Rc;

use danmo_ui_egui::{
    install, menu_button, menu_item, PillTabs, SectionTabs, Segmented, Select, TabItem, Table,
    TableColumn, Tabs, TreeItem, TreeState,
};
use egui::Key;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn tab(label: &str) -> TabItem<'_> {
    TabItem::new(label)
}

#[test]
fn tabs_arrow_home_end_navigate_and_focus() {
    let selected = Rc::new(RefCell::new(0usize));
    let state = selected.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            let items = [tab("一"), tab("二"), tab("三")];
            let mut current = state.borrow_mut();
            Tabs::new("kbd-tabs", &mut current, &items).show(ui);
        });
    harness.run_steps(2);
    harness.get_by_label("一").click();
    harness.step();
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*selected.borrow(), 1, "ArrowRight selects the next tab");
    harness.key_press(Key::End);
    harness.run_steps(2);
    assert_eq!(*selected.borrow(), 2, "End selects the last tab");
    harness.key_press(Key::Home);
    harness.run_steps(2);
    assert_eq!(*selected.borrow(), 0, "Home selects the first tab");
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(*selected.borrow(), 2, "ArrowLeft wraps backwards");
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*selected.borrow(), 0, "ArrowRight wraps around");
}

#[test]
fn pill_and_section_tabs_support_arrow_keys() {
    let pill = Rc::new(RefCell::new(0usize));
    let section = Rc::new(RefCell::new(0usize));
    let pill_state = pill.clone();
    let section_state = section.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            let items = [tab("Alpha"), tab("Beta")];
            let mut current = pill_state.borrow_mut();
            PillTabs::new("kbd-pill", &mut current, &items).show(ui);
            let items = [tab("SecA"), tab("SecB")];
            let mut current = section_state.borrow_mut();
            SectionTabs::new("kbd-section", &mut current, &items).show(ui);
        });
    harness.run_steps(2);
    harness.get_by_label("Alpha").click();
    harness.step();
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*pill.borrow(), 1);
    harness.get_by_label("SecA").click();
    harness.step();
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*section.borrow(), 1);
}

#[test]
fn segmented_supports_arrow_keys() {
    for quiet in [false, true] {
        let selected = Rc::new(RefCell::new(0usize));
        let state = selected.clone();
        let mut harness = Harness::builder()
            .with_step_dt(1.0 / 60.0)
            .build_ui(move |ui| {
                install(ui.ctx());
                let options = [(0usize, "日"), (1, "周"), (2, "月")];
                let mut current = state.borrow_mut();
                Segmented::new("kbd-segmented", &mut *current, &options)
                    .quiet(quiet)
                    .show(ui);
            });
        harness.run_steps(2);
        harness.get_by_label("日").click();
        harness.step();
        harness.key_press(Key::ArrowRight);
        harness.run_steps(2);
        assert_eq!(*selected.borrow(), 1);
        harness.key_press(Key::End);
        harness.run_steps(2);
        assert_eq!(*selected.borrow(), 2);
    }
}

#[test]
fn menu_opens_with_keyboard_focus_and_home_end() {
    let chosen = Rc::new(RefCell::new(None::<&'static str>));
    let state = chosen.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_size([360.0, 280.0])
        .build_ui(move |ui| {
            install(ui.ctx());
            menu_button(ui, "操作", |ui| {
                if menu_item(ui, "第一项", None, None, true).clicked() {
                    *state.borrow_mut() = Some("第一项");
                }
                if menu_item(ui, "禁用项", None, None, false).clicked() {
                    *state.borrow_mut() = Some("禁用项");
                }
                if menu_item(ui, "第二项", None, None, true).clicked() {
                    *state.borrow_mut() = Some("第二项");
                }
                if menu_item(ui, "第三项", None, None, true).clicked() {
                    *state.borrow_mut() = Some("第三项");
                }
            });
        });
    harness.run_steps(2);
    harness.get_by_label("操作").click();
    harness.run_steps(3);
    assert!(
        harness.get_by_label("第一项").is_focused(),
        "opening the menu focuses the first enabled row"
    );
    harness.key_press(Key::End);
    harness.run_steps(2);
    assert!(
        harness.get_by_label("第三项").is_focused(),
        "End moves to the last enabled row"
    );
    harness.key_press(Key::Home);
    harness.run_steps(2);
    assert!(
        harness.get_by_label("第一项").is_focused(),
        "Home moves to the first enabled row"
    );
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    assert!(
        harness.get_by_label("第二项").is_focused(),
        "ArrowDown skips the disabled row"
    );
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(*chosen.borrow(), Some("第二项"));
    assert!(
        harness.query_by_label("第二项").is_none(),
        "activation closes the menu"
    );
    assert!(
        harness.get_by_label("操作").is_focused(),
        "closing the menu restores the trigger"
    );
    harness.key_press(Key::Escape);
    harness.run_steps(2);
}

#[test]
fn menu_inside_scroll_area_keeps_keyboard_navigation() {
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_size([360.0, 280.0])
        .build_ui(|ui| {
            install(ui.ctx());
            menu_button(ui, "主题", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(120.0)
                    .show(ui, |ui| {
                        menu_item(ui, "浅色", None, None, true);
                        menu_item(ui, "深色", None, None, true);
                        menu_item(ui, "系统", None, None, true);
                    });
            });
        });
    harness.run_steps(2);
    harness.get_by_label("主题").click();
    harness.run_steps(3);
    assert!(
        harness.get_by_label("浅色").is_focused(),
        "opening a scrolled menu focuses the first row"
    );
    harness.key_press(Key::End);
    harness.run_steps(2);
    assert!(
        harness.get_by_label("系统").is_focused(),
        "End reaches the last row inside the scroll area"
    );
}

#[test]
fn select_opens_with_keyboard_and_chooses_with_arrows() {
    let value = Rc::new(RefCell::new(String::from("A")));
    let state = value.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_size([360.0, 320.0])
        .build_ui(move |ui| {
            install(ui.ctx());
            let options = [
                (String::from("A"), "选项 A"),
                (String::from("B"), "选项 B"),
                (String::from("C"), "选项 C"),
            ];
            let mut current = state.borrow_mut();
            Select::new("kbd-select", &mut *current, &options)
                .label("模式")
                .show(ui);
        });
    harness.run_steps(2);
    harness.get_by_role(egui::Role::ComboBox).click();
    harness.run_steps(2);
    assert!(harness.query_by_label("选项 B").is_some(), "popup opens");
    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(*value.borrow(), "B", "keyboard selects the next option");
    assert!(
        harness.query_by_label("选项 B").is_none(),
        "activation closes the popup"
    );
    // Focus returns to the trigger: Enter reopens, Escape closes again.
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    assert!(
        harness.query_by_label("选项 C").is_some(),
        "Enter on the refocused trigger reopens the popup"
    );
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(
        harness.query_by_label("选项 C").is_none(),
        "Escape closes the popup"
    );
}

#[test]
fn select_focused_option_does_not_scroll_every_frame() {
    let selected = String::from("选项 29");
    let state = selected.clone();
    let options: Vec<(String, String)> = (0..30)
        .map(|index| {
            let label = format!("选项 {index}");
            (label.clone(), label)
        })
        .collect();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_size([360.0, 320.0])
        .build_ui(move |ui| {
            install(ui.ctx());
            let options: Vec<(String, &str)> = options
                .iter()
                .map(|(value, label)| (value.clone(), label.as_str()))
                .collect();
            Select::new("stable-select", &mut state.clone(), &options)
                .label("模式")
                .show(ui);
        });
    harness.run_steps(2);
    harness.get_by_role(egui::Role::ComboBox).click();
    harness.run_steps(30);
    let settled = harness.get_by_label("选项 29").rect();
    for _ in 0..12 {
        harness.step();
        assert_eq!(harness.get_by_label("选项 29").rect(), settled);
    }
    assert_eq!(
        settled.top(),
        237.0,
        "the last option rests at the list boundary"
    );
}

#[test]
fn tree_supports_arrow_selection_and_expand_collapse() {
    let selected = Rc::new(RefCell::new(Some(String::from("a"))));
    let tree = Rc::new(RefCell::new(TreeState::new()));
    let selected_state = selected.clone();
    let tree_state = tree.clone();
    let mut harness = Harness::builder()
        .with_size([320.0, 260.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            let items = [
                TreeItem::new("a", "A").child(TreeItem::new("a1", "A1")),
                TreeItem::new("b", "B"),
            ];
            let mut selection = selected_state.borrow_mut();
            tree_state.borrow_mut().show(ui, &items, &mut selection);
        });
    harness.run_steps(2);
    harness.get_by_label("A").click();
    harness.run_steps(2);
    assert_eq!(selected.borrow().as_deref(), Some("a"));
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert!(tree.borrow().is_expanded("a"), "ArrowRight expands a node");
    assert!(harness.query_by_label("A1").is_some(), "child row appears");
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert_eq!(
        selected.borrow().as_deref(),
        Some("a1"),
        "ArrowDown moves focus and selection to the next visible row"
    );
    harness.get_by_label("A").click();
    harness.run_steps(2);
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert!(
        !tree.borrow().is_expanded("a"),
        "ArrowLeft collapses a node"
    );
    assert!(harness.query_by_label("A1").is_none());
}

#[test]
fn table_rows_and_sort_headers_work_from_the_keyboard() {
    let selection = Rc::new(RefCell::new(None::<usize>));
    let sorting = Rc::new(RefCell::new(None::<(usize, bool)>));
    let sel_state = selection.clone();
    let sort_state = sorting.clone();
    let mut harness = Harness::builder()
        .with_size([360.0, 260.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            let columns = [TableColumn::new("名称"), TableColumn::new("值").width(60.0)];
            let mut sel = sel_state.borrow_mut();
            let mut sort = sort_state.borrow_mut();
            Table::new("kbd-table", &columns, 4)
                .selection(&mut sel)
                .sort(&mut sort)
                .show(ui, |ui, row, col| {
                    ui.label(format!("r{row}c{col}"));
                });
        });
    harness.run_steps(2);
    harness.get_by_label("第 1 行").click();
    harness.run_steps(2);
    assert_eq!(*selection.borrow(), Some(0));
    harness.key_press(Key::ArrowDown);
    harness.run_steps(3);
    assert_eq!(
        *selection.borrow(),
        Some(1),
        "ArrowDown moves focus and selection to the next row"
    );
    harness.get_by_label("名称").click();
    harness.run_steps(2);
    assert_eq!(*sorting.borrow(), Some((0, true)));
    harness.key_press(Key::Enter);
    harness.run_steps(2);
    assert_eq!(
        *sorting.borrow(),
        Some((0, false)),
        "Enter on a focused header toggles sort direction"
    );
}
