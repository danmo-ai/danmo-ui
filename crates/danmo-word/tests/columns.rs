//! Word multi-column section layout through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_section_columns() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1320.0, 720.0])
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
    assert_eq!(harness.state().document().section_columns(), 1);
    harness.get_by_label("分栏").click();
    harness.run_steps(2);
    harness.get_by_label("两栏").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().section_columns(), 2);
    assert!(harness.state().is_dirty());
    harness.get_by_label("分栏").click();
    harness.run_steps(2);
    harness.get_by_label("单栏").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().section_columns(), 1);
}
