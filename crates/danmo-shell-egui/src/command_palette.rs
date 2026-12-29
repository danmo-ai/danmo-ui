//! Spotlight-style command palette.

use egui::{CornerRadius, Id, Key, Modifiers, Ui, Vec2};

use danmo_ui_core::{spec, CommandId, CommandRegistry, Elevation, Icon, Keybinding, TextRole};
use danmo_ui_egui::{motion, paint, rich_text, theme};

#[derive(Clone, Debug, Default)]
pub struct CommandPaletteState {
    pub open: bool,
    query: String,
    selected: usize,
    just_opened: bool,
}

impl CommandPaletteState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.just_opened = true;
            self.query.clear();
            self.selected = 0;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
}

pub struct CommandPalette<'a> {
    state: &'a mut CommandPaletteState,
}

impl<'a> CommandPalette<'a> {
    pub fn new(state: &'a mut CommandPaletteState) -> Self {
        Self { state }
    }

    /// Show the palette. Returns the command chosen this frame, if any.
    pub fn show(self, ctx: &egui::Context, registry: &CommandRegistry) -> Option<CommandId> {
        let fade_id = Id::unique("danmo-command-palette-fade");
        let previous_focus_key = fade_id.with("previous-focus");
        let was_open_key = fade_id.with("was-open");
        let search_id_key = fade_id.with("search-id");
        let restore_key = fade_id.with("restore-focus");
        let was_open = ctx
            .data(|data| data.get_temp::<bool>(was_open_key))
            .unwrap_or(false);
        let theme = theme(ctx);
        // Keep rendering while the close transition settles. Focus returns only
        // after the modal has actually left the screen, and only if the command
        // did not already move focus somewhere else.
        let fade = motion::ease_bool(ctx, fade_id, self.state.open, theme.motion.overlay);
        if !self.state.open && fade <= 0.0 {
            if was_open {
                let previous = ctx
                    .data(|data| data.get_temp::<Option<Id>>(previous_focus_key))
                    .flatten();
                let restore = ctx
                    .data(|data| data.get_temp::<bool>(restore_key))
                    .unwrap_or(true);
                let search_id = ctx.data(|data| data.get_temp::<Id>(search_id_key));
                let current = ctx.memory(|memory| memory.focused());
                let palette_still_holds_focus = match (current, search_id) {
                    (None, _) => true,
                    (Some(current), Some(search_id)) => current == search_id,
                    (Some(current), None) => previous == Some(current),
                };
                if restore && palette_still_holds_focus {
                    if let Some(previous) = previous {
                        ctx.memory_mut(|memory| memory.request_focus(previous));
                    }
                }
                ctx.data_mut(|data| {
                    data.insert_temp(was_open_key, false);
                    data.insert_temp(previous_focus_key, None::<Id>);
                    data.remove::<Id>(search_id_key);
                    data.remove::<bool>(restore_key);
                });
            }
            return None;
        }
        if self.state.open && !was_open {
            let previous = ctx.memory(|memory| memory.focused());
            ctx.data_mut(|data| {
                data.insert_temp(previous_focus_key, previous);
                data.insert_temp(was_open_key, true);
            });
        }

        let mut step: i32 = 0;
        let mut jump_end = false;
        let mut jump_home = false;
        let mut activate = false;
        let mut close = false;
        if self.state.open {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    step = 1;
                }
                if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    step = -1;
                }
                if input.consume_key(Modifiers::NONE, Key::Home) {
                    jump_home = true;
                }
                if input.consume_key(Modifiers::NONE, Key::End) {
                    jump_end = true;
                }
                if input.consume_key(Modifiers::NONE, Key::Enter) {
                    activate = true;
                }
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    close = true;
                }
            });
        }

        let results: Vec<_> = registry
            .search(&self.state.query)
            .into_iter()
            .take(12)
            .collect();
        if results.is_empty() || jump_home {
            self.state.selected = 0;
        } else if jump_end {
            self.state.selected = results.len() - 1;
        } else {
            let len = results.len() as i32;
            self.state.selected = ((self.state.selected as i32 + step).rem_euclid(len)) as usize;
        }

        let mut chosen = None;
        if activate {
            if let Some(command) = results.get(self.state.selected) {
                chosen = Some(command.id.clone());
                close = true;
            }
        }
        if close {
            self.state.open = false;
            // Escape restores the opener. A chosen command keeps whatever focus it sets.
            ctx.data_mut(|data| data.insert_temp(restore_key, chosen.is_none()));
        }

        let frame = paint::elevated_frame(&theme, Elevation::Modal, theme.radius.dialog)
            .inner_margin(egui::Margin::same(8))
            .multiply_with_opacity(fade);
        let inner_radius = CornerRadius::same(spec::radius::concentric(
            theme.radius.dialog,
            8,
            spec::radius::SMALL,
        ));
        let mut modal = egui::Modal::new(Id::unique("danmo-command-palette"))
            .frame(egui::Frame::NONE)
            .backdrop_color(theme.palette.scrim.gamma_multiply(fade));
        modal.area = egui::Modal::default_area(Id::unique("danmo-command-palette-area"))
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 110.0));

        let palette_open = self.state.open;
        let mut paint_palette = |ui: &mut Ui| {
            paint::show_elevated(ui, frame, &theme, Elevation::Modal, fade, |ui| {
                ui.set_opacity(fade);
                if !self.state.open {
                    ui.disable();
                }
                ui.set_width(560.0_f32.min(ctx.content_rect().width() - 48.0).max(240.0));
                let search_id = ui.make_persistent_id("danmo-command-palette-search");
                ctx.data_mut(|data| data.insert_temp(search_id_key, search_id));
                let just_opened = self.state.just_opened;
                let search_frame = egui::Frame::new()
                    .fill(theme.palette.control_fill)
                    .corner_radius(inner_radius)
                    .inner_margin(egui::Margin::symmetric(10, 8));
                search_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (slot, _) = ui.allocate_exact_size(
                            Vec2::splat(spec::control::ICON),
                            egui::Sense::hover(),
                        );
                        Icon::Search.paint(ui.painter(), slot, theme.palette.label_tertiary);
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.state.query)
                                .id(search_id)
                                .frame(egui::Frame::NONE)
                                .hint_text("搜索命令…")
                                .desired_width(f32::INFINITY)
                                .margin(Vec2::ZERO)
                                .text_color(theme.palette.label_primary)
                                .font(theme.font_id(TextRole::Body)),
                        );
                        if just_opened {
                            response.request_focus();
                            self.state.just_opened = false;
                        }
                    });
                });
                ui.add_space(6.0);

                if results.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_tertiary,
                            "没有匹配的命令",
                        ));
                    });
                    ui.add_space(18.0);
                } else {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (index, command) in results.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Sense::click(),
                        );
                        // A resting pointer must not override keyboard selection.
                        let pointer_moved =
                            ui.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
                        if self.state.open && response.hovered() && pointer_moved {
                            self.state.selected = index;
                        }
                        let selected = index == self.state.selected;
                        let selected_t = motion::toggle(
                            ui.ctx(),
                            response.id.with("selected"),
                            selected,
                            theme.motion.control,
                        );
                        if selected_t > 0.0 {
                            ui.painter().rect_filled(
                                rect,
                                inner_radius,
                                theme.palette.accent_tint.gamma_multiply(selected_t),
                            );
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                inner_radius,
                                theme.palette.surface_inset_hover,
                            );
                        }
                        let mut x = rect.left() + 10.0;
                        Icon::Command.paint(
                            ui.painter(),
                            egui::Rect::from_center_size(
                                egui::Pos2::new(x + 7.0, rect.center().y),
                                Vec2::splat(13.0),
                            ),
                            if selected {
                                theme.palette.accent
                            } else {
                                theme.palette.label_tertiary
                            },
                        );
                        x += 24.0;
                        let galley = ui.painter().layout_no_wrap(
                            command.title.clone(),
                            theme.font_id(TextRole::Body),
                            theme.palette.label_primary,
                        );
                        ui.painter().galley(
                            egui::Pos2::new(x, rect.center().y - galley.size().y / 2.0),
                            galley,
                            theme.palette.label_primary,
                        );
                        let mut right = rect.right() - 10.0;
                        if let Some(shortcut) = command.shortcut {
                            right = draw_shortcut(ui, shortcut, right, rect.center().y);
                        }
                        if let Some(category) = &command.category {
                            let galley = ui.painter().layout_no_wrap(
                                category.clone(),
                                theme.font_id(TextRole::Caption),
                                if selected {
                                    theme.palette.label_secondary
                                } else {
                                    theme.palette.label_tertiary
                                },
                            );
                            ui.painter().galley(
                                egui::Pos2::new(
                                    right - galley.size().x,
                                    rect.center().y - galley.size().y / 2.0,
                                ),
                                galley,
                                if selected {
                                    theme.palette.label_secondary
                                } else {
                                    theme.palette.label_tertiary
                                },
                            );
                        }
                        if response.clicked() {
                            chosen = Some(command.id.clone());
                            self.state.open = false;
                            ctx.data_mut(|data| data.insert_temp(restore_key, false));
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                selected,
                                command.title.clone(),
                            )
                        });
                    }
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(rich_text(
                        &theme,
                        TextRole::Caption,
                        theme.palette.label_tertiary,
                        "↑↓ 选择   Enter 执行   Esc 关闭",
                    ));
                });
            });
        };

        if palette_open {
            let modal = modal.show(ctx, |ui| paint_palette(ui));
            if self.state.open && modal.backdrop_response.clicked() {
                self.state.open = false;
                ctx.data_mut(|data| data.insert_temp(restore_key, true));
            }
        } else {
            // Release the modal lock while the palette fades out so a chosen
            // command can move focus before the exit finishes.
            if let Some(search_id) = ctx.data(|data| data.get_temp::<Id>(search_id_key)) {
                ctx.memory_mut(|memory| memory.surrender_focus(search_id));
            }
            egui::Area::new(Id::unique("danmo-command-palette-exit"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 110.0))
                .interactable(false)
                .show(ctx, |ui| paint_palette(ui));
        }
        chosen
    }
}

fn draw_shortcut(ui: &Ui, shortcut: Keybinding, right: f32, center_y: f32) -> f32 {
    let theme = theme(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        shortcut.current_platform(),
        theme.font_id(TextRole::Caption),
        theme.palette.label_secondary,
    );
    let width = galley.size().x + 10.0;
    let chip = egui::Rect::from_min_size(
        egui::Pos2::new(right - width, center_y - 9.0),
        Vec2::new(width, 18.0),
    );
    ui.painter().rect_filled(
        chip,
        CornerRadius::same(theme.radius.xs),
        theme.palette.control_fill,
    );
    ui.painter().galley(
        egui::Pos2::new(
            chip.center().x - galley.size().x / 2.0,
            chip.center().y - galley.size().y / 2.0,
        ),
        galley,
        theme.palette.label_secondary,
    );
    chip.left() - 8.0
}
