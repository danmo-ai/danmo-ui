//! Element selection notes, and the prompt handed back to the host composer.

use egui::{RichText, Ui};

use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{
    theme, Badge, Button, ButtonVariant, Card, ControlSize, IconButton, TextInput, Tone, Tooltip,
};

use super::{Annotation, ElementPick, WebViewPanel};

impl WebViewPanel {
    /// Per-annotation quick intents: the modification the person most often
    /// wants, one click away from an empty draft.
    const ANNOTATION_INTENTS: &'static [(&'static str, &'static str)] = &[
        ("改文案", "修改可见文案"),
        ("加间距", "加大间距 / 内边距"),
        ("改颜色", "颜色调整为与周围一致"),
        ("对齐", "与相邻元素对齐并统一尺寸"),
    ];

    pub(super) fn can_annotate_page(&self) -> bool {
        !self.address.is_empty() && self.address != "about:blank"
    }

    fn commit_draft(&mut self, pick: ElementPick) {
        let note = self.annotation_draft.trim().to_owned();
        if note.is_empty() {
            return;
        }
        self.annotations.push(Annotation {
            id: self.next_annotation_id,
            url: self.address.clone(),
            pick,
            note,
        });
        self.next_annotation_id += 1;
        self.annotation_draft.clear();
        self.picked = None;
    }

    pub(super) fn annotation_editor(&mut self, ui: &mut Ui) {
        let Some(pick) = self.picked.clone() else {
            return;
        };
        let theme = theme(ui.ctx());
        let caption = theme.font_id(TextRole::Caption);
        let mut save = false;
        let mut send = false;
        let mut cancel = false;
        let mut intent: Option<&'static str> = None;
        Card::new().padding(12.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("批注所选元素")
                        .font(theme.font_id(TextRole::Nav))
                        .color(theme.palette.label_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if IconButton::new(Icon::Close, "取消批注")
                        .size(ControlSize::Small)
                        .tooltip_above()
                        .show(ui)
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });

            ui.horizontal(|ui| {
                Badge::new(pick.label.as_str())
                    .tone(Tone::Accent)
                    .bordered(false)
                    .show(ui);
                if !pick.text.is_empty() {
                    let quote = format!("\u{201c}{}\u{201d}", pick.text);
                    ui.add(
                        egui::Label::new(
                            RichText::new(quote)
                                .font(caption.clone())
                                .color(theme.palette.label_secondary),
                        )
                        .truncate(),
                    );
                }
            });

            let selector_text = if pick.selector.is_empty() {
                pick.label.as_str()
            } else {
                pick.selector.as_str()
            };
            let selector = ui.add(
                egui::Label::new(
                    RichText::new(selector_text)
                        .font(theme.font_id(TextRole::MonoSmall))
                        .color(theme.palette.label_tertiary),
                )
                .truncate(),
            );
            Tooltip::new(selector_text).above().show(&selector);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (label, phrase) in Self::ANNOTATION_INTENTS {
                    if Button::new(label)
                        .variant(ButtonVariant::Secondary)
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        intent = Some(phrase);
                    }
                }
            });

            let draft = TextInput::new(&mut self.annotation_draft)
                .multiline(3)
                .placeholder("写下想怎么改…")
                .accessible_name("批注内容")
                .id_salt("danmo-webview-annotation-draft")
                .show(ui);
            if self.focus_draft {
                draft.request_focus();
                self.focus_draft = false;
            }

            let ready = !self.annotation_draft.trim().is_empty();
            ui.horizontal_wrapped(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Button::primary("填入输入框")
                        .size(ControlSize::Small)
                        .enabled(ready)
                        .tooltip("保存并填入输入框，⌘⇧↵")
                        .show(ui)
                        .clicked()
                    {
                        send = true;
                    }
                    if Button::new("保存批注")
                        .variant(ButtonVariant::Secondary)
                        .size(ControlSize::Small)
                        .enabled(ready)
                        .tooltip("保存并继续选择")
                        .show(ui)
                        .clicked()
                    {
                        save = true;
                    }
                    if Button::new("取消")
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

        if let Some(phrase) = intent {
            let draft = self.annotation_draft.trim_end().to_owned();
            self.annotation_draft = if draft.is_empty() {
                format!("{phrase}：")
            } else {
                format!("{draft}；{phrase}：")
            };
            self.focus_draft = true;
        }

        let (command, shift, submit, escape) = ui.input(|input| {
            (
                input.modifiers.command,
                input.modifiers.shift,
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let ready = !self.annotation_draft.trim().is_empty();
        if escape {
            cancel = true;
        } else if command && submit && ready {
            if shift {
                send = true;
            } else {
                save = true;
            }
        }

        if send {
            self.commit_draft(pick);
            self.pending_send = Some(self.annotation_prompt());
            self.set_picking(false);
        } else if save {
            self.commit_draft(pick);
            // Stay in selection so the next element can be noted without
            // arming the picker again.
            if self.can_annotate_page() {
                self.set_picking(true);
            } else {
                self.set_picking(false);
            }
        } else if cancel {
            self.annotation_draft.clear();
            self.set_picking(false);
        }
        ui.add_space(8.0);
    }

    pub(super) fn annotation_list(&mut self, ui: &mut Ui) {
        if self.annotations.is_empty() || self.picked.is_some() {
            return;
        }
        let theme = theme(ui.ctx());
        let caption = theme.font_id(TextRole::Caption);
        let mut remove = None;
        let mut send = false;
        let mut again = false;
        let mut hovered: Option<usize> = None;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} 条批注", self.annotations.len()))
                    .font(theme.font_id(TextRole::Nav))
                    .color(theme.palette.label_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Button::primary("填入输入框")
                    .size(ControlSize::Small)
                    .show(ui)
                    .clicked()
                {
                    send = true;
                }
                if Button::new("继续选择")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .enabled(self.can_annotate_page())
                    .show(ui)
                    .clicked()
                {
                    again = true;
                }
            });
        });
        ui.add_space(4.0);

        let list_height = (ui.available_height() * 0.42).clamp(72.0, 196.0);
        egui::ScrollArea::vertical()
            .id_salt("danmo-webview-annotations")
            .max_height(list_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (index, annotation) in self.annotations.iter().enumerate() {
                    let width = ui.available_width();
                    let (rect, row) =
                        ui.allocate_exact_size(egui::Vec2::new(width, 52.0), egui::Sense::hover());
                    if row.hovered() {
                        hovered = Some(annotation.id);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(theme.radius.button),
                        if row.hovered() {
                            theme.palette.surface_inset
                        } else {
                            theme.palette.bg_page
                        },
                    );
                    let mut content = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    content.spacing_mut().item_spacing.y = 2.0;
                    content.horizontal(|ui| {
                        Badge::new(format!("{}", index + 1)).show(ui);
                        ui.add(
                            egui::Label::new(
                                RichText::new(annotation.pick.label.as_str())
                                    .font(caption.clone())
                                    .color(theme.palette.label_secondary),
                            )
                            .truncate(),
                        );
                        let delete_label = format!("删除第 {} 条批注", index + 1);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if IconButton::new(Icon::Trash, delete_label.as_str())
                                .size(ControlSize::Small)
                                .tooltip_above()
                                .show(ui)
                                .clicked()
                            {
                                remove = Some(annotation.id);
                            }
                        });
                    });
                    content.add(
                        egui::Label::new(
                            RichText::new(annotation.note.as_str())
                                .font(theme.font_id(TextRole::Body))
                                .color(theme.palette.label_primary),
                        )
                        .truncate(),
                    );
                    ui.add_space(4.0);
                }
            });
        ui.add_space(4.0);

        if let Some(id) = remove {
            self.remove_annotation(id);
        }
        if send {
            self.pending_send = Some(self.annotation_prompt());
        }
        if again {
            self.set_picking(true);
        }
        self.highlight_annotation(hovered);
    }

    /// The annotation list as a prompt for the host composer.
    pub(crate) fn annotation_prompt(&self) -> String {
        let mut lines = vec!["请按以下元素批注修改页面：".to_owned()];
        let mut page = "";
        for (index, annotation) in self.annotations.iter().enumerate() {
            if annotation.url != page {
                page = annotation.url.as_str();
                lines.push(format!("页面: {page}"));
            }
            let target = if annotation.pick.selector.is_empty() {
                annotation.pick.label.as_str()
            } else {
                annotation.pick.selector.as_str()
            };
            lines.push(format!(
                "{}. `{target}` ({}) — {}",
                index + 1,
                annotation.pick.label,
                annotation.note
            ));
            if !annotation.pick.text.is_empty() {
                lines.push(format!("   文本: 「{}」", annotation.pick.text));
            }
        }
        lines.join("\n")
    }

    /// Ring the annotation's element in the page while its row is hovered.
    fn highlight_annotation(&mut self, mut hovered: Option<usize>) {
        if self.picking || self.picked.is_some() {
            hovered = None;
        }
        if hovered == self.shown_annotation {
            return;
        }
        self.shown_annotation = hovered;
        if self.view.is_none() {
            return;
        }
        let script = hovered
            .and_then(|id| self.annotations.iter().find(|item| item.id == id))
            .and_then(|annotation| serde_json::to_string(&annotation.pick.selector).ok())
            .map(|selector| {
                format!("window.__danmoHighlight && window.__danmoHighlight({selector}, false);")
            })
            .unwrap_or_else(|| {
                "window.__danmoClearHighlight && window.__danmoClearHighlight();".to_owned()
            });
        self.run_script(&script);
    }
}
