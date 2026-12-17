//! Word list operations through the ribbon.

use danmo_word::{WordListKind, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn paragraph_menu_applies_and_clears_lists() {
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
        .with_size([1180.0, 720.0])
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
    harness.get_by_label("项目符号列表").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().document().paragraph_list_kind(index),
        Some(WordListKind::Bullet)
    );
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("编号列表").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().document().paragraph_list_kind(index),
        Some(WordListKind::Numbered)
    );
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("增加列表级别").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().document().paragraph_list_level(index),
        Some(1)
    );
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("增加列表级别").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().document().paragraph_list_level(index),
        Some(2)
    );
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("降低列表级别").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().document().paragraph_list_level(index),
        Some(1)
    );
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("取消列表").click();
    harness.run_steps(4);
    assert_eq!(harness.state().document().paragraph_list_kind(index), None);
}
