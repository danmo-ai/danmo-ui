//! egui implementation of the Danmo design system.
//!
//! All widgets read colours and metrics from `danmo-ui-core` tokens. The
//! application calls [`install`] once, then [`apply_theme`] whenever the
//! theme changes.

pub mod action_card;
pub mod app_bar;
pub mod appearance;
pub mod avatar;
pub mod button;
pub mod chart;
pub mod checkbox_group;
pub mod chip;
pub mod collapse;
pub mod color_picker;
pub mod date_time;
pub mod dialog;
pub mod drawer;
pub mod feedback;
pub(crate) mod focus;
pub mod fonts;
pub mod grid;
pub mod input;
pub mod keycap;
pub mod layout;
pub mod list;
pub mod menu;
pub mod motion;
pub mod number;
pub mod paint;
pub mod radio;
pub mod range_slider;
pub mod ribbon;
pub mod select;
pub mod skeleton;
pub mod slider;
pub mod split;
pub mod style;
pub mod table;
pub mod tabs;
pub mod toast;
pub mod tooltip;
pub mod tree;
pub mod virtual_list;

use egui::Context;

pub use action_card::ActionCard;
pub use app_bar::{AppBar, ToolbarGroup, APP_BAR_HEIGHT};
pub use appearance::{
    follow_system_theme, follows_system_theme, set_inactive_window_style, system_theme_mode,
    window_active,
};
pub use avatar::{Avatar, AvatarKind, AvatarSize};
pub use button::{Button, ButtonVariant, ControlSize, IconButton};
pub use chart::{BarChart, ChartPoint, LineChart, Sparkline, StackedBarChart, StackedPoint};
pub use checkbox_group::CheckboxGroup;
pub use chip::StatusChip;
pub use collapse::Collapse;
pub use color_picker::ColorPicker;
pub use date_time::{DateTimeField, DateTimeKind};
pub use dialog::{confirm, Dialog, DialogSize};
pub use drawer::{Drawer, DrawerSide};
pub use feedback::{
    Badge, CountBadge, DiffChanges, Notice, Progress, ProgressCircle, Spinner, StatusDot,
    TextShimmer, Tone,
};
pub use focus::focus_ring_visible;
pub use grid::{ColSpan, Row};
pub use input::{Checkbox, Field, InlineInput, Select, Switch, TextArea, TextInput};
pub use keycap::{Keycap, KeycapTone, Keycaps};
pub use layout::{
    field_row, section_header, toolbar, Card, Divider, EmptyState, Stack, StackDirection,
    WorkspacePane,
};
pub use list::ListRow;
pub use menu::{
    context_menu, menu_button, menu_group_label, menu_item, menu_item_checked, menu_item_danger,
    menu_item_radio, menu_separator, MenuButton,
};
pub use motion::{pulse_dot, reduce_motion, set_reduce_motion, spring, spring_bool};
pub use number::InputNumber;
pub use radio::RadioGroup;
pub use range_slider::{RangeSlider, RangeValue};
pub use ribbon::{
    ribbon_action, ribbon_bar, ribbon_divider, ribbon_group, ribbon_menu, ribbon_toggle,
    ribbon_toggle_enabled,
};
pub use select::Segmented;
pub use skeleton::Skeleton;
pub use slider::Slider;
pub use split::{Orientation, SplitPane};
pub use table::{Table, TableColumn};
pub use tabs::{PillTabs, PillTabsSize, SectionTabs, TabItem, Tabs};
pub use toast::ToastHost;
pub use tooltip::Tooltip;
pub use tree::{TreeItem, TreeState};
pub use virtual_list::virtual_list;

use danmo_ui_core::{TextRole, Theme};

/// Install fonts, theme and base style. Call once at startup.
pub fn install(ctx: &Context) {
    fonts::install_system_cjk_fonts(ctx);
    apply_theme(ctx, &Theme::dark());
}

/// Apply a theme to the whole context and remember it for widgets.
pub fn apply_theme(ctx: &Context, theme: &Theme) {
    appearance::stop_following(ctx);
    install_theme(ctx, theme);
}

fn install_theme(ctx: &Context, theme: &Theme) {
    let egui_theme = if theme.mode.is_dark() {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let style = style::make_style(theme);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui_theme);
    ctx.data_mut(|data| data.insert_temp(theme_id(), *theme));
    motion::sync_context(ctx);
    ctx.request_repaint();
}

/// Access the currently installed theme from a context.
pub fn theme(ctx: &Context) -> Theme {
    ctx.data(|data| data.get_temp(theme_id()))
        .unwrap_or_default()
}

/// Run `add` with widgets reading `scoped` instead of the installed theme,
/// for content drawn on a different surface such as a translucent sidebar.
pub fn with_scoped_theme<R>(
    ui: &mut egui::Ui,
    scoped: &Theme,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let outer = theme(&ctx);
    ctx.data_mut(|data| data.insert_temp(theme_id(), *scoped));
    let inner = ui
        .scope(|ui| {
            let visuals = ui.visuals_mut();
            visuals.override_text_color = Some(scoped.palette.label_primary);
            visuals.weak_text_color = Some(scoped.palette.label_placeholder);
            add(ui)
        })
        .inner;
    ctx.data_mut(|data| data.insert_temp(theme_id(), outer));
    inner
}

fn theme_id() -> egui::Id {
    egui::Id::unique("danmo-ui-theme")
}

/// Extension trait so call sites can read the theme from a `Ui` concisely.
pub trait ThemeExt {
    fn danmo_theme(&self) -> Theme;
}

impl ThemeExt for Context {
    fn danmo_theme(&self) -> Theme {
        theme(self)
    }
}

impl ThemeExt for egui::Ui {
    fn danmo_theme(&self) -> Theme {
        theme(self.ctx())
    }
}

/// Convert a theme role into a `RichText` with the right size and colour.
pub fn rich_text(
    theme: &Theme,
    role: TextRole,
    color: egui::Color32,
    text: impl Into<String>,
) -> egui::RichText {
    egui::RichText::new(text)
        .font(theme.font_id(role))
        .color(color)
}

/// Re-export the core crate under a short alias.
pub use danmo_ui_core as core;
