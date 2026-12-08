//! Interaction tests for the component gallery.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness() -> (
    Harness<'static, ()>,
    Rc<RefCell<Option<component_gallery::Gallery>>>,
) {
    let app: Rc<RefCell<Option<component_gallery::Gallery>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let harness = Harness::builder()
        .with_size([1240.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let gallery =
                guard.get_or_insert_with(|| component_gallery::Gallery::new_headless(ui.ctx()));
            gallery.show_ui(ui);
        });
    (harness, app)
}

fn section(app: &Rc<RefCell<Option<component_gallery::Gallery>>>) -> usize {
    app.borrow().as_ref().expect("gallery").current_section()
}

#[test]
fn sidebar_navigates_sections() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    assert_eq!(section(&app), 0);

    harness.get_by_label("按钮").click();
    harness.step();
    harness.step();
    assert_eq!(section(&app), 2);

    harness.get_by_label("浮层").click();
    harness.step();
    harness.step();
    assert_eq!(section(&app), 8);
}

#[test]
fn command_palette_searches_and_executes() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.step();
    harness.step();

    let search = harness.get_by_role(Role::TextInput);
    search.type_text("导航");
    harness.step();
    harness.step();

    harness.get_by_label("切换：导航").click();
    harness.step();
    harness.step();
    assert_eq!(section(&app), 4);
}

#[test]
fn command_palette_toggles_theme() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();
    let mode = app.borrow().as_ref().unwrap().theme_mode();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.step();
    harness.step();
    harness.get_by_role(Role::TextInput).type_text("主题");
    harness.step();
    harness.step();
    harness.get_by_label("切换深色 / 浅色主题").click();
    harness.step();
    harness.step();

    let next = app.borrow().as_ref().unwrap().theme_mode();
    assert_ne!(mode, next);
}

#[test]
fn command_palette_selects_theme_preset() {
    let (mut harness, app) = harness();
    harness.step();
    harness.step();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.step();
    harness.step();
    harness.get_by_role(Role::TextInput).type_text("主题");
    harness.step();
    harness.step();
    harness.get_by_label("主题：Nord").click();
    harness.step();
    harness.step();

    assert_eq!(
        app.borrow().as_ref().unwrap().theme_preset(),
        danmo_ui::ThemePreset::NordDark
    );
}

#[test]
fn shell_menu_opens_and_selects() {
    let (mut harness, _app) = harness();
    harness.step();
    harness.step();

    harness.get_by_label("Shell 组件").click();
    harness.step();
    harness.step();
    harness.get_by_label("更多操作").click();
    harness.step();
    harness.step();
    harness.get_by_label("重命名").click();
    harness.step();
    harness.step();
}
