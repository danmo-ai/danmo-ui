//! Word review panel comment resolve / reopen / delete actions.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn review_panel_resolves_reopens_and_deletes_comments() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.level.is_none() && !entry.text.trim().is_empty())
        .expect("body paragraph")
        .index;
    let mut harness = Harness::builder()
        .with_size([1080.0, 700.0])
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
    harness.state_mut().edit_paragraph(index);
    harness.run_steps(3);
    harness.get_by_label("批注与修订").click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "批注内容")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "批注内容")
        .type_text("批注操作测试");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "添加批注")
        .click();
    harness.run_steps(5);
    assert_eq!(harness.state_mut().review_comments().len(), 1);
    harness
        .get_by_role_and_label(egui::Role::Button, "标记已解决")
        .click();
    harness.run_steps(5);
    assert!(harness.state_mut().review_comments()[0].done);
    assert!(harness.state().is_dirty());
    harness
        .get_by_role_and_label(egui::Role::Button, "重新打开")
        .click();
    harness.run_steps(5);
    assert!(!harness.state_mut().review_comments()[0].done);
    harness
        .get_by_role_and_label(egui::Role::Button, "删除批注")
        .click();
    harness.run_steps(5);
    let comments = harness.state_mut().review_comments().to_vec();
    assert!(comments.is_empty(), "comments after delete: {comments:?}");
    assert!(harness
        .query_all_by_label_contains("没有批注")
        .next()
        .is_some());
    let saved = harness.state().save_bytes().expect("saved");
    let mut reopened = danmo_word::WordDocument::from_bytes(saved).expect("reopen");
    assert!(reopened.comments().is_empty());
    assert!(reopened.render_page(0, 0.5).is_ok());
    assert!(reopened.delete_comment("missing").is_err());
}

#[test]
fn review_panel_edits_and_replies_to_comments() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.level.is_none() && !entry.text.trim().is_empty())
        .expect("body paragraph")
        .index;
    let mut harness = Harness::builder()
        .with_size([1080.0, 700.0])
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
    harness.state_mut().edit_paragraph(index);
    harness.run_steps(3);
    harness.get_by_label("批注与修订").click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "批注内容")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "批注内容")
        .type_text("原始内容");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "添加批注")
        .click();
    harness.run_steps(5);
    let parent_id = harness.state_mut().review_comments()[0].id.clone();
    harness
        .get_by_role_and_label(egui::Role::Button, "编辑批注")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "编辑批注内容")
        .click();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "编辑批注内容")
        .type_text("修改后的内容");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "保存批注修改")
        .click();
    harness.run_steps(5);
    assert_eq!(
        harness.state_mut().review_comments()[0].text,
        "修改后的内容"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "回复批注")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "回复内容")
        .click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "回复内容")
        .type_text("收到，稍后处理");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "发送回复")
        .click();
    harness.run_steps(6);
    let comments = harness.state_mut().review_comments().to_vec();
    assert_eq!(comments.len(), 2);
    let reply = comments
        .iter()
        .find(|comment| comment.parent_id.as_deref() == Some(parent_id.as_str()))
        .expect("reply comment");
    assert_eq!(reply.text, "收到，稍后处理");
    assert_eq!(reply.author, "Danmo");
    assert!(harness.query_all_by_label_contains("回复").next().is_some());
    let saved = harness.state().save_bytes().expect("saved");
    let mut reopened = danmo_word::WordDocument::from_bytes(saved).expect("reopen");
    let comments = reopened.comments().to_vec();
    assert_eq!(comments.len(), 2);
    assert!(comments
        .iter()
        .any(|comment| comment.text == "修改后的内容"));
    assert!(comments
        .iter()
        .any(|comment| comment.parent_id.as_deref() == Some(parent_id.as_str())));
}
