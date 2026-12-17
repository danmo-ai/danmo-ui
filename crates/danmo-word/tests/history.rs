//! Word undo and redo through the ribbon and shortcuts.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn word_ribbon_undoes_and_redoes_table_insert() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.text.contains("Phase 2"))
        .expect("table paragraph")
        .index;
    let (rows, cols) = view.document().table_dimensions(0).expect("table");
    let mut harness = Harness::builder()
        .with_size([1180.0, 700.0])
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
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("在上方插入行").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_dimensions(0),
        Some((rows + 1, cols))
    );
    harness.get_by_label("撤销").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_dimensions(0),
        Some((rows, cols))
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("恢复").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_dimensions(0),
        Some((rows + 1, cols))
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_dimensions(0),
        Some((rows, cols))
    );
}
