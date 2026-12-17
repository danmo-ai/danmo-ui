//! Sheet format painter through the top bar menu.

use betteroffice_xlsx::StylePatch;
use danmo_sheet::{SheetView, Workbook};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn format_painter_copies_source_format_to_selection() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook
        .edit_cells(
            0,
            &[
                (20, 0, "源".to_owned()),
                (20, 1, "目标".to_owned()),
                (21, 1, "目标 2".to_owned()),
            ],
        )
        .expect("seed cells");
    workbook
        .patch_style(
            0,
            20,
            0,
            StylePatch {
                bold: Some(true),
                italic: Some(true),
                fill_color: Some("#ffeeaa".to_owned()),
                horizontal_alignment: Some(betteroffice_xlsx::HorizontalAlignment::Right),
                ..Default::default()
            },
        )
        .expect("style source");
    let mut view = SheetView::new(workbook);
    view.select_range(20, 0, 20, 0);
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
    harness.get_by_label("格式刷").click();
    harness.run_steps(2);
    harness.get_by_label("复制选区格式").click();
    harness.run_steps(3);
    assert!(harness.state().has_copied_format());
    harness.state_mut().select_range(20, 1, 21, 1);
    harness.run_steps(2);
    harness.get_by_label("格式刷").click();
    harness.run_steps(2);
    harness.get_by_label("应用到选区").click();
    harness.run_steps(4);
    let source = harness
        .state()
        .workbook()
        .sheet(0)
        .expect("sheet")
        .cell_style(20, 0);
    for (row, col) in [(20, 1), (21, 1)] {
        let style = harness
            .state()
            .workbook()
            .sheet(0)
            .expect("sheet")
            .cell_style(row, col);
        assert!(style.bold && style.italic);
        assert_eq!(style.fill, source.fill);
        assert_eq!(style.align, source.align);
    }
    assert!(harness.state().is_dirty());
    let saved = harness.state().workbook().save_bytes().expect("save");
    let reopened = Workbook::from_bytes(saved).expect("reopen");
    assert!(reopened.sheet(0).expect("sheet").cell_style(21, 1).bold);
    harness.get_by_label("格式刷").click();
    harness.run_steps(2);
    harness.get_by_label("清除格式剪贴板").click();
    harness.run_steps(3);
    assert!(!harness.state().has_copied_format());
    harness.get_by_label("格式刷").click();
    harness.run_steps(2);
    harness.get_by_label("清除选区格式").click();
    harness.run_steps(4);
    let baseline = harness
        .state()
        .workbook()
        .sheet(0)
        .expect("sheet")
        .cell_style(1, 0);
    let style = harness
        .state()
        .workbook()
        .sheet(0)
        .expect("sheet")
        .cell_style(21, 1);
    assert!(!style.bold && !style.italic);
    assert_eq!(style.fill, baseline.fill);
    assert_eq!(style.align, baseline.align);
    assert!(
        harness
            .state()
            .workbook()
            .sheet(0)
            .expect("sheet")
            .cell_style(20, 0)
            .bold
    );
}
