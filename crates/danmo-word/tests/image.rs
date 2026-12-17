//! Word ribbon image insertion through a host-provided picker.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");
const IMAGE: &[u8] = include_bytes!("../../../assets/samples/architecture.png");

#[test]
fn ribbon_inserts_an_image_paragraph() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec())
        .expect("word")
        .with_image_picker(|| Some((IMAGE.to_vec(), "image/png".to_owned())));
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| !entry.text.trim().is_empty())
        .expect("paragraph")
        .index;
    let before = view.document().image_count();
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
    harness.get_by_label("图片").click();
    harness.run_steps(6);
    assert!(harness.state().is_dirty());
    assert_eq!(harness.state().document().image_count(), before + 1);
    assert_eq!(harness.state().selected_paragraph(), Some(index + 1));
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
