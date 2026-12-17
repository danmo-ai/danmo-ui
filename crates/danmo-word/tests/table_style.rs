//! Word table styling through the ribbon.

use danmo_word::{WordCellBorder, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_applies_table_shading_and_borders() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.text.contains("Phase 2"))
        .expect("table paragraph")
        .index;
    let (table, row, col) = view
        .document()
        .table_cell_of_paragraph(index)
        .expect("table cell");
    let mut harness = Harness::builder()
        .with_size([1280.0, 720.0])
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
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("浅强调底纹").click();
    harness.run_steps(5);
    assert!(harness.state().is_dirty());
    assert!(harness
        .state()
        .document()
        .table_cell_fill(table, row, col)
        .is_some());
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("所有边框").click();
    harness.run_steps(5);
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("单元格垂直居中").click();
    harness.run_steps(5);
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("重复表头行").click();
    harness.run_steps(5);
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("单元格所有边框").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_borders(table, row, col),
        WordCellBorder::All
    );
    harness.get_by_label("表格样式").click();
    harness.run_steps(2);
    harness.get_by_label("清除单元格边框").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_borders(table, row, col),
        WordCellBorder::None
    );
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
