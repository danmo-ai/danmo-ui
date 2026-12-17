//! Slides speaker notes editing.

use danmo_slides::SlidesView;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn speaker_notes_panel_edits_and_saves() {
    let mut installed = false;
    let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("slides");
    let mut harness = Harness::builder()
        .with_size([1080.0, 760.0])
        .build_ui_state(
            move |ui, view: &mut SlidesView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("演讲者备注").click();
    harness.run_steps(3);
    assert!(harness.state().notes_open());
    assert!(harness.query_all_by_label_contains("备注").next().is_some());
    harness.get_by_role(Role::MultilineTextInput).click();
    harness.run_steps(2);
    harness
        .get_by_role(Role::MultilineTextInput)
        .type_text("讲解第一页");
    harness.run_steps(2);
    harness.get_by_label("保存备注 *").click();
    harness.run_steps(3);
    assert_eq!(
        harness
            .state()
            .presentation()
            .slide(0)
            .expect("slide")
            .notes,
        "讲解第一页"
    );
    harness.get_by_label("关闭备注").click();
    harness.run_steps(3);
    assert!(!harness.state().notes_open());
}
