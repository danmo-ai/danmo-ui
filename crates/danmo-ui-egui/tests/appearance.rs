//! Window activity, system appearance and the macOS-style component variants.

use danmo_ui_egui::core::{spec, Icon, Theme, ThemeMode};
use danmo_ui_egui::{
    follow_system_theme, follows_system_theme, install, menu_button, menu_item, menu_item_radio,
    set_inactive_window_style, set_reduce_motion, system_theme_mode, theme, window_active, AppBar,
    Button, Checkbox, IconButton, ListRow, Segmented, StackedBarChart, StackedPoint, Switch,
    TextInput, Tone, ToolbarGroup,
};
use egui::{Color32, Role, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness<'a>(mut add: impl FnMut(&mut egui::Ui) + 'a) -> Harness<'a> {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([640.0, 480.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            if !installed {
                install(ui.ctx());
                set_reduce_motion(ui.ctx(), true);
                installed = true;
            }
            add(ui);
        });
    harness.run();
    harness
}

fn rects(harness: &Harness<'_>, fill: Color32) -> Vec<egui::epaint::RectShape> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill == fill => Some(rect.clone()),
            _ => None,
        })
        .collect()
}

fn set_window_focus(harness: &mut Harness<'_>, focused: Option<bool>) {
    harness
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .focused = focused;
    harness.run();
}

#[test]
fn inactive_window_drops_emphasis_until_disabled() {
    let mut h = harness(|ui| {
        Button::primary("保存").show(ui);
        ListRow::new("收件箱")
            .icon(Icon::Folder)
            .sidebar(true)
            .selected(true)
            .show(ui);
    });
    let p = Theme::dark().palette;
    assert!(window_active(&h.ctx), "unknown focus counts as active");
    assert_eq!(rects(&h, p.contrast).len(), 1);
    assert_eq!(rects(&h, p.accent_tint).len(), 1);

    set_window_focus(&mut h, Some(false));
    assert!(!window_active(&h.ctx));
    assert!(rects(&h, p.contrast).is_empty());
    assert!(rects(&h, p.accent_tint).is_empty());
    assert_eq!(rects(&h, p.selection_inactive).len(), 1);

    set_inactive_window_style(&h.ctx, false);
    h.run();
    assert!(window_active(&h.ctx));
    assert_eq!(rects(&h, p.contrast).len(), 1);
}

#[test]
fn following_the_system_tracks_changes_until_a_theme_is_applied() {
    let mut h = harness(|ui| {
        ui.label("x");
    });
    assert_eq!(system_theme_mode(&h.ctx), None);
    assert_eq!(
        follow_system_theme(&h.ctx, ThemeMode::Light),
        ThemeMode::Light
    );
    assert!(follows_system_theme(&h.ctx));

    h.input_mut().system_theme = Some(egui::Theme::Dark);
    h.run();
    assert_eq!(theme(&h.ctx).mode, ThemeMode::Dark);
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run();
    assert_eq!(theme(&h.ctx).mode, ThemeMode::Light);

    danmo_ui_egui::apply_theme(&h.ctx, &Theme::dark());
    h.run();
    assert!(!follows_system_theme(&h.ctx));
    assert_eq!(theme(&h.ctx).mode, ThemeMode::Dark);
}

#[test]
fn toolbar_group_wraps_its_buttons() {
    let mut clicks = 0;
    {
        let mut h = harness(|ui| {
            AppBar::new("标题")
                .actions(|ui| {
                    ToolbarGroup::new("视图").show(ui, |ui| {
                        if IconButton::new(Icon::Search, "查找").show(ui).clicked() {
                            clicks += 1;
                        }
                        IconButton::new(Icon::Copy, "复制").show(ui);
                    });
                })
                .show(ui);
        });
        let group = h.get_by_role_and_label(Role::Group, "视图").rect();
        let find = h.get_by_label("查找").rect();
        let copy = h.get_by_label("复制").rect();
        assert!(group.contains_rect(find) && group.contains_rect(copy));
        assert!(copy.right() <= find.left(), "follows the trailing layout");
        assert_eq!(group.height(), spec::control::HEIGHT + 4.0);
        h.get_by_label("查找").click();
        h.run();
    }
    assert_eq!(clicks, 1);
}

#[test]
fn capsule_and_search_variants_keep_control_height() {
    let mut query = String::new();
    let mut h = harness(|ui| {
        Button::primary("开始").capsule(true).show(ui);
        TextInput::new(&mut query)
            .search(true)
            .placeholder("搜索文件")
            .show(ui);
    });
    let p = Theme::dark().palette;
    let button = &rects(&h, p.contrast)[0];
    assert_eq!(button.rect.height(), spec::control::HEIGHT);
    assert_eq!(button.corner_radius.nw, 14);
    let field = &rects(&h, p.control_fill)[0];
    assert_eq!(field.corner_radius.nw, 14);
    h.get_by_label("搜索文件").focus();
    h.run();
    h.get_by_label("搜索文件").type_text("abc");
    h.run();
    h.get_by_label("清除").click();
    h.run();
    assert!(h.query_by_label("清除").is_none());
}

#[test]
fn disabled_choices_are_untinted_and_switches_take_a_name() {
    let (mut on, mut checked) = (true, true);
    let h = harness(|ui| {
        Switch::new(&mut on, "")
            .accessible_name("自动保存")
            .enabled(false)
            .show(ui);
        Checkbox::new(&mut checked, "同步").enabled(false).show(ui);
    });
    let p = Theme::dark().palette;
    assert!(rects(&h, p.accent_fill).is_empty());
    assert!(rects(&h, p.accent_fill.gamma_multiply(0.5)).is_empty());
    let switch = h.get_by_role_and_label(Role::Switch, "自动保存").rect();
    assert_eq!(switch.width(), spec::choice::SWITCH_WIDTH);
}

#[test]
fn segmented_thumb_is_concentric_and_evenly_inset() {
    let mut value = 1;
    let h = harness(|ui| {
        Segmented::new("seg", &mut value, &[(0, "列表"), (1, "网格")]).show(ui);
    });
    let p = Theme::dark().palette;
    let track = &rects(&h, p.control_fill)[0];
    let thumb = &rects(&h, p.bg_segment)[0];
    assert_eq!(track.rect.right() - thumb.rect.right(), 2.0);
    assert_eq!(track.corner_radius.nw - thumb.corner_radius.nw, 2);
}

#[test]
fn menu_rows_are_flush_and_share_one_highlight() {
    let mut h = harness(|ui| {
        menu_button(ui, "排序", |ui| {
            menu_item(ui, "重置", None, None, true);
            menu_item_radio(ui, "名称", None, true, true);
            menu_item_radio(ui, "日期", None, false, true);
        });
    });
    h.get_by_label("排序").click();
    h.run();
    let first = h.get_by_label("重置").rect();
    let second = h.get_by_label("名称").rect();
    assert_eq!(first.bottom(), second.top());
    h.get_by_label("日期").hover();
    h.run();
    let highlight = rects(&h, Theme::dark().palette.accent_fill);
    assert_eq!(highlight.len(), 1);
    assert_eq!(highlight[0].corner_radius.nw, spec::menu::ROW_RADIUS);
}

#[test]
fn categorical_chart_renders() {
    let points = [StackedPoint::new("一").push(2.0).push(3.0)];
    let h = harness(|ui| {
        StackedBarChart::new(
            "c",
            &points,
            &[("甲", Tone::Neutral), ("乙", Tone::Neutral)],
        )
        .categorical(true)
        .show(ui);
    });
    assert!(h.query_by_role(Role::Image).is_some());
}
