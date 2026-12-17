//! Word footnote / endnote editing through the ribbon.

use danmo_word::{WordNoteKind, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_inserts_edits_and_deletes_notes() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| !entry.text.trim().is_empty())
        .expect("paragraph")
        .index;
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
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("插入脚注").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "脚注内容")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "脚注内容")
        .type_text("测试脚注");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    let notes = harness.state().document().notes(WordNoteKind::Footnote);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].text, "测试脚注");
    assert!(harness.state().is_dirty());
    assert!(harness
        .query_all_by_label_contains("脚注 1：测试脚注")
        .next()
        .is_some());
    harness.get_by_label("编辑脚注 1").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "脚注内容")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "脚注内容")
        .type_text("补充");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    let notes = harness.state().document().notes(WordNoteKind::Footnote);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].text.contains("测试脚注"));
    assert!(notes[0].text.contains("补充"));
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("删除脚注 1").click();
    harness.run_steps(5);
    assert!(harness
        .state()
        .document()
        .notes(WordNoteKind::Footnote)
        .is_empty());
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("插入尾注").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "尾注内容")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "尾注内容")
        .type_text("测试尾注");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    let endnotes = harness.state().document().notes(WordNoteKind::Endnote);
    assert_eq!(endnotes.len(), 1);
    assert_eq!(endnotes[0].text, "测试尾注");
    harness.get_by_label("关闭注释").click();
    harness.run_steps(2);
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
