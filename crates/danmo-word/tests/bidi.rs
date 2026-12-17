//! Word right-to-left paragraph flow through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_toggles_paragraph_direction() {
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
    harness.get_by_label("从右到左排版").click();
    harness.run_steps(5);
    assert!(harness.state().document().paragraph_bidi(index));
    assert!(harness.state().is_dirty());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("恢复从左到右").click();
    harness.run_steps(5);
    assert!(!harness.state().document().paragraph_bidi(index));
    harness.get_by_label("段落操作").click();
    harness.run_steps(2);
    harness.get_by_label("两端对齐").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .paragraph_alignment(index)
            .as_deref(),
        Some("both")
    );
}
