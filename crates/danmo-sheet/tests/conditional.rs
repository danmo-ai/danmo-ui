//! Sheet conditional formatting through the ribbon.

use danmo_sheet::{SheetView, Workbook};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn ribbon_applies_and_clears_conditional_format() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook.edit_cell(0, 7, 0, "5").expect("seed");
    let view = SheetView::new(workbook);
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([1400.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    let base_fill = harness
        .state()
        .workbook()
        .sheet(0)
        .expect("sheet")
        .cell_style(7, 0)
        .fill;
    harness.state_mut().select_range(7, 0, 7, 0);
    harness.run_steps(2);
    harness.get_by_label("条件格式").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "条件值")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "条件值")
        .type_text("0");
    harness.run_steps(2);
    harness.get_by_label("应用条件格式").click();
    harness.run_steps(5);
    assert_eq!(harness.state().workbook().conditional_formats(0).len(), 1);
    assert!(harness
        .state()
        .workbook()
        .sheet(0)
        .expect("sheet")
        .cell_style(7, 0)
        .fill
        .is_some());
    assert!(harness
        .query_all_by_label_contains("已应用条件格式")
        .next()
        .is_some());
    harness.get_by_label("清除规则").click();
    harness.run_steps(5);
    assert!(harness.state().workbook().conditional_formats(0).is_empty());
    assert_eq!(
        harness
            .state()
            .workbook()
            .sheet(0)
            .expect("sheet")
            .cell_style(7, 0)
            .fill,
        base_fill
    );
}
