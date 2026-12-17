//! Word replace bar.

use danmo_word::WordView;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn replace_bar_replaces_all_matches() {
    let mut installed = false;
    let mut view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    view.set_search("e");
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
    harness.get_by_label("替换").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::TextInput, "替换为")
        .focus();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(Role::TextInput, "替换为")
        .type_text("E");
    harness.run_steps(2);
    harness.get_by_label("全部替换").click();
    harness.run_steps(4);
    assert!(harness.state().is_dirty());
    assert!(harness
        .query_all_by_label_contains("已替换")
        .next()
        .is_some());
}
