/// Arrow / Home / End target for a focusable tab strip. Consumes the key only
/// when a tab currently has focus and skips disabled tabs.
use egui::Ui;

pub(crate) fn roving_target(
    ui: &Ui,
    current: usize,
    len: usize,
    enabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let key = ui.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
            Some(egui::Key::ArrowRight)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
            Some(egui::Key::ArrowLeft)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
            Some(egui::Key::Home)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
            Some(egui::Key::End)
        } else {
            None
        }
    })?;
    let mut candidate = current;
    match key {
        egui::Key::Home => {
            for index in 0..len {
                if enabled(index) {
                    return (index != current).then_some(index);
                }
            }
            None
        }
        egui::Key::End => {
            for index in (0..len).rev() {
                if enabled(index) {
                    return (index != current).then_some(index);
                }
            }
            None
        }
        egui::Key::ArrowRight => {
            for _ in 0..len {
                candidate = (candidate + 1) % len;
                if enabled(candidate) && candidate != current {
                    return Some(candidate);
                }
            }
            None
        }
        egui::Key::ArrowLeft => {
            for _ in 0..len {
                candidate = (candidate + len - 1) % len;
                if enabled(candidate) && candidate != current {
                    return Some(candidate);
                }
            }
            None
        }
        _ => None,
    }
}
