//! Sheet ribbon fill actions.

use danmo_sheet::{SheetView, Workbook};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn ribbon_fills_a_selection_down() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook
        .edit_cells(
            0,
            &[(20, 0, "源".to_owned()), (20, 1, "=LEN(A21)".to_owned())],
        )
        .expect("seed cells");
    let mut view = SheetView::new(workbook);
    view.select_range(20, 0, 22, 0);
    let mut installed = false;
    let mut harness = Harness::builder().with_size([960.0, 620.0]).build_ui_state(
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
    harness.get_by_label("填充").click();
    harness.run_steps(2);
    harness.get_by_label("向下填充").click();
    harness.run_steps(4);
    assert_eq!(harness.state().selected_text(), "源\n源\n源");
}

#[test]
fn ribbon_autofits_selected_columns() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook
        .edit_cell(0, 3, 5, "这是一段很长的测试文本")
        .expect("long text");
    let view = SheetView::new(workbook);
    let before = view
        .workbook()
        .cell_rect(0, 3, 5)
        .map(|rect| rect.2)
        .expect("initial width");
    let mut installed = false;
    let mut harness = Harness::builder().with_size([960.0, 620.0]).build_ui_state(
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
    harness.state_mut().select_range(3, 5, 3, 5);
    harness.run_steps(2);
    harness.get_by_label("列宽").click();
    harness.run_steps(2);
    harness.get_by_label("自动调整列宽").click();
    harness.run_steps(3);
    let after = harness
        .state()
        .workbook()
        .cell_rect(0, 3, 5)
        .map(|rect| rect.2)
        .expect("autofit width");
    assert!(after > before);
}
