//! Document surfaces in the workbench repaint on theme appearance changes.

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
        .with_size([1024.0, 700.0])
        .build_ui(move |ui| {
            let mut guard = handle.borrow_mut();
            let workbench =
                guard.get_or_insert_with(|| native_demo::NativeDemo::documents_headless(ui.ctx()));
            workbench.show_ui(ui);
        });
    (harness, app)
}

#[test]
fn markdown_pdf_and_office_tabs_follow_theme_switch() {
    let (mut harness, app) = harness();
    harness.run_steps(2);
    let documents = [0usize, 3, 4, 5, 6];
    let mut dark_frames = Vec::new();
    for index in documents {
        app.borrow_mut().as_mut().unwrap().open_doc(index);
        harness.run_steps(5);
        dark_frames.push((index, harness.render().expect("render dark document")));
    }

    let before = app.borrow().as_ref().unwrap().theme_mode();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::K);
    harness.run_steps(2);
    palette_search(&harness).type_text("主题");
    harness.run_steps(2);
    harness.get_by_label("切换深色 / 浅色主题").click();
    harness.run_steps(2);
    let after = app.borrow().as_ref().unwrap().theme_mode();
    assert_ne!(before, after, "command palette toggles the appearance");

    for (index, dark) in dark_frames {
        app.borrow_mut().as_mut().unwrap().open_doc(index);
        harness.run_steps(5);
        let light = harness.render().expect("render light document");
        assert_ne!(
            dark.as_raw(),
            light.as_raw(),
            "document tab {index} must repaint after switching the theme"
        );
    }
}

fn palette_search<'a>(harness: &'a Harness<'_, ()>) -> egui_kittest::Node<'a> {
    harness
        .get_all_by_role(Role::TextInput)
        .find(|node| node.is_focused())
        .expect("focused palette search")
}
