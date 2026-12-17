//! Word page numbers through the ribbon.

use danmo_word::{WordPageNumber, WordPageNumberFormat, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_and_removes_footer_page_number() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1360.0, 720.0])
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
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("第 X 页 / 共 Y 页").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().footer_page_number(),
        Some(WordPageNumber::ChinesePageOf)
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("数字页码").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().footer_page_number(),
        Some(WordPageNumber::Number)
    );
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("小写罗马数字页码").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().page_number_format(),
        WordPageNumberFormat::LowerRoman
    );
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("从第 1 页开始编号").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().page_number_start(), Some(1));
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("清除起始页码").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().page_number_start(), None);
    harness.get_by_label("页码").click();
    harness.run_steps(2);
    harness.get_by_label("移除页码").click();
    harness.run_steps(5);
    assert_eq!(harness.state().document().footer_page_number(), None);
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
