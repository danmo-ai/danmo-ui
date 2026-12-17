//! Slides preset shape adjustment editing.

use std::collections::BTreeMap;

use danmo_slides::{Presentation, SlidesView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

#[test]
fn adjusts_preset_shapes_and_persists() {
    let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("presentation");
    let shape = presentation
        .add_shape(
            0,
            "roundRect",
            (100.0, 100.0, 220.0, 140.0),
            Some("#88aaff"),
        )
        .expect("round rect");
    assert_eq!(
        presentation.shape_geometry(0, &shape).as_deref(),
        Some("roundRect")
    );
    let defaults = presentation
        .shape_adjustments(0, &shape)
        .expect("adjustments");
    assert!(defaults.contains_key("adj"));
    let before = presentation.render_slide(0, 0.5).expect("render before");
    let mut adjustments = BTreeMap::new();
    adjustments.insert("adj".to_owned(), 0.5);
    presentation
        .set_shape_adjustments(0, &shape, &adjustments)
        .expect("set adjustments");
    let current = presentation.shape_adjustments(0, &shape).expect("adjusted");
    assert!((current["adj"] - 0.5).abs() < 1e-6);
    let after = presentation.render_slide(0, 0.5).expect("render after");
    assert_ne!(before.0, after.0, "round-rect adjustment changes pixels");
    let saved = presentation.save_bytes().expect("save");
    let mut reopened = Presentation::from_bytes(saved).expect("reopen");
    let reopened_shape = reopened
        .shape_summaries(0)
        .into_iter()
        .find(|summary| summary.geometry == "roundRect")
        .expect("round rect shape")
        .id;
    let restored = reopened
        .shape_adjustments(0, &reopened_shape)
        .expect("restored adjustments");
    assert!((restored["adj"] - 0.5).abs() < 1e-6);
    assert!(reopened.render_slide(0, 0.5).is_ok());
    let mut invalid = BTreeMap::new();
    invalid.insert("bogus".to_owned(), 0.2);
    assert!(reopened
        .set_shape_adjustments(0, &reopened_shape, &invalid)
        .is_err());
    let star = reopened
        .add_shape(0, "star5", (80.0, 260.0, 160.0, 160.0), Some("#ffbb33"))
        .expect("star");
    let mut star_adjust = BTreeMap::new();
    star_adjust.insert("adj".to_owned(), 0.45);
    reopened
        .set_shape_adjustments(0, &star, &star_adjust)
        .expect("star adjustment");
    assert!((reopened.shape_adjustments(0, &star).expect("star")["adj"] - 0.45).abs() < 1e-6);
}

#[test]
fn ribbon_applies_shape_adjustment_presets() {
    let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("presentation");
    let shape = presentation
        .add_shape(
            0,
            "roundRect",
            (100.0, 100.0, 220.0, 140.0),
            Some("#88aaff"),
        )
        .expect("round rect");
    let mut view = SlidesView::new(presentation);
    view.select_shape(0, &shape);
    let mut installed = false;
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
    harness.get_by_label("排列").click();
    harness.run_steps(2);
    harness.get_by_label("大圆角").click();
    harness.run_steps(5);
    let value = harness
        .state()
        .presentation()
        .shape_adjustments(0, &shape)
        .expect("adjustments")["adj"];
    assert!((value - 0.3).abs() < 1e-6);
    assert!(harness.state().is_dirty());
    harness.get_by_label("排列").click();
    harness.run_steps(2);
    harness.get_by_label("胶囊").click();
    harness.run_steps(5);
    let value = harness
        .state()
        .presentation()
        .shape_adjustments(0, &shape)
        .expect("adjustments")["adj"];
    assert!((value - 0.5).abs() < 1e-6);
    let saved = harness.state().presentation().save_bytes().expect("saved");
    let reopened = Presentation::from_bytes(saved).expect("reopen");
    let shape = reopened
        .shape_summaries(0)
        .into_iter()
        .find(|summary| summary.geometry == "roundRect")
        .expect("round rect")
        .id;
    assert!((reopened.shape_adjustments(0, &shape).expect("adjust")["adj"] - 0.5).abs() < 1e-6);
}
