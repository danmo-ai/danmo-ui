//! Settings for the translucent sidebar.

use danmo_ui_core::{material::MIN_CONTRAST, SidebarMaterial, TextRole, Theme};
use danmo_ui_egui::{rich_text, Card, Divider, Segmented, Slider, Switch};
use egui::{ScrollArea, Ui};

use crate::{Demo, Source, Wallpaper, MATERIAL_TITLE};

impl Demo {
    pub(crate) fn material_page(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        material: SidebarMaterial,
        docked: bool,
    ) {
        let p = &theme.palette;
        let note = |ui: &mut Ui, text: &str| {
            ui.label(rich_text(theme, TextRole::Caption, p.label_secondary, text));
        };
        ScrollArea::vertical()
            .id_salt("content-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(theme.spacing.lg as i8))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(theme.spacing.reading_width));
                        ui.label(rich_text(
                            theme,
                            TextRole::Display,
                            p.label_primary,
                            MATERIAL_TITLE,
                        ));
                        ui.label(rich_text(
                            theme,
                            TextRole::Prose,
                            p.label_secondary,
                            "实验性的半透明侧栏，内容区保持不透明。",
                        ));
                        ui.add_space(theme.spacing.md);
                        Card::new().title("材质设置").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = theme.spacing.ms;
                            if let Some(native) = self.native {
                                let options = [
                                    (Source::Native, native),
                                    (Source::Simulated, "模拟背景"),
                                ];
                                Segmented::new("source", &mut self.source, &options).show(ui);
                            } else {
                                note(ui, "当前环境没有可用的系统材质，这里用内置壁纸模拟窗口后面的桌面。");
                            }
                            if self.source == Source::Simulated {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = theme.spacing.xs;
                                    ui.label(rich_text(
                                        theme,
                                        TextRole::Caption,
                                        p.label_secondary,
                                        "背景",
                                    ));
                                    ui.horizontal_wrapped(|ui| {
                                        for (wallpaper, label) in Wallpaper::ALL {
                                            if danmo_ui_egui::Button::new(label)
                                                .selected(self.wallpaper == wallpaper)
                                                .show(ui)
                                                .clicked()
                                            {
                                                self.wallpaper = wallpaper;
                                            }
                                        }
                                    });
                                    note(ui, "拖动顶栏可以移动窗口，观察背景变化。");
                                });
                            }
                            Slider::new(&mut self.strength)
                                .range(0.0, 100.0)
                                .step(5.0)
                                .label("通透程度")
                                .enabled(!self.reduce_transparency)
                                .show(ui);
                            Divider::tight().show(ui);
                            Switch::new(&mut self.reduce_transparency, "降低透明度")
                                .description("回到现行的不透明侧栏。")
                                .show(ui);
                            let translucent = self.translucent();
Switch::new(&mut self.tuned_ink, "为材质调整文字颜色")
                                .description("关闭后沿用原配色，便于对比。")
                                .enabled(translucent)
                                .show(ui);
                        });
                        ui.add_space(theme.spacing.md);
                        Card::new().title("文字对比度").show(ui, |ui| {
                            if let Some(ratio) = self.worst_contrast {
                                let (verdict, color) = if ratio >= MIN_CONTRAST {
                                    ("达到 4.5:1", p.success)
                                } else {
                                    ("低于 4.5:1", p.danger)
                                };
                                ui.horizontal(|ui| {
                                    ui.label(rich_text(
                                        theme,
                                        TextRole::Title,
                                        p.label_primary,
                                        format!("{:.1}:1", (ratio * 10.0).floor() / 10.0),
                                    ));
                                    ui.label(rich_text(theme, TextRole::Nav, color, verdict));
                                });
                                note(ui, "三级文字在当前侧栏最不利位置上的对比度。");
                            } else if !docked {
                                note(ui, "半透明效果只在侧栏停靠时显示。");
                            } else if self.translucent() {
                                note(
                                    ui,
                                    &format!(
                                        "系统材质的实际颜色无法读取，对比度需要目测。叠加的底色不透明度为 {:.0}%。",
                                        f32::from(material.native_tint().a()) / 2.55
                                    ),
                                );
                            } else {
                                let ratio =
                                    SidebarMaterial::min_text_contrast(theme, p.bg_elevated);
                                ui.label(rich_text(
                                    theme,
                                    TextRole::Title,
                                    p.label_primary,
                                    format!("{:.1}:1", (ratio * 10.0).floor() / 10.0),
                                ));
                            }
                        });
                    });
            });
    }
}
