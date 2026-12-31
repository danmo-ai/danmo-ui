//! Browser chrome: navigation, the address field, find, and page states.
//!
//! The address field is the centre of the toolbar. Navigation stays leading,
//! page tools stay trailing, and both groups keep their place when the panel
//! narrows so the field takes whatever width is left.

use egui::Ui;

use danmo_ui_core::{spec, Icon};
use danmo_ui_egui::{
    menu_group_label, menu_item, menu_separator, theme, Button, ButtonVariant, ControlSize,
    EmptyState, IconButton, MenuButton, Notice, StatusDot, TextInput, Tone, ToolbarGroup, Tooltip,
};

use super::{address_allowed, normalize_address, WebViewPanel};

/// Actions the toolbar asked the panel to run after the row is laid out.
#[derive(Default)]
pub(super) struct ToolbarOutcome {
    pub go: bool,
    pub stop: bool,
    pub copy: bool,
    pub external: bool,
    pub toggle_find: bool,
    pub print_page: bool,
    pub zoom_request: Option<f64>,
}

impl WebViewPanel {
    /// Navigation, address, and page tools on one control row.
    pub(super) fn show_toolbar(&mut self, ui: &mut Ui) -> ToolbarOutcome {
        let mut outcome = ToolbarOutcome::default();
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_elevated)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let width = ui.available_width();
                let height = spec::control::HEIGHT + 4.0;
                let origin = ui.cursor().min;
                let row = egui::Rect::from_min_size(origin, egui::vec2(width, height));

                let mut trail = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                trail.spacing_mut().item_spacing.x = 6.0;
                self.draw_page_tools(&mut trail, &mut outcome);
                let trail_w = trail.min_rect().width();

                let mut lead = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                lead.spacing_mut().item_spacing.x = 6.0;
                self.draw_navigation(&mut lead, &mut outcome);
                let lead_w = lead.min_rect().width();

                let gap = 8.0;
                let field_left = origin.x + lead_w + gap;
                let field_right = (origin.x + width - trail_w - gap).max(field_left);
                let field_w = (field_right - field_left).max(72.0);
                let field_rect = egui::Rect::from_min_size(
                    egui::pos2(field_left, origin.y),
                    egui::vec2(field_w, height),
                );
                let mut field_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(field_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                self.draw_address(&mut field_ui, field_w, &mut outcome);

                ui.allocate_rect(row, egui::Sense::hover());
            });

        let rect = ui.min_rect();
        ui.painter().hline(
            rect.x_range(),
            ui.cursor().top(),
            egui::Stroke::new(1.0, theme.palette.border_hairline),
        );
        if self.loading {
            let y = ui.cursor().top();
            ui.painter().hline(
                rect.x_range(),
                y,
                egui::Stroke::new(2.0, theme.palette.accent),
            );
            ui.ctx().request_repaint();
        }
        outcome
    }

    fn draw_navigation(&mut self, ui: &mut Ui, outcome: &mut ToolbarOutcome) {
        let has_view = self.view.is_some();
        ToolbarGroup::new("页面导航").show(ui, |ui| {
            if IconButton::new(Icon::ChevronLeft, "后退")
                .tooltip_above()
                .enabled(has_view && self.history.len() > 1)
                .show(ui)
                .clicked()
            {
                self.back();
            }
            if IconButton::new(Icon::ChevronRight, "前进")
                .tooltip_above()
                .enabled(has_view && !self.forward.is_empty())
                .show(ui)
                .clicked()
            {
                self.forward();
            }
            if self.loading {
                if IconButton::new(Icon::Stop, "停止加载")
                    .tooltip_above()
                    .show(ui)
                    .clicked()
                {
                    outcome.stop = true;
                }
            } else if IconButton::new(Icon::Refresh, "刷新")
                .tooltip_above()
                .enabled(has_view)
                .show(ui)
                .clicked()
            {
                self.loading = true;
                self.run_script("location.reload()");
            }
        });
    }

    fn draw_page_tools(&mut self, ui: &mut Ui, outcome: &mut ToolbarOutcome) {
        let has_view = self.view.is_some();
        let can_annotate = has_view && !self.address.is_empty() && self.address != "about:blank";
        // Right-to-left: the menu is the trailing edge, then selection, then find.
        ToolbarGroup::new("页面工具").show(ui, |ui| {
            MenuButton::new("浏览器操作")
                .icon_only(true)
                .tooltip_above()
                .show(ui, |ui| {
                    if menu_item(ui, "复制网址", Some(Icon::Copy), None, true).clicked() {
                        outcome.copy = true;
                    }
                    if menu_item(
                        ui,
                        "在系统浏览器中打开",
                        Some(Icon::ExternalLink),
                        None,
                        true,
                    )
                    .clicked()
                    {
                        outcome.external = true;
                    }
                    if menu_item(ui, "打印页面", Some(Icon::FileText), None, has_view).clicked()
                    {
                        outcome.print_page = true;
                    }
                    menu_separator(ui);
                    menu_group_label(ui, &format!("页面缩放 · {:.0}%", self.zoom * 100.0));
                    if menu_item(ui, "放大", None, None, true).clicked() {
                        outcome.zoom_request = Some((self.zoom + 0.1).min(3.0));
                    }
                    if menu_item(ui, "缩小", None, None, true).clicked() {
                        outcome.zoom_request = Some((self.zoom - 0.1).max(0.5));
                    }
                    if menu_item(ui, "重置缩放", None, None, true).clicked() {
                        outcome.zoom_request = Some(1.0);
                    }
                });
            if IconButton::new(Icon::Pointer, "批注元素")
                .tooltip_above()
                .selected(self.picking || self.picked.is_some())
                .enabled(can_annotate)
                .show(ui)
                .clicked()
            {
                if self.picking || self.picked.is_some() {
                    self.annotation_draft.clear();
                    self.set_picking(false);
                } else {
                    self.set_picking(true);
                }
            }
            if IconButton::new(Icon::Search, "页面内查找")
                .tooltip_above()
                .selected(self.find_open)
                .show(ui)
                .clicked()
            {
                outcome.toggle_find = true;
            }
        });
    }

    fn draw_address(&mut self, ui: &mut Ui, width: f32, outcome: &mut ToolbarOutcome) {
        let theme = theme(ui.ctx());
        let (icon, tip, color) = if self.address.starts_with("https://") {
            (Icon::Lock, "安全连接 · HTTPS", theme.palette.success)
        } else if self.address.starts_with("http://") {
            (Icon::Alert, "未加密连接 · HTTP", theme.palette.warning)
        } else {
            (Icon::File, "本地或内嵌页面", theme.palette.label_tertiary)
        };
        // TextInput returns the inner text response, whose left edge is past
        // the leading icon. Anchor the site mark on the field origin instead.
        let field_origin = ui.cursor().min;
        let field = TextInput::new(&mut self.address)
            .icon(icon)
            .placeholder("输入网址")
            .accessible_name("浏览器地址")
            .clearable(false)
            .width(width)
            .show(ui);
        // The shared field draws its icon in the neutral label colour. Repaint
        // the site mark so HTTPS, HTTP and local pages stay distinguishable.
        let site = egui::Rect::from_center_size(
            egui::Pos2::new(
                field_origin.x + spec::field::INSET_X + spec::control::ICON / 2.0,
                field_origin.y + spec::control::HEIGHT / 2.0,
            ),
            egui::Vec2::splat(spec::control::ICON),
        );
        icon.paint(ui.painter(), site, color);
        let site_zone = egui::Rect::from_min_size(
            field_origin,
            egui::vec2(
                spec::field::INSET_X + spec::control::ICON + spec::field::ICON_GAP,
                spec::control::HEIGHT,
            ),
        );
        if ui.rect_contains_pointer(site_zone) {
            Tooltip::new(tip).above().show(&field);
        }
        if self.focus_address {
            field.request_focus();
            self.focus_address = false;
        }
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            outcome.go = true;
        }
    }

    pub(super) fn show_find_bar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let mut query = self.find_query.clone();
        let mut changed = false;
        let mut toggle_case = false;
        let mut next = false;
        let mut previous = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let reserved = 168.0;
                    let field_w = (ui.available_width() - reserved).clamp(96.0, 360.0);
                    let response = TextInput::new(&mut query)
                        .placeholder("在页面中查找…")
                        .accessible_name("页面内查找")
                        .icon(Icon::Search)
                        .width(field_w)
                        .show(ui);
                    if self.find_focus {
                        response.request_focus();
                        self.find_focus = false;
                    }
                    if response.changed() {
                        changed = true;
                    }
                    let (enter, escape, shift) = ui.input(|input| {
                        (
                            input.key_pressed(egui::Key::Enter),
                            input.key_pressed(egui::Key::Escape),
                            input.modifiers.shift,
                        )
                    });
                    if enter && response.has_focus() {
                        if shift {
                            previous = true;
                        } else {
                            next = true;
                        }
                    }
                    if escape {
                        close = true;
                    }
                    if !self.find_query.is_empty() {
                        let label = if self.find_total == 0 {
                            "无匹配".to_owned()
                        } else {
                            format!("{}/{}", self.find_current + 1, self.find_total)
                        };
                        ui.label(
                            egui::RichText::new(label)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                    if Button::new("Aa")
                        .size(ControlSize::Small)
                        .selected(self.find_case_sensitive)
                        .show(ui)
                        .clicked()
                    {
                        toggle_case = true;
                    }
                    if IconButton::new(Icon::ChevronUp, "上一个匹配")
                        .size(ControlSize::Small)
                        .tooltip_above()
                        .enabled(self.find_total > 0)
                        .show(ui)
                        .clicked()
                    {
                        previous = true;
                    }
                    if IconButton::new(Icon::ChevronDown, "下一个匹配")
                        .size(ControlSize::Small)
                        .tooltip_above()
                        .enabled(self.find_total > 0)
                        .show(ui)
                        .clicked()
                    {
                        next = true;
                    }
                    if IconButton::new(Icon::Close, "关闭查找")
                        .size(ControlSize::Small)
                        .tooltip_above()
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        if changed {
            self.find_query = query;
            self.find_current = 0;
            self.find_total = 0;
            self.run_find_query(ui.ctx());
        }
        if toggle_case {
            self.find_case_sensitive = !self.find_case_sensitive;
            self.find_current = 0;
            self.find_total = 0;
            if !self.find_query.is_empty() {
                self.run_find_query(ui.ctx());
            }
        }
        if next {
            if self.find_total == 0 {
                self.run_find_query(ui.ctx());
            } else {
                self.run_find_step(ui.ctx(), 1);
            }
        } else if previous {
            if self.find_total == 0 {
                self.run_find_query(ui.ctx());
            } else {
                self.run_find_step(ui.ctx(), -1);
            }
        }
        if close {
            self.close_find();
        }
    }

    /// In-page selection is on, and the note editor is not open yet.
    pub(super) fn show_pick_banner(&mut self, ui: &mut Ui) {
        if !self.picking || self.picked.is_some() {
            return;
        }
        let theme = theme(ui.ctx());
        let mut cancel = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    StatusDot::new(Tone::Accent).halo(false).show(ui);
                    ui.label(
                        egui::RichText::new("点击页面中的元素")
                            .font(theme.font_id(danmo_ui_core::TextRole::Nav))
                            .color(theme.palette.label_primary),
                    );
                    ui.label(
                        egui::RichText::new("Esc 取消")
                            .font(theme.small_font())
                            .color(theme.palette.label_tertiary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::new("取消选择")
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                });
            });
        if cancel {
            self.set_picking(false);
        }
    }

    pub(super) fn show_notices(&mut self, ui: &mut Ui) {
        if let Some(notice) = &self.notice {
            Notice::info("浏览器提示").body(notice.as_str()).show(ui);
        }
        if let Some(error) = &self.script_error {
            Notice::danger("页面脚本执行失败")
                .body(error.as_str())
                .show(ui);
        }
    }

    /// Failure page. Returns true when the panel should stop before the web view.
    pub(super) fn show_failure(&mut self, ui: &mut Ui) -> bool {
        let Some(error) = self.error.clone() else {
            return false;
        };
        self.placeholder = None;
        let rect = ui.available_rect_before_wrap();
        ui.allocate_exact_size(rect.size(), egui::Sense::hover());
        let mut retry = false;
        let mut open_external = false;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
            |ui| {
                if EmptyState::new(Icon::Alert, "无法打开页面")
                    .description(&error)
                    .action("重试加载")
                    .show(ui)
                    .is_some_and(|response| response.clicked())
                {
                    retry = true;
                }
                if address_allowed(&self.address) {
                    ui.add_space(8.0);
                    if Button::new("在系统浏览器中打开")
                        .icon(Icon::ExternalLink)
                        .variant(ButtonVariant::Secondary)
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        open_external = true;
                    }
                }
            },
        );
        if retry {
            let address = normalize_address(&self.address);
            if !address.is_empty() && address_allowed(&address) {
                self.navigate(address);
            }
        }
        if open_external {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(self.address.clone()));
        }
        true
    }

    /// Blank start page. Returns true when the panel should stop before the web view.
    pub(super) fn show_blank(&mut self, ui: &mut Ui) -> bool {
        // Inline HTML has no address, but it is still a page to show.
        if matches!(self.page, super::Page::Html(_)) {
            return false;
        }
        if !(self.address.is_empty() || self.address == "about:blank") {
            return false;
        }
        let rect = ui.available_rect_before_wrap();
        ui.allocate_exact_size(rect.size(), egui::Sense::hover());
        let mut focus = false;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
            |ui| {
                if EmptyState::new(Icon::ExternalLink, "输入网址开始浏览")
                    .description("支持 HTTPS、本地文件和内嵌 HTML。")
                    .action("输入网址")
                    .show(ui)
                    .is_some_and(|response| response.clicked())
                {
                    focus = true;
                }
            },
        );
        if focus {
            self.focus_address = true;
        }
        self.placeholder = None;
        true
    }

    /// Focus the address field on the next pass. Bound to the platform command
    /// key and L, matching a desktop browser.
    pub fn focus_address(&mut self) {
        self.focus_address = true;
    }
}
