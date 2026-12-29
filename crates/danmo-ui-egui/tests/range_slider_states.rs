//! Range slider keyboard, disabled-state and motion behaviour.

use danmo_ui_egui::{install, set_reduce_motion, RangeSlider, RangeValue};
use egui::{Color32, Key, Pos2, Role, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn click_at<State>(harness: &mut Harness<'_, State>, pos: Pos2) {
    harness.hover_at(pos);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run_steps(2);
}

fn thumb_pos(rect: egui::Rect, value: f64) -> Pos2 {
    let track_left = rect.left() + 10.0;
    let track_width = rect.width() - 20.0;
    Pos2::new(
        track_left + track_width * (value / 100.0) as f32,
        rect.center().y,
    )
}

fn thumb_rects<State>(harness: &Harness<'_, State>, fill: Color32) -> Vec<egui::Rect> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn arrow_keys_move_the_selected_thumb_without_crossing() {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([320.0, 120.0]).build_ui_state(
        move |ui, value: &mut RangeValue| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            RangeSlider::new(value)
                .range(0.0, 100.0)
                .step(5.0)
                .label("键盘范围")
                .show(ui);
        },
        RangeValue::new(20.0, 60.0),
    );
    harness.run_steps(2);

    let slider = harness.get_by_role(Role::Slider);
    let rect = slider.rect();
    click_at(&mut harness, thumb_pos(rect, 60.0));
    harness.get_by_role(Role::Slider).focus();
    harness.run_steps(2);
    assert!(harness.get_by_role(Role::Slider).is_focused());
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*harness.state(), RangeValue::new(20.0, 65.0));
    for _ in 0..10 {
        harness.key_press(Key::ArrowRight);
        harness.run_steps(2);
    }
    assert_eq!(
        *harness.state(),
        RangeValue::new(20.0, 100.0),
        "the end thumb must stop at the configured maximum"
    );
    for _ in 0..8 {
        harness.key_press(Key::ArrowLeft);
        harness.run_steps(2);
    }
    assert_eq!(*harness.state(), RangeValue::new(20.0, 60.0));

    click_at(&mut harness, thumb_pos(rect, 20.0));
    harness.get_by_role(Role::Slider).focus();
    harness.run_steps(2);
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(*harness.state(), RangeValue::new(15.0, 60.0));
    harness.key_press(Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(*harness.state(), RangeValue::new(20.0, 60.0));

    for _ in 0..12 {
        harness.key_press(Key::ArrowRight);
        harness.run_steps(2);
    }
    assert_eq!(
        *harness.state(),
        RangeValue::new(60.0, 60.0),
        "the start thumb must stop at the end thumb"
    );
    for _ in 0..20 {
        harness.key_press(Key::ArrowLeft);
        harness.run_steps(2);
    }
    assert_eq!(
        *harness.state(),
        RangeValue::new(0.0, 60.0),
        "the start thumb must stop at the configured minimum"
    );
}

#[test]
fn explicit_and_parent_disabled_sliders_ignore_input_and_focus() {
    #[derive(Clone, Copy)]
    struct State {
        explicit: RangeValue,
        parent: RangeValue,
    }

    let initial = State {
        explicit: RangeValue::new(20.0, 60.0),
        parent: RangeValue::new(30.0, 70.0),
    };
    let mut installed = false;
    let mut harness = Harness::builder().with_size([360.0, 180.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            RangeSlider::new(&mut state.explicit)
                .label("显式禁用")
                .enabled(false)
                .show(ui);
            ui.add_enabled_ui(false, |ui| {
                RangeSlider::new(&mut state.parent)
                    .label("父级禁用")
                    .show(ui);
            });
        },
        initial,
    );
    harness.run_steps(2);

    for (label, start_value) in [("显式禁用 20 – 60", 20.0), ("父级禁用 30 – 70", 30.0)]
    {
        let slider = harness.get_by_label(label);
        let rect = slider.rect();
        slider.click();
        slider.focus();
        harness.key_press(Key::ArrowRight);
        harness.run_steps(2);
        assert!(!harness.get_by_label(label).is_focused());

        let start = thumb_pos(rect, start_value);
        let destination = Pos2::new(rect.right() - 9.0, rect.center().y);
        harness.drag_at(start);
        harness.event(egui::Event::PointerMoved(destination));
        harness.drop_at(destination);
        harness.run_steps(2);
    }
    assert_eq!(harness.state().explicit, initial.explicit);
    assert_eq!(harness.state().parent, initial.parent);

    let palette = danmo_ui_egui::core::Theme::dark().palette;
    let surface = danmo_ui_egui::core::over(palette.track_fill, palette.bg_page);
    let thumb_fill = danmo_ui_egui::core::mix(
        palette.bg_page,
        danmo_ui_egui::core::over(palette.switch_thumb, surface),
        0.5,
    );
    assert_eq!(
        thumb_rects(&harness, thumb_fill).len(),
        2,
        "explicitly disabled thumbs use the shared pre-blended 50% treatment"
    );
    assert!(
        thumb_rects(&harness, palette.switch_thumb).is_empty(),
        "no disabled thumb keeps the enabled fill"
    );
}

#[test]
fn reduce_motion_applies_pressed_size_and_fill_immediately() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([320.0, 120.0])
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            set_reduce_motion(ui.ctx(), true);
            RangeSlider::new(&mut RangeValue::new(20.0, 60.0))
                .range(0.0, 100.0)
                .step(5.0)
                .label("减少动态")
                .show(ui);
        });
    harness.run_steps(2);

    let rect = harness.get_by_role(Role::Slider).rect();
    let start = thumb_pos(rect, 20.0);
    harness.drag_at(start);
    harness.step();

    let palette = danmo_ui_egui::core::Theme::dark().palette;
    let thumbs = thumb_rects(&harness, palette.switch_thumb);
    let pressed = thumbs
        .iter()
        .find(|knob| knob.center().distance(start) < 0.1)
        .expect("the pressed start thumb should be painted");
    assert_eq!(
        pressed.size(),
        egui::vec2(22.0, 18.0),
        "Reduce Motion jumps directly to the hover + press size"
    );
    assert!(!thumb_rects(&harness, palette.accent_pressed).is_empty());
}
