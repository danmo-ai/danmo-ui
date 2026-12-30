//! Widget-level motion checks: animations move between frames and Reduce
//! Motion snaps straight to the settled state.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use danmo_ui_egui::{install, set_reduce_motion, Switch, TabItem, Tabs};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn changed_pixels(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    if a.dimensions() != b.dimensions() {
        return usize::MAX;
    }
    a.pixels()
        .zip(b.pixels())
        .filter(|(left, right)| {
            left.0
                .iter()
                .zip(right.0.iter())
                .any(|(l, r)| l.abs_diff(*r) > 2)
        })
        .count()
}

fn tabs_harness(reduce: bool) -> (Harness<'static, ()>, Rc<RefCell<usize>>) {
    let selected = Rc::new(RefCell::new(0usize));
    let state = selected.clone();
    let harness = Harness::builder()
        .with_size([360.0, 120.0])
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            set_reduce_motion(ui.ctx(), reduce);
            let items = [TabItem::new("A"), TabItem::new("B"), TabItem::new("C")];
            let mut current = state.borrow_mut();
            Tabs::new("motion-tabs", &mut current, &items).show(ui);
        });
    (harness, selected)
}

#[test]
fn tabs_indicator_animates_between_frames() {
    let (mut harness, selected) = tabs_harness(false);
    harness.run_steps(2);
    harness.get_by_label("B").click();
    harness.step();
    let mid = harness.render().expect("render mid");
    harness.run_steps(45);
    assert_eq!(*selected.borrow(), 1);
    let settled = harness.render().expect("render settled");
    assert!(
        changed_pixels(&mid, &settled) > 0,
        "indicator should still be moving right after the click"
    );
}

#[test]
fn tabs_indicator_snaps_under_reduce_motion() {
    let (mut harness, selected) = tabs_harness(true);
    harness.run_steps(2);
    harness.get_by_label("B").click();
    harness.run_steps(2);
    let first = harness.render().expect("render first");
    harness.run_steps(45);
    assert_eq!(*selected.borrow(), 1);
    let settled = harness.render().expect("render settled");
    assert_eq!(
        changed_pixels(&first, &settled),
        0,
        "Reduce Motion must show the settled indicator immediately"
    );
}

fn switch_harness(reduce: bool) -> (Harness<'static, ()>, Rc<Cell<bool>>) {
    let on = Rc::new(Cell::new(false));
    let state = on.clone();
    let harness = Harness::builder()
        .with_size([240.0, 80.0])
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            install(ui.ctx());
            set_reduce_motion(ui.ctx(), reduce);
            let mut value = state.get();
            if Switch::new(&mut value, "启用").show(ui).changed() {
                state.set(value);
            }
        });
    (harness, on)
}

#[test]
fn switch_thumb_animates_between_frames() {
    let (mut harness, on) = switch_harness(false);
    harness.run_steps(2);
    harness.get_by_label("启用").click();
    harness.step();
    let mid = harness.render().expect("render mid");
    harness.run_steps(40);
    assert!(on.get());
    let settled = harness.render().expect("render settled");
    assert!(
        changed_pixels(&mid, &settled) > 0,
        "switch thumb should still be moving right after the click"
    );
}

#[test]
fn switch_thumb_snaps_under_reduce_motion() {
    let (mut harness, on) = switch_harness(true);
    harness.run_steps(2);
    harness.get_by_label("启用").click();
    harness.step();
    let first = harness.render().expect("render first");
    harness.run_steps(40);
    assert!(on.get());
    let settled = harness.render().expect("render settled");
    assert_eq!(
        changed_pixels(&first, &settled),
        0,
        "Reduce Motion must snap the switch immediately"
    );
}
