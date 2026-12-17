//! Word paragraph style menu and capitalization / hidden text effects.

use danmo_word::{WordCaps, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_applies_document_style_and_text_effects() {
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
    harness.get_by_label("段落样式").click();
    harness.run_steps(2);
    harness.get_by_label("文档标题").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .paragraph_entries()
            .into_iter()
            .find(|entry| entry.index == index)
            .and_then(|entry| entry.style)
            .as_deref(),
        Some("Title")
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("小型大写字母").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_caps(index),
        WordCaps::SmallCaps
    );
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("全部大写").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_caps(index),
        WordCaps::AllCaps
    );
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("正常大小写").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_caps(index),
        WordCaps::Normal
    );
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("隐藏文字").click();
    harness.run_steps(5);
    assert!(harness.state().document().paragraph_hidden(index));
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("显示隐藏文字").click();
    harness.run_steps(5);
    assert!(!harness.state().document().paragraph_hidden(index));
}
