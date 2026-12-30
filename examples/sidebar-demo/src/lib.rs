//! Experimental translucent sidebar. The content pane stays opaque.

mod backdrop;
mod native;

use std::collections::HashMap;

use danmo_ui_core::{
    material::MIN_CONTRAST, spec, Elevation, Icon, SidebarMaterial, TextRole, Theme, ThemeMode,
};
use danmo_ui_egui::{
    rich_text, with_scoped_theme, Card, Divider, Drawer, IconButton, ListRow, Segmented, Slider,
    Switch, TextInput, ToolbarGroup, APP_BAR_HEIGHT,
};
use egui::epaint::RectShape;
use egui::{
    Align, Color32, ColorImage, CornerRadius, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
};

use backdrop::Backdrop;
pub use backdrop::Wallpaper;
use native::NativeMaterial;

const SIDEBAR_WIDTH: f32 = 240.0;
/// Room for the macOS traffic lights above the sidebar.
const TRAFFIC_LIGHTS: f32 = 28.0;

const FULL_UV: Rect = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));

struct Item {
    title: &'static str,
    icon: Icon,
    count: &'static str,
    summary: &'static str,
}

const fn item(title: &'static str, icon: Icon, count: &'static str, summary: &'static str) -> Item {
    Item {
        title,
        icon,
        count,
        summary,
    }
}

const GROUPS: [(&str, &[Item]); 2] = [
    (
        "个人收藏",
        &[
            item("最近使用", Icon::Refresh, "12", "最近打开过的文件。"),
            item("文稿", Icon::FileText, "48", "笔记、方案和会议记录。"),
            item("图片", Icon::Image, "230", "截图和导出的配图。"),
            item("下载", Icon::Download, "6", "从浏览器保存的文件。"),
        ],
    ),
    (
        "项目",
        &[
            item("设计规范", Icon::Palette, "9", "颜色、字号和组件说明。"),
            item("示例代码", Icon::Code, "15", "组件和文档表面的示例。"),
            item("共享资料", Icon::Users, "31", "团队共用的参考资料。"),
        ],
    ),
];

fn items() -> impl Iterator<Item = &'static Item> {
    GROUPS.iter().flat_map(|(_, items)| items.iter())
}

/// What shows through the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Native,
    Simulated,
}

struct Textures {
    backdrop: Backdrop,
    sharp: TextureHandle,
    frosted: Option<(SidebarMaterial, TextureHandle, ColorImage)>,
}

pub struct SidebarDemo {
    mode: ThemeMode,
    source: Source,
    native: Option<NativeMaterial>,
    wallpaper: Wallpaper,
    /// Slider position, 0..=100.
    strength: f32,
    reduce_transparency: bool,
    tuned_ink: bool,
    selected: usize,
    query: String,
    sidebar_open: bool,
    drawer_open: bool,
    offset: Vec2,
    textures: HashMap<Wallpaper, Textures>,
    tuned: Option<(SidebarMaterial, ThemeMode, Theme)>,
    worst_contrast: Option<f32>,
}

impl SidebarDemo {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut demo = Self::new_headless(&cc.egui_ctx);
        let mode = danmo_ui_egui::system_theme_mode(&cc.egui_ctx).unwrap_or(ThemeMode::Light);
        demo.native = NativeMaterial::attach(cc, mode.is_dark());
        if let Some(native) = &demo.native {
            demo.source = Source::Native;
            demo.reduce_transparency = native.reduce_transparency();
        }
        demo.set_mode(&cc.egui_ctx, mode);
        demo
    }

    /// Construct without a window; the backdrop is simulated.
    pub fn new_headless(ctx: &egui::Context) -> Self {
        danmo_ui_egui::install(ctx);
        let mut demo = Self {
            mode: ThemeMode::Light,
            source: Source::Simulated,
            native: None,
            wallpaper: Wallpaper::Dusk,
            strength: (SidebarMaterial::DEFAULT_STRENGTH * 100.0).round(),
            reduce_transparency: false,
            tuned_ink: true,
            selected: 1,
            query: String::new(),
            sidebar_open: true,
            drawer_open: false,
            offset: Vec2::ZERO,
            textures: HashMap::new(),
            tuned: None,
            worst_contrast: None,
        };
        demo.set_mode(ctx, ThemeMode::Light);
        demo
    }

    pub fn set_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.mode = mode;
        danmo_ui_egui::apply_theme(ctx, &Theme::for_mode(mode));
        if let Some(native) = &mut self.native {
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if mode.is_dark() {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            }));
            native.set_dark(mode.is_dark());
        }
    }

    pub fn set_wallpaper(&mut self, wallpaper: Wallpaper) {
        self.wallpaper = wallpaper;
    }

    pub fn set_tuned_ink(&mut self, tuned: bool) {
        self.tuned_ink = tuned;
    }

    /// Lowest text contrast measured on the simulated sidebar, if shown.
    pub fn worst_contrast(&self) -> Option<f32> {
        self.worst_contrast
    }

    fn translucent(&self) -> bool {
        !self.reduce_transparency && self.strength > 0.0
    }

    fn sidebar_theme(&mut self, theme: &Theme, material: SidebarMaterial) -> Theme {
        if !self.translucent() || !self.tuned_ink {
            return *theme;
        }
        match self.tuned {
            Some((m, mode, tuned)) if m == material && mode == theme.mode => tuned,
            _ => {
                let tuned = material.theme(theme);
                self.tuned = Some((material, theme.mode, tuned));
                tuned
            }
        }
    }

    pub fn show_ui(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        root.set_clip_rect(ctx.viewport_rect());
        let theme = danmo_ui_egui::theme(&ctx);
        let material = SidebarMaterial::new(&theme, self.strength / 100.0);
        let screen = ctx.viewport_rect();
        let simulated = self.source == Source::Simulated;

        let window = if simulated {
            let margin = if screen.width() >= spec::layout::MD {
                Vec2::new(72.0, 48.0)
            } else {
                Vec2::splat(theme.spacing.md)
            };
            self.offset = self.offset.clamp(-margin, margin);
            screen.shrink2(margin).translate(self.offset)
        } else {
            screen
        };
        let radius = if simulated { theme.radius.dialog } else { 0 };
        let can_dock = window.width() >= spec::layout::COMPACT;
        let docked = can_dock && self.sidebar_open;
        let split = window.left() + if docked { SIDEBAR_WIDTH } else { 0.0 };
        let sidebar = Rect::from_min_max(window.min, egui::pos2(split, window.bottom()));
        let content = Rect::from_min_max(egui::pos2(split, window.top()), window.max);
        let left = CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        };
        let right = if docked {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: radius,
                se: radius,
            }
        } else {
            CornerRadius::same(radius)
        };

        let ink = self.sidebar_theme(&theme, material);
        let translucent = self.translucent();
        self.worst_contrast = None;

        if simulated {
            let wallpaper = self.wallpaper;
            let textures = self.textures.entry(wallpaper).or_insert_with(|| {
                let backdrop = Backdrop::new(wallpaper, material.blur_radius / 1200.0);
                let sharp =
                    ctx.load_texture("wallpaper", backdrop.sharp.clone(), TextureOptions::LINEAR);
                Textures {
                    backdrop,
                    sharp,
                    frosted: None,
                }
            });
            let painter = root.painter();
            painter.image(textures.sharp.id(), screen, FULL_UV, Color32::WHITE);
            danmo_ui_egui::paint::elevation_shadow(
                painter,
                window,
                CornerRadius::same(radius),
                &theme,
                Elevation::Modal,
            );
            if docked && translucent {
                if textures.frosted.as_ref().map(|f| f.0) != Some(material) {
                    let image = textures.backdrop.through(&material);
                    match &mut textures.frosted {
                        Some((m, handle, old)) => {
                            handle.set(image.clone(), TextureOptions::LINEAR);
                            *m = material;
                            *old = image;
                        }
                        None => {
                            let handle =
                                ctx.load_texture("frosted", image.clone(), TextureOptions::LINEAR);
                            textures.frosted = Some((material, handle, image));
                        }
                    }
                }
                if let Some((_, handle, image)) = &textures.frosted {
                    let uv = Rect::from_min_max(
                        ((sidebar.min - screen.min) / screen.size()).to_pos2(),
                        ((sidebar.max - screen.min) / screen.size()).to_pos2(),
                    );
                    painter.add(
                        RectShape::filled(sidebar, left, Color32::WHITE)
                            .with_texture(handle.id(), uv),
                    );
                    self.worst_contrast = Some(worst_contrast(image, uv, &ink));
                }
            }
        }

        if docked {
            let painter = root.painter();
            if !translucent {
                painter.rect_filled(sidebar, left, theme.palette.bg_elevated);
                if simulated {
                    self.worst_contrast = Some(SidebarMaterial::min_text_contrast(
                        &theme,
                        theme.palette.bg_elevated,
                    ));
                }
            } else if !simulated {
                painter.rect_filled(sidebar, left, material.native_tint());
            }
        }
        root.painter()
            .rect_filled(content, right, theme.palette.bg_page);

        // Dragging empty chrome moves the window.
        let grip = Rect::from_min_size(window.min, Vec2::new(window.width(), APP_BAR_HEIGHT));
        let drag = root.interact(grip, root.scope_id().with("drag"), Sense::drag());
        if simulated {
            self.offset += drag.drag_delta();
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        if docked {
            let top = if simulated || !cfg!(target_os = "macos") {
                theme.spacing.ms
            } else {
                TRAFFIC_LIGHTS + theme.spacing.sm
            };
            let mut inner = sidebar.shrink2(Vec2::new(10.0, theme.spacing.ms));
            inner.min.y = sidebar.top() + top;
            let mut ui = root.new_child(UiBuilder::new().id_salt("sidebar").max_rect(inner));
            with_scoped_theme(&mut ui, &ink, |ui| {
                self.sidebar(ui, &ink);
            });
            root.painter().vline(
                split - 0.5,
                window.y_range(),
                Stroke::new(1.0, theme.palette.border),
            );
        }

        let mut ui = root.new_child(UiBuilder::new().id_salt("content").max_rect(content));
        let leading = if !docked && !simulated && cfg!(target_os = "macos") {
            72.0
        } else {
            0.0
        };
        self.toolbar(&mut ui, &theme, can_dock, leading);
        self.content(&mut ui, &theme, material, docked);

        if simulated {
            root.painter().rect_stroke(
                window,
                radius,
                Stroke::new(1.0, theme.elevation(Elevation::Modal).ring),
                StrokeKind::Inside,
            );
        }

        if can_dock {
            self.drawer_open = false;
        } else {
            let mut open = self.drawer_open;
            let picked = Drawer::left("sidebar-drawer", &mut open)
                .title("侧栏")
                .width(SIDEBAR_WIDTH)
                .bounds(window)
                .show(&ctx, |ui| self.sidebar(ui, &theme))
                .unwrap_or(false);
            self.drawer_open = open && !picked;
        }
    }

    /// Returns whether a row was picked.
    fn sidebar(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let p = &theme.palette;
        TextInput::new(&mut self.query)
            .search(true)
            .clearable(true)
            .placeholder("搜索")
            .accessible_name("搜索侧栏")
            .id_salt("sidebar-search")
            .show(ui);
        ui.add_space(theme.spacing.xs);

        let query = self.query.trim().to_lowercase();
        let mut picked = false;
        let mut index = 0;
        let mut shown = 0;
        for (group, rows) in GROUPS {
            let start = index;
            index += rows.len();
            let visible: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.title.to_lowercase().contains(&query))
                .collect();
            if visible.is_empty() {
                continue;
            }
            ui.add_space(theme.spacing.xs);
            ui.horizontal(|ui| {
                ui.add_space(spec::row::PAD_X);
                ui.label(rich_text(theme, TextRole::Caption, p.label_tertiary, group));
            });
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = theme.spacing.xxs;
                for (i, row) in visible {
                    shown += 1;
                    if ListRow::new(row.title)
                        .icon(row.icon)
                        .trailing(row.count)
                        .sidebar(true)
                        .selected(self.selected == start + i)
                        .show(ui)
                        .clicked()
                    {
                        self.selected = start + i;
                        picked = true;
                    }
                }
            });
        }
        if shown == 0 {
            ui.add_space(theme.spacing.sm);
            ui.horizontal(|ui| {
                ui.add_space(spec::row::PAD_X);
                ui.label(rich_text(
                    theme,
                    TextRole::Body,
                    p.label_secondary,
                    "没有匹配的项目",
                ));
            });
        }
        picked
    }

    fn toolbar(&mut self, ui: &mut Ui, theme: &Theme, can_dock: bool, leading: f32) {
        let (bar, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), APP_BAR_HEIGHT),
            Sense::hover(),
        );
        let mut inner = bar.shrink2(Vec2::new(theme.spacing.ms, 0.0));
        inner.min.x += leading;
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let open = if can_dock {
            self.sidebar_open
        } else {
            self.drawer_open
        };
        if IconButton::new(Icon::Sidebar, "切换侧栏")
            .selected(open)
            .show(&mut row)
            .clicked()
        {
            if can_dock {
                self.sidebar_open = !self.sidebar_open;
            } else {
                self.drawer_open = !self.drawer_open;
            }
        }
        let current = items().nth(self.selected).map_or("", |i| i.title);
        row.label(
            egui::RichText::new(current)
                .font(theme.heading_font(spec::HEADING_SMALL.size))
                .color(theme.palette.label_primary),
        );
        row.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (icon, label) = if self.mode.is_dark() {
                (Icon::Sun, "切换到浅色")
            } else {
                (Icon::Moon, "切换到深色")
            };
            if IconButton::new(icon, label).show(ui).clicked() {
                let ctx = ui.ctx().clone();
                self.set_mode(&ctx, self.mode.toggled());
            }
            ToolbarGroup::new("浏览").show(ui, |ui| {
                // Laid out right to left.
                let last = items().count() - 1;
                if IconButton::new(Icon::ChevronRight, "下一项")
                    .enabled(self.selected < last)
                    .show(ui)
                    .clicked()
                {
                    self.selected += 1;
                }
                if IconButton::new(Icon::ChevronLeft, "上一项")
                    .enabled(self.selected > 0)
                    .show(ui)
                    .clicked()
                {
                    self.selected -= 1;
                }
            });
        });
        ui.painter().hline(
            bar.x_range(),
            bar.bottom() - 0.5,
            Stroke::new(1.0, theme.palette.border),
        );
    }

    fn content(&mut self, ui: &mut Ui, theme: &Theme, material: SidebarMaterial, docked: bool) {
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
                        if let Some(current) = items().nth(self.selected) {
                            ui.label(rich_text(
                                theme,
                                TextRole::Display,
                                p.label_primary,
                                current.title,
                            ));
                            ui.label(rich_text(
                                theme,
                                TextRole::Prose,
                                p.label_secondary,
                                current.summary,
                            ));
                        }
                        ui.add_space(theme.spacing.md);
                        Card::new().title("侧栏材质").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = theme.spacing.ms;
                            if let Some(native) = &self.native {
                                let options = [
                                    (Source::Native, native.name()),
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

fn worst_contrast(image: &ColorImage, uv: Rect, theme: &Theme) -> f32 {
    let [w, h] = image.resolution();
    let range = |a: f32, b: f32, n: usize| {
        let start = ((a * n as f32) as usize).min(n - 1);
        let end = ((b * n as f32).ceil() as usize).clamp(start + 1, n);
        start..end
    };
    let dark = theme.mode.is_dark();
    let mut worst = None::<(f32, Color32)>;
    for y in range(uv.min.y, uv.max.y, h) {
        for x in range(uv.min.x, uv.max.x, w) {
            let color = image.pixels()[y * w + x];
            let l = danmo_ui_core::relative_luminance(color);
            let key = if dark { l } else { -l };
            if worst.is_none_or(|(k, _)| key > k) {
                worst = Some((key, color));
            }
        }
    }
    worst.map_or(0.0, |(_, c)| SidebarMaterial::min_text_contrast(theme, c))
}

impl eframe::App for SidebarDemo {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        self.show_ui(root);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.native.is_some() {
            [0.0; 4]
        } else {
            Theme::for_mode(self.mode)
                .palette
                .bg_page
                .to_normalized_gamma_f32()
        }
    }
}

/// Window options for the demo.
pub fn native_options() -> eframe::NativeOptions {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 780.0])
            .with_min_inner_size([560.0, 520.0])
            .with_title("Danmo UI · 半透明侧栏")
            .with_transparent(native::SUPPORTED)
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    native::configure(&mut options);
    options
}
