//! Word review panel rendering.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn word_review_panel_lists_comments_and_revisions() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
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
    harness.get_by_label("批注与修订").click();
    harness.run_steps(4);
    assert!(harness.state().review_open());
    assert!(harness.query_all_by_label_contains("审阅").next().is_some());
    assert!(harness
        .query_all_by_label_contains("批注 (")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("修订 (")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("没有批注")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("没有修订")
        .next()
        .is_some());
    assert!(harness.state_mut().review_comments().is_empty());
    assert!(harness.state_mut().review_revisions().is_empty());
    harness.get_by_label("批注与修订").click();
    harness.run_steps(4);
    assert!(!harness.state().review_open());
}

#[test]
fn word_review_panel_adds_a_comment_to_the_selected_paragraph() {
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
        .type_text("请核对这一段");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "添加批注")
        .click();
    harness.run_steps(5);
    let comments = harness.state_mut().review_comments().to_vec();
    assert!(
        comments
            .iter()
            .any(|comment| comment.text == "请核对这一段" && comment.author == "Danmo"),
        "new comment is listed in the review panel: {comments:?}"
    );
    assert!(harness
        .query_all_by_label_contains("请核对这一段")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("批注 (1)")
        .next()
        .is_some());
}

#[test]
fn word_ribbon_formats_selected_editor_text() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let entry = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| entry.level.is_none() && entry.text.chars().count() >= 8)
        .expect("body paragraph");
    let index = entry.index;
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
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(3);
    harness.get_by_label("加粗").click();
    harness.run_steps(5);
    assert!(harness.state().is_dirty());
    let format = harness
        .state()
        .document()
        .format_at(index, 1)
        .expect("run formatting");
    assert_eq!(format.bold, Some(true), "ribbon applies range formatting");
}

fn tracked_docx() -> Vec<u8> {
    let mut document = betteroffice_docx::Document::open(SAMPLE).expect("open docx");
    {
        let model = document.model_mut();
        let betteroffice_docx::BlockContent::Paragraph(paragraph) = &mut model.body.content[0]
        else {
            panic!("first block is a paragraph");
        };
        let paragraph = std::sync::Arc::make_mut(paragraph);
        let insertion: betteroffice_docx::ParagraphContent =
            serde_json::from_value(serde_json::json!({
                "type": "insertion",
                "info": {"id": 7.0, "author": "Ada", "date": "2026-01-01T00:00:00Z"},
                "content": [{"type": "run", "content": [{"type": "text", "text": "NEW"}]}]
            }))
            .expect("tracked insertion");
        let deletion: betteroffice_docx::ParagraphContent =
            serde_json::from_value(serde_json::json!({
                "type": "deletion",
                "info": {"id": 8.0, "author": "Bob", "date": "2026-01-02T00:00:00Z"},
                "content": [{"type": "run", "content": [{"type": "text", "text": "OLD"}]}]
            }))
            .expect("tracked deletion");
        paragraph.content.push(insertion);
        paragraph.content.push(deletion);
    }
    document.save().expect("save tracked docx")
}

#[test]
fn word_review_panel_accepts_and_rejects_revisions() {
    let mut installed = false;
    let view = WordView::from_bytes(tracked_docx()).expect("word");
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
    harness.get_by_label("批注与修订").click();
    harness.run_steps(4);
    assert_eq!(harness.state_mut().review_revisions().len(), 2);
    assert!(harness.query_all_by_label_contains("插入").next().is_some());
    assert!(harness.query_all_by_label_contains("删除").next().is_some());

    harness
        .get_all_by_label("接受")
        .next()
        .expect("accept button")
        .click();
    harness.run_steps(8);
    assert!(harness.state().is_dirty());
    let remaining = harness.state_mut().review_revisions().to_vec();
    assert_eq!(remaining.len(), 1, "one revision remains: {remaining:?}");
    assert!(harness.state().document().plain_text().contains("NEW"));
    assert!(!harness.state().document().plain_text().contains("OLD"));

    harness
        .get_all_by_label("拒绝")
        .next()
        .expect("reject button")
        .click();
    harness.run_steps(8);
    assert!(harness.state_mut().review_revisions().is_empty());
    assert!(harness.state().document().plain_text().contains("OLD"));
}
