//! Word page setup through the ribbon.

use danmo_word::{WordPaperSize, WordSectionVerticalAlignment, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_landscape_and_narrow_margins() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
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
    assert!(!harness.state().document().page_setup().landscape);
    harness.get_by_label("页面设置").click();
    harness.run_steps(2);
    harness.get_by_label("横向").click();
    harness.run_steps(5);
    assert!(harness.state().document().page_setup().landscape);
    harness.get_by_label("页面设置").click();
    harness.run_steps(2);
    harness.get_by_label("窄边距").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().page_setup().margin_top, 720.0);
    harness.get_by_label("页面设置").click();
    harness.run_steps(2);
    harness.get_by_label("A5").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paper_size(),
        Some(WordPaperSize::A5)
    );
    assert!(harness.state().document().page_setup().landscape);
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("页面设置").click();
    harness.run_steps(2);
    harness.get_by_label("页面垂直居中").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().section_vertical_alignment(),
        WordSectionVerticalAlignment::Center
    );
    harness.get_by_label("页面设置").click();
    harness.run_steps(2);
    harness.get_by_label("页面两端对齐").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().section_vertical_alignment(),
        WordSectionVerticalAlignment::Both
    );
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    assert!(harness.state().is_dirty());
}
