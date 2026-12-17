//! Underline tabs, pill tabs and section tabs.

mod pill;
mod roving;
mod section;
mod underline;

pub use pill::{PillTabs, PillTabsSize};
pub use section::SectionTabs;
pub use underline::Tabs;

pub(crate) use roving::roving_target;

use egui::Ui;

use danmo_ui_core::Icon;

#[derive(Clone, Debug)]
pub struct TabItem<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub badge: Option<String>,
    pub enabled: bool,
}

impl<'a> TabItem<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            badge: None,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: impl ToString) -> Self {
        self.badge = Some(badge.to_string());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

pub(crate) fn pill_badge_size(ui: &Ui, text: &str, font: &egui::FontId) -> (f32, f32) {
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), ui.visuals().text_color())
        .size()
        .x;
    (width + 10.0, 16.0)
}
