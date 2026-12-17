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

#[test]
fn comments_panel_replies_and_marks_replies() {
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
    harness.get_by_label("回复批注：Ada").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "回复内容")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "回复内容")
        .type_text("已补充");
    harness.run_steps(2);
    harness.get_by_label("发送回复").click();
    harness.run_steps(3);
    let comments = harness.state().presentation().comments();
    assert_eq!(comments.len(), 2);
    let root = comments
        .iter()
        .find(|comment| comment.author == "Ada")
        .expect("root");
    let reply = comments
        .iter()
        .find(|comment| comment.author == "Danmo")
        .expect("reply");
    assert_eq!(reply.text, "已补充");
    assert_eq!(reply.parent_id.as_deref(), Some(root.id.as_str()));
    assert!(harness
        .query_all_by_label_contains("↳ 已补充")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("Danmo · 回复")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label("回复批注：Danmo")
        .next()
        .is_none());
    harness.get_by_label("回复批注：Ada").click();
    harness.run_steps(2);
    harness.get_by_label("取消回复").click();
    harness.run_steps(2);
    assert!(harness.query_all_by_label("发送回复").next().is_none());
    harness.get_by_label("删除批注：Ada").click();
    harness.run_steps(3);
    assert!(harness.state().presentation().comments().is_empty());
}
