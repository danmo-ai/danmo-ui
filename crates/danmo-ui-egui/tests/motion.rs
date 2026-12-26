//! Motion helpers: eased entrances and hover ramps, with Reduce Motion.

use std::cell::Cell;
use std::rc::Rc;

use danmo_ui_egui::motion;
use egui::Id;
use egui_kittest::Harness;

#[test]
fn appear_eases_in_from_zero() {
    let value = Rc::new(Cell::new(1.0_f32));
    let handle = value.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            let t = motion::appear(ui.ctx(), Id::unique("appear-test"), 0.2);
            handle.set(t);
        });
    harness.step();
    let first = value.get();
    assert!(first < 1.0, "first frame eases in, got {first}");
    harness.run_steps(30);
    assert_eq!(value.get(), 1.0);
}

#[test]
fn hover_ramps_towards_target_when_state_changes() {
    let hovered = Rc::new(Cell::new(false));
    let value = Rc::new(Cell::new(0.0_f32));
    let hover_handle = hovered.clone();
    let value_handle = value.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            let t = motion::hover(ui.ctx(), Id::unique("hover-test"), hover_handle.get(), 0.1);
            value_handle.set(t);
        });
    harness.step();
    assert_eq!(value.get(), 0.0);
    hovered.set(true);
    harness.step();
    let mid = value.get();
    assert!(mid > 0.0 && mid < 1.0, "hover eases in, got {mid}");
    harness.run_steps(20);
    assert_eq!(value.get(), 1.0);
    hovered.set(false);
    harness.step();
    let leaving = value.get();
    assert!(
        leaving < 1.0 && leaving > 0.0,
        "hover eases out, got {leaving}"
    );
    harness.run_steps(20);
    assert_eq!(value.get(), 0.0);
}

#[test]
fn reduce_motion_snaps_appear_and_hover() {
    let value = Rc::new(Cell::new(0.0_f32));
    let handle = value.clone();
    let mut harness = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            motion::set_reduce_motion(ui.ctx(), true);
            let appear = motion::appear(ui.ctx(), Id::unique("appear-reduced"), 0.2);
            let hover = motion::hover(ui.ctx(), Id::unique("hover-reduced"), true, 0.1);
            handle.set(appear.min(hover));
        });
    harness.step();
    assert_eq!(value.get(), 1.0);
}

#[test]
fn reduce_motion_disables_builtin_egui_animation_time() {
    let ctx = egui::Context::default();
    danmo_ui_egui::install(&ctx);
    assert!(ctx.global_style().animation_time > 0.0);
    danmo_ui_egui::set_reduce_motion(&ctx, true);
    assert_eq!(ctx.global_style().animation_time, 0.0);
    danmo_ui_egui::set_reduce_motion(&ctx, false);
    assert!(ctx.global_style().animation_time > 0.0);
}
