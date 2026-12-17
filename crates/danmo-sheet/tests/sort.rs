//! Sheet ribbon sort actions.

use danmo_sheet::{SheetView, Workbook};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn ribbon_sorts_selection_by_active_column() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook
        .edit_cells(
            0,
            &[
                (20, 0, "b".to_owned()),
                (20, 1, "2".to_owned()),
                (21, 0, "a".to_owned()),
                (21, 1, "1".to_owned()),
            ],
        )
        .expect("seed cells");
    let mut view = SheetView::new(workbook);
    view.select_range(20, 0, 21, 1);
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
    harness.get_by_label("排序").click();
    harness.run_steps(2);
    harness.get_by_label("升序排列").click();
    harness.run_steps(5);
    let sheet = harness.state().workbook().sheet(0).expect("sheet");
    assert_eq!(sheet.cell_text(20, 0), "a");
    assert_eq!(sheet.cell_text(20, 1), "1");
    assert_eq!(sheet.cell_text(21, 0), "b");
    assert!(harness.state().is_dirty());
    harness.get_by_label("排序").click();
    harness.run_steps(2);
    harness.get_by_label("降序排列").click();
    harness.run_steps(5);
    let sheet = harness.state().workbook().sheet(0).expect("sheet");
    assert_eq!(sheet.cell_text(20, 0), "b");
    assert_eq!(sheet.cell_text(21, 0), "a");
}
