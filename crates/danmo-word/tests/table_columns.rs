//! Word table column widths through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_adjusts_and_distributes_table_columns() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.text.contains("Phase 2"))
        .expect("table paragraph")
        .index;
    let (table, _, _) = view
        .document()
        .table_cell_of_paragraph(index)
        .expect("table cell");
    let before = view
        .document()
        .table_column_widths(table)
        .expect("initial widths");
    let total_before: f64 = before.iter().sum();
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
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("当前列加宽 24 pt").click();
    harness.run_steps(5);
    let widened = harness
        .state()
        .document()
        .table_column_widths(table)
        .expect("widened widths");
    assert!((widened[0] - before[0] - 24.0).abs() < 0.1);
    assert!(
        (harness
            .state()
            .document()
            .table_width(table)
            .expect("width")
            - total_before
            - 24.0)
            .abs()
            < 0.2
    );
    assert!(harness.state().is_dirty());
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("当前列缩窄 24 pt").click();
    harness.run_steps(5);
    let narrowed = harness
        .state()
        .document()
        .table_column_widths(table)
        .expect("narrowed widths");
    assert!((narrowed[0] - before[0]).abs() < 0.1);
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("平均分布列宽").click();
    harness.run_steps(5);
    let widths = harness
        .state()
        .document()
        .table_column_widths(table)
        .expect("distributed widths");
    let first = widths[0];
    assert!(widths.iter().all(|width| (width - first).abs() < 0.1));
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
