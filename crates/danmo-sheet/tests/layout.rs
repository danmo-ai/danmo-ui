//! Sheet chrome layout must stay stable across frames.

use danmo_sheet::SheetView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn ribbon_and_formula_bar_keep_stable_positions() {
    let mut installed = false;
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = Harness::builder()
        .with_size([1100.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    danmo_ui_egui::set_reduce_motion(ui.ctx(), true);
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(4);

    let labels = ["历史", "数字", "字体", "对齐"];
    let baseline = labels.map(|label| harness.get_by_label(label).rect().center().y);
    assert!(
        baseline
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "sheet ribbon captions are not aligned: {baseline:?}"
    );
    assert!(harness
        .query_by_role_and_label(egui::Role::TextInput, "公式编辑")
        .is_some());

    harness.run_steps(12);
    let settled = labels.map(|label| harness.get_by_label(label).rect().center().y);
    assert_eq!(baseline, settled, "sheet chrome moved between frames");
}
