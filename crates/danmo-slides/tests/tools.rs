//! Slides ribbon slide / shape tool actions.

use danmo_slides::SlidesView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn ribbon_duplicates_the_current_slide() {
    let mut installed = false;
    let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("slides");
    let before = view.presentation().slide_count();
    let mut harness = Harness::builder()
        .with_size([1120.0, 760.0])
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
    harness.get_by_label("复制幻灯片").click();
    harness.run_steps(5);
    assert_eq!(harness.state().presentation().slide_count(), before + 1);
    assert_eq!(harness.state().current_slide(), 1);
    harness.get_by_label("撤销").click();
    harness.run_steps(5);
    assert_eq!(harness.state().presentation().slide_count(), before);
}

#[test]
fn toolbar_search_types_and_navigates() {
    let mut installed = false;
    let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("slides");
    let mut harness = Harness::builder()
        .with_size([1120.0, 760.0])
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
    harness.get_by_role(egui::Role::TextInput).click();
    harness.run_steps(1);
    harness
        .get_by_role(egui::Role::TextInput)
        .type_text("Slides");
    harness.run_steps(3);
    assert!(harness.state().search_hits() >= 1);
    assert!(harness.state().selected_shape().is_some());
    assert_eq!(harness.state().search(), "Slides");
}
