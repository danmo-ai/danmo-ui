//! Word hyperlink insertion through the ribbon.

use danmo_word::WordView;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_inserts_hyperlink_paragraph() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| !entry.text.trim().is_empty())
        .expect("paragraph")
        .index;
    let mut harness = Harness::builder()
        .with_size([1180.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut WordView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("超链接").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::TextInput, "链接文字")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "链接文字")
        .type_text("示例链接");
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "链接地址")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "链接地址")
        .type_text("https://example.com");
    harness.run_steps(2);
    harness.get_by_label("插入链接").click();
    harness.run_steps(4);
    assert!(harness
        .state()
        .document()
        .paragraph_entries()
        .iter()
        .any(|entry| entry.text.contains("示例链接")));
}
