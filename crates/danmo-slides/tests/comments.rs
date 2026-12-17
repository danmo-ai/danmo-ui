//! Slides comments panel.

use danmo_slides::{Presentation, SlidesView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn comments_panel_lists_current_slide_comments() {
    let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("deck");
    presentation
        .add_slide_comment(0, "Ada", "请补充数据来源")
        .expect("comment");
    let mut installed = false;
    let view = SlidesView::new(presentation);
    let mut harness = Harness::builder()
        .with_size([1120.0, 760.0])
        .build_ui_state(
            move |ui, view: &mut SlidesView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("批注").click();
    harness.run_steps(3);
    assert!(harness.state().comments_open());
    assert!(harness
        .query_all_by_label_contains("批注 (1)")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("请补充数据来源")
        .next()
        .is_some());
    assert!(harness.query_all_by_label_contains("Ada").next().is_some());
    harness.get_by_label("标记已解决：Ada").click();
    harness.run_steps(3);
    assert!(harness.state().presentation().comments()[0].resolved);
    assert!(harness
        .query_all_by_label_contains("已解决")
        .next()
        .is_some());
    harness.get_by_label("重新打开：Ada").click();
    harness.run_steps(3);
    assert!(!harness.state().presentation().comments()[0].resolved);
    harness.get_by_label("删除批注：Ada").click();
    harness.run_steps(3);
    assert!(harness.state().presentation().comments().is_empty());
    assert!(harness
        .query_all_by_label_contains("本页没有批注")
        .next()
        .is_some());
    harness.get_by_label("批注").click();
    harness.run_steps(3);
    assert!(!harness.state().comments_open());
}
