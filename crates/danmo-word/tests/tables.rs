//! Word table row and column operations through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn word_ribbon_inserts_table_rows() {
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
    assert!(harness.state().is_dirty());
    assert_eq!(
        harness.state().document().table_dimensions(0),
        Some((rows + 1, cols))
    );
}

#[test]
fn word_ribbon_deletes_the_current_table() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.text.contains("Phase 2"))
        .expect("table paragraph")
        .index;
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
    harness.get_by_label("删除当前表格").click();
    harness.run_steps(5);
    assert!(harness.state().document().table_dimensions(0).is_none());
    harness.get_by_label("撤销").click();
    harness.run_steps(5);
    assert!(harness.state().document().table_dimensions(0).is_some());
}
