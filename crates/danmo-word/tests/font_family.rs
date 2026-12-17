//! Word paragraph font family selection through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_and_clears_font_family() {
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
    harness.get_by_label("字体与字号").click();
    harness.run_steps(2);
    harness.get_by_label("Times New Roman").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .paragraph_font_family(index)
            .as_deref(),
        Some("Times New Roman")
    );
    assert!(harness.state().is_dirty());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("字体与字号").click();
    harness.run_steps(2);
    harness.get_by_label("加宽 1 pt").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .document()
            .paragraph_character_spacing(index),
        Some(1.0)
    );
    harness.get_by_label("字体与字号").click();
    harness.run_steps(2);
    harness.get_by_label("默认字体").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_font_family(index),
        None
    );
}
