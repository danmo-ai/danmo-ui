//! Keyboard-only focus rings.
//!
//! Pointer clicks may focus a control so arrows keep working, but the blue
//! ring is reserved for keyboard focus.

use egui::{Context, Event, Id, Key, Ui};

const FOCUS_VISIBLE: &str = "danmo-focus-visible";

fn state_id() -> Id {
    Id::unique(FOCUS_VISIBLE)
}

fn keyboard_focus_event(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Tab
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::Enter
                | Key::Space
                | Key::Escape,
            pressed: true,
            ..
        }
    )
}

/// Update the frame's focus-visible flag from the latest pointer and keyboard input.
pub(crate) fn sync(ctx: &Context) {
    let (pointer, keyboard) = ctx.input(|input| {
        let pointer = input.pointer.any_pressed() || input.pointer.any_click();
        let keyboard = input.events.iter().any(keyboard_focus_event);
        (pointer, keyboard)
    });
    ctx.data_mut(|data| {
        let id = state_id();
        let mut visible = data.get_temp::<bool>(id).unwrap_or(false);
        if pointer {
            visible = false;
        } else if keyboard {
            visible = true;
        }
        data.insert_temp(id, visible);
    });
}

/// Whether this focused widget should paint its focus ring.
pub fn focus_ring_visible(ui: &Ui, focused: bool) -> bool {
    ring_visible(ui, focused)
}

pub(crate) fn ring_visible(ui: &Ui, focused: bool) -> bool {
    sync(ui.ctx());
    focused
        && ui
            .ctx()
            .data(|data| data.get_temp::<bool>(state_id()))
            .unwrap_or(false)
}
