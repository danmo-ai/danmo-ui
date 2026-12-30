//! Interaction tests for the component gallery.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness() -> (
    Harness<'static, ()>,
    Rc<RefCell<Option<native_demo::NativeDemo>>>,
) {
    let app: Rc<RefCell<Option<native_demo::NativeDemo>>> = Rc::new(RefCell::new(None));
    let handle = app.clone();
    let harness = Harness::builder()
        .with_size([1240.0, 860.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let gallery =
                guard.get_or_insert_with(|| native_demo::NativeDemo::new_headless(ui.ctx()));
            gallery.show_ui(ui);
        });
    (harness, app)
}

fn section(app: &Rc<RefCell<Option<native_demo::NativeDemo>>>) -> usize {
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

    let search = palette_search(&harness);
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
    palette_search(&harness).type_text("主题");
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
    palette_search(&harness).type_text("主题");
    harness.step();
    harness.step();
    harness.get_by_label("主题：系统蓝").click();
    harness.step();
    harness.step();

    assert_eq!(app.borrow().as_ref().unwrap().theme_id(), "system-blue");
}

#[test]
fn theme_preview_supports_keyboard_selection() {
    let (mut harness, app) = harness();
    harness.run_steps(3);

    harness.get_by_label("浅色主题预览").focus();
    harness.key_press(Key::Enter);
    harness.run_steps(3);

    assert_eq!(
        app.borrow().as_ref().unwrap().theme_mode(),
        danmo_ui::ThemeMode::Light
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
    // Drive the menu button semantically; the Agent cards make it necessary to
    // scroll before a pointer click would hit it.
    harness.get_by_label("更多操作").click_accesskit();
    harness.step();
    harness.step();
    harness.get_by_label("重命名").click_accesskit();
    harness.step();
    harness.step();
}
#[test]
fn chrome_section_shows_app_bar_and_tooltip_targets() {
    let (mut harness, app) = harness();
    harness.run_steps(3);

    harness.get_by_label("应用外壳").click();
    harness.run_steps(3);
    assert_eq!(section(&app), 9);

    assert!(harness.query_by_label("Danmo Work").is_some());
    assert!(harness.query_by_label("打开左抽屉").is_some());
    assert!(harness.query_by_label("打开右抽屉").is_some());
}

#[test]
fn drawer_opens_and_escape_closes_it() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    harness.get_by_label("应用外壳").click();
    harness.run_steps(3);

    harness.get_by_label("打开左抽屉").click();
    harness.run_steps(30);
    assert!(harness.query_by_label("抽屉内容：工作区").is_some());

    harness.key_press(Key::Escape);
    harness.run_steps(30);
    assert!(harness.query_by_label("抽屉内容：工作区").is_none());
}

#[test]
fn drawer_close_button_works() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    harness.get_by_label("应用外壳").click();
    harness.run_steps(3);

    harness.get_by_label("打开右抽屉").click();
    harness.run_steps(30);
    assert!(harness.query_by_label("Turn #128").is_some());

    harness.get_by_label("关闭抽屉").click();
    harness.run_steps(30);
    assert!(harness.query_by_label("Turn #128").is_none());
}
#[test]
fn tooltip_appears_on_hover() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    harness.get_by_label("应用外壳").click();
    harness.run_steps(3);

    let save = harness.get_by_label("保存");
    harness.hover_at(save.rect().center());
    harness.run_steps(40);

    assert!(harness.query_by_label_contains("保存到本地").is_some());
}

#[test]
fn pill_and_section_tabs_change_selection() {
    let (mut harness, app) = harness();
    harness.run_steps(3);
    harness.get_by_label("导航").click();
    harness.run_steps(3);

    harness.get_by_label("已归档").click();
    harness.run_steps(3);
    assert_eq!(app.borrow().as_ref().unwrap().demo.gallery.pill_tab(), 2);

    harness.get_by_label("变更").click();
    harness.run_steps(3);
    assert_eq!(app.borrow().as_ref().unwrap().demo.gallery.section_tab(), 1);
}

#[test]
fn table_row_selection_works() {
    let (mut harness, app) = harness();
    harness.run_steps(3);
    harness.get_by_label("数据展示").click();
    harness.run_steps(3);

    harness.get_by_label("第 3 行").click();
    harness.run_steps(3);
    assert_eq!(
        app.borrow().as_ref().unwrap().demo.gallery.table_selected(),
        Some(2)
    );
}

#[test]
fn responsive_grid_and_pref_pane_render() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    harness.get_by_label("布局").click();
    harness.run_steps(3);
    assert!(harness.query_all_by_label("响应式栅格").next().is_some());
    assert!(harness.query_all_by_label("会话").next().is_some());
    assert!(harness.query_all_by_label("文档").next().is_some());
    assert!(harness.query_all_by_label("设置").next().is_some());

    harness.get_by_label("Shell 组件").click();
    harness.run_steps(3);
    assert!(harness.query_all_by_label("偏好表单").next().is_some());
}

#[test]
fn gallery_dialogs_open_and_close() {
    let (mut harness, _app) = harness();
    harness.run_steps(3);
    harness.get_by_label("浮层").click();
    harness.run_steps(3);
    harness.get_by_label("删除会话").click();
    harness.run_steps(20);
    harness.get_by_label("取消").click();
    harness.run_steps(30);
    assert!(harness.query_by_label("取消").is_none());
    harness.get_by_label("重命名会话").click();
    harness.run_steps(20);
    assert!(harness.query_by_label("完成").is_some());
}

#[test]
fn narrow_drawer_closes_after_picking_a_section() {
    let (mut harness, app) = harness();
    harness.set_size(egui::vec2(640.0, 860.0));
    harness.run_steps(3);
    harness.get_by_label("切换导航").click();
    harness.run_steps(30);
    harness.get_by_label("按钮").click();
    harness.run_steps(30);
    assert_eq!(section(&app), 2);
    assert!(harness.query_by_label("关闭抽屉").is_none());
}

fn palette_search<'a>(harness: &'a Harness<'_, ()>) -> egui_kittest::Node<'a> {
    harness
        .get_all_by_role(Role::TextInput)
        .find(|node| node.is_focused())
        .expect("focused palette search")
}
