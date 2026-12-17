//! Slides search and replace across the deck.

use danmo_slides::SlidesView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn toolbar_replaces_text_across_slides() {
    let mut installed = false;
    let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("slides");
    let mut harness = Harness::builder()
        .with_size([1360.0, 760.0])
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
    harness.get_by_label("搜索幻灯片").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "搜索幻灯片")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "搜索幻灯片")
        .type_text("Slides");
    harness.run_steps(3);
    assert!(harness.state().search_hits() >= 1);
    harness.get_by_label("替换").click();
    harness.run_steps(2);
    assert!(harness.state().replace_open());
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .type_text("Deck");
    harness.run_steps(2);
    harness.get_by_label("全部替换").click();
    harness.run_steps(4);
    assert_eq!(harness.state().search_hits(), 0);
    assert!(harness
        .state()
        .presentation()
        .slide(0)
        .expect("slide")
        .plain_text()
        .contains("Deck Surface"));
    assert!(harness
        .query_all_by_label_contains("已替换")
        .next()
        .is_some());
}
