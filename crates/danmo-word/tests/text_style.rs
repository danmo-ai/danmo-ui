//! Word highlight, baseline and paragraph decoration through the ribbon.

use danmo_word::{WordBaseline, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_applies_text_and_paragraph_decorations() {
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
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("高亮颜色").click();
    harness.run_steps(2);
    harness.get_by_label("浅黄").click();
    harness.run_steps(5);
    assert!(harness
        .state()
        .document()
        .paragraph_highlight(index)
        .is_some());
    harness.get_by_label("上下标").click();
    harness.run_steps(2);
    harness.get_by_label("上标").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_baseline(index),
        WordBaseline::Superscript
    );
    harness.get_by_label("段落底纹").click();
    harness.run_steps(2);
    harness.get_by_label("浅强调").click();
    harness.run_steps(5);
    assert!(harness
        .state()
        .document()
        .paragraph_shading(index)
        .is_some());
    harness.get_by_label("段落边框").click();
    harness.run_steps(2);
    harness.get_by_label("方框").click();
    harness.run_steps(5);
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
