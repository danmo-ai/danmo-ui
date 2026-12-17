//! Word table row height, split and cell margin controls through the ribbon.

use danmo_word::{
    WordCellTextDirection, WordRowHeightRule, WordTableAlignment, WordTableLayout, WordView,
};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_styles_table_row_height_split_and_margins() {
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
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("固定行高 36 pt").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_row_height(table, row),
        Some((36.0, WordRowHeightRule::Exact))
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("禁止跨页断行").click();
    harness.run_steps(5);
    assert!(harness.state().document().table_row_cant_split(table, row));
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("宽边距").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_margin(table, row, col),
        Some(16.0)
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("清除单元格边距").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_margin(table, row, col),
        None
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("单元格竖排（顺时针）").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_text_direction(table, row, col),
        WordCellTextDirection::Clockwise
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("单元格横排文字").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .table_cell_text_direction(table, row, col),
        WordCellTextDirection::Horizontal
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("表格居中").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_alignment(table),
        WordTableAlignment::Center
    );
    harness.get_by_label("表格布局").click();
    harness.run_steps(2);
    harness.get_by_label("表格固定布局").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().table_layout(table),
        WordTableLayout::Fixed
    );
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
