//! Word heading outline navigation.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn outline_menu_jumps_to_heading() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let target = view
        .document()
        .headings()
        .into_iter()
        .find(|heading| heading.text.trim().chars().count() <= 24)
        .expect("short heading");
    let needle: String = target.text.trim().chars().take(8).collect();
    let index = target.index;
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
    harness.get_by_label("标题大纲").click();
    harness.run_steps(2);
    harness.get_by_label_contains(&needle).click();
    harness.run_steps(3);
    assert_eq!(harness.state().selected_paragraph(), Some(index));
}
