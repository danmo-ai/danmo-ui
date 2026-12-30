//! The demo shell and component gallery shared by `web-demo` and `native-demo`.
//!
//! This crate depends only on the design system crates, so the wasm bundle
//! stays free of PDF, Office and tree-sitter.

mod backdrop;
mod gallery;
mod material_page;

use std::collections::HashMap;

use danmo_shell_egui::{CommandPalette, CommandPaletteState};
use danmo_ui_core::{
    spec, Command, CommandId, CommandRegistry, Elevation, Icon, Keybinding, SidebarMaterial,
    TextRole, Theme, ThemeMode,
};
use danmo_ui_egui::{
    rich_text, with_scoped_theme, Button, Drawer, IconButton, ListRow, TextInput, ToolbarGroup,
    APP_BAR_HEIGHT,
};
use egui::epaint::RectShape;
use egui::{
    Align, Color32, ColorImage, Context, CornerRadius, Key, Layout, Modifiers, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
};

pub use backdrop::Wallpaper;
pub use gallery::{Gallery, SECTIONS};

use backdrop::Backdrop;

const SIDEBAR_WIDTH: f32 = 240.0;
/// Room for the macOS traffic lights above the sidebar.
const TRAFFIC_LIGHTS: f32 = 28.0;
const FULL_UV: Rect = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
const MATERIAL_TITLE: &str = "侧栏材质";

const SLUGS: [&str; 10] = [
    "overview",
    "tokens",
    "buttons",
    "inputs",
    "navigation",
    "data",
    "layout",
    "shell",
    "overlays",
    "chrome",
];

/// A page of the demo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Gallery(usize),
    Material,
    Extra(usize),
}

impl Page {
    /// Slug used in deep links.
    pub fn slug(self) -> &'static str {
        match self {
            Page::Gallery(index) => SLUGS[index.min(SLUGS.len() - 1)],
            Page::Material | Page::Extra(_) => "material",
        }
    }

    /// Resolve a deep link, including the slugs of the earlier web demo.
    pub fn from_slug(slug: &str) -> Option<Self> {
        let slug = match slug {
            "material" => return Some(Page::Material),
            "themes" => "tokens",
            "feedback" => "overlays",
            other => other,
        };
        SLUGS.iter().position(|s| *s == slug).map(Page::Gallery)
    }
}

/// One sidebar entry contributed by [`ExtraPages`].
#[derive(Clone, Copy, Debug)]
pub struct NavItem {
    pub title: &'static str,
    pub icon: Icon,
    /// Extra text the sidebar search matches.
    pub keyword: &'static str,
}

/// Pages a host adds below the gallery, such as native document surfaces.
pub trait ExtraPages {
    fn group(&self) -> &'static str;
    fn items(&self) -> Vec<NavItem>;
    fn active(&self) -> usize;
    fn open(&mut self, index: usize);
    fn commands(&self) -> Vec<Command>;
    /// Run `id`; returns whether the host's pages should come forward.
    fn handle_command(&mut self, ctx: &Context, id: &CommandId) -> bool;
    /// Toolbar actions, laid out right to left.
    fn actions(&mut self, ui: &mut Ui);
    fn show(&mut self, ui: &mut Ui);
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

pub struct Demo {
    pub gallery: Gallery,
    extra: Option<Box<dyn ExtraPages>>,
    page: Page,
    palette: CommandPaletteState,
    commands: CommandRegistry,
    source: Source,
    native: Option<&'static str>,
    wallpaper: Wallpaper,
    /// Slider position, 0..=100.
    strength: f32,
    reduce_transparency: bool,
    tuned_ink: bool,
    query: String,
    sidebar_open: bool,
    drawer_open: bool,
    offset: Vec2,
    textures: HashMap<Wallpaper, Textures>,
    tuned: Option<(SidebarMaterial, ThemeMode, Theme)>,
    worst_contrast: Option<f32>,
}

impl Demo {
    /// Install the theme and open the overview.
    pub fn new(ctx: &Context) -> Self {
        danmo_ui_egui::install(ctx);
        let gallery = Gallery::new();
        let mut commands = CommandRegistry::new();
        commands.extend(gallery.commands().iter().cloned());
        commands.register(
            Command::new("material.open", format!("切换：{MATERIAL_TITLE}"))
                .category("导航")
                .keyword("material glass"),
        );
        commands.register(
            Command::new("material.reduce", "切换降低透明度")
                .category("外观")
                .keyword("transparency"),
        );
        Self {
            gallery,
            extra: None,
            page: Page::Gallery(0),
            palette: CommandPaletteState::new(),
            commands,
            source: Source::Simulated,
            native: None,
            wallpaper: Wallpaper::Dusk,
            strength: (SidebarMaterial::DEFAULT_STRENGTH * 100.0).round(),
            reduce_transparency: false,
            tuned_ink: true,
            query: String::new(),
            sidebar_open: true,
            drawer_open: false,
            offset: Vec2::ZERO,
            textures: HashMap::new(),
            tuned: None,
            worst_contrast: None,
        }
    }

    pub fn set_extra(&mut self, extra: impl ExtraPages + 'static) {
        self.commands.extend(extra.commands());
        self.extra = Some(Box::new(extra));
    }

    /// Use the system material the host installed behind the window.
    pub fn use_native_material(&mut self, name: &'static str, reduce_transparency: bool) {
        self.native = Some(name);
        self.source = Source::Native;
        self.reduce_transparency = reduce_transparency;
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn open(&mut self, page: Page) {
        match page {
            Page::Gallery(index) => {
                self.gallery.set_section(index);
                self.page = Page::Gallery(self.gallery.current_section());
            }
            Page::Extra(index) => {
                if let Some(extra) = &mut self.extra {
                    extra.open(index);
                    self.page = Page::Extra(extra.active());
                }
            }
            Page::Material => self.page = page,
        }
    }

    pub fn current_section(&self) -> usize {
        self.gallery.current_section()
    }

    pub fn set_section(&mut self, index: usize) {
        self.open(Page::Gallery(index));
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.gallery.theme_mode()
    }

    pub fn theme_id(&self) -> &'static str {
        self.gallery.theme_id()
    }

    pub fn set_mode(&mut self, ctx: &Context, mode: ThemeMode) {
        self.gallery.set_mode(ctx, mode);
    }

    pub fn set_theme(&mut self, ctx: &Context, id: &str) {
        self.gallery.set_theme(ctx, id);
    }

    pub fn set_wallpaper(&mut self, wallpaper: Wallpaper) {
        self.wallpaper = wallpaper;
    }

    pub fn set_tuned_ink(&mut self, tuned: bool) {
        self.tuned_ink = tuned;
    }

    pub fn set_reduce_transparency(&mut self, reduce: bool) {
        self.reduce_transparency = reduce;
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

    fn handle_command(&mut self, ctx: &Context, id: &CommandId) {
        match id.as_str() {
            "material.open" => self.open(Page::Material),
            "material.reduce" => self.reduce_transparency = !self.reduce_transparency,
            other => {
                if let Some(extra) = &mut self.extra {
                    if extra.handle_command(ctx, id) {
                        self.page = Page::Extra(extra.active());
                        return;
                    }
                }
                self.gallery.handle_command(ctx, id);
                if other.starts_with("nav.") {
                    self.page = Page::Gallery(self.gallery.current_section());
                }
            }
        }
    }

    fn title(&self) -> &'static str {
        match self.page {
            Page::Gallery(index) => SECTIONS[index].0,
            Page::Material => MATERIAL_TITLE,
            Page::Extra(index) => self
                .extra
                .as_ref()
                .and_then(|extra| extra.items().get(index).map(|item| item.title))
                .unwrap_or(""),
        }
    }

    pub fn show_ui(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K)) {
            self.palette.toggle();
        }
        if let Some(id) = CommandPalette::new(&mut self.palette).show(&ctx, &self.commands) {
            self.handle_command(&ctx, &id);
        }
        self.gallery.sync_mode(&ctx);

        let screen = ctx.viewport_rect();
        root.set_clip_rect(screen);
        let theme = danmo_ui_egui::theme(&ctx);
        let material = SidebarMaterial::new(&theme, self.strength / 100.0);
        let simulated = self.source == Source::Simulated;

        let window = if simulated {
            let margin = if screen.width() >= spec::layout::MD {
                Vec2::new(48.0, 32.0)
            } else {
                Vec2::splat(theme.spacing.sm)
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

        let mac = !simulated && cfg!(target_os = "macos");
        if docked {
            let top = if mac {
                TRAFFIC_LIGHTS + theme.spacing.sm
            } else {
                theme.spacing.ms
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
        ui.set_clip_rect(content);
        let leading = if !docked && mac { 72.0 } else { 0.0 };
        self.toolbar(&mut ui, &theme, can_dock, leading);
        let mut body = content;
        body.min.y = content.top() + APP_BAR_HEIGHT;
        let mut body_ui = ui.new_child(UiBuilder::new().id_salt("body").max_rect(body));
        body_ui.set_clip_rect(body);
        match self.page {
            Page::Gallery(_) => {
                self.gallery.show_page(&mut body_ui);
                self.page = Page::Gallery(self.gallery.current_section());
            }
            Page::Material => self.material_page(&mut body_ui, &theme, material, docked),
            Page::Extra(_) => {
                if let Some(extra) = &mut self.extra {
                    extra.show(&mut body_ui);
                    self.page = Page::Extra(extra.active());
                }
            }
        }
        if self.gallery.take_palette_request() {
            self.palette.open();
        }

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
                .title("组件")
                .width(SIDEBAR_WIDTH + 20.0)
                .bounds(window)
                .show(&ctx, |ui| self.sidebar(ui, &theme))
                .unwrap_or(false);
            self.drawer_open = open && !picked;
        }
        self.gallery.show_overlays(&ctx);
    }

    fn groups(&self) -> Vec<(&'static str, Vec<(Page, NavItem)>)> {
        let mut groups = vec![
            (
                "组件",
                SECTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, (title, icon))| {
                        let item = NavItem {
                            title,
                            icon: *icon,
                            keyword: "",
                        };
                        (Page::Gallery(i), item)
                    })
                    .collect::<Vec<_>>(),
            ),
            (
                "外观",
                vec![(
                    Page::Material,
                    NavItem {
                        title: MATERIAL_TITLE,
                        icon: Icon::RoundedSquare,
                        keyword: "",
                    },
                )],
            ),
        ];
        if let Some(extra) = &self.extra {
            let items = extra
                .items()
                .into_iter()
                .enumerate()
                .map(|(i, item)| (Page::Extra(i), item))
                .collect();
            groups.push((extra.group(), items));
        }
        groups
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
        let mut picked = None;
        let groups = self.groups();
        ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown = 0;
                for (group, rows) in groups {
                    let visible: Vec<_> = rows
                        .into_iter()
                        .filter(|(_, row)| {
                            row.title.to_lowercase().contains(&query)
                                || row.keyword.to_lowercase().contains(&query)
                        })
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
                        for (page, row) in visible {
                            shown += 1;
                            if ListRow::new(row.title)
                                .icon(row.icon)
                                .sidebar(true)
                                .selected(self.page == page)
                                .show(ui)
                                .clicked()
                            {
                                picked = Some(page);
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
            });
        if let Some(page) = picked {
            if page != self.page {
                self.open(page);
            }
        }
        picked.is_some()
    }

    fn toolbar(&mut self, ui: &mut Ui, theme: &Theme, can_dock: bool, leading: f32) {
        let (bar, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), APP_BAR_HEIGHT),
            Sense::hover(),
        );
        let mut inner = bar.shrink2(Vec2::new(theme.spacing.ms, 0.0));
        inner.min.x += leading;
        let compact = bar.width() < 560.0;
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
        if IconButton::new(Icon::Sidebar, "切换导航")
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
        let ctx = row.ctx().clone();
        let start = row.cursor().left();
        let end = row
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                let search = if compact {
                    IconButton::new(Icon::Command, "搜索命令").show(ui)
                } else {
                    Button::new("搜索命令")
                        .icon(Icon::Search)
                        .capsule(true)
                        .shortcut(Keybinding::key(Key::K).command())
                        .show(ui)
                };
                if search.clicked() {
                    self.palette.open();
                }
                let mode = self.theme_mode();
                let (icon, label) = if mode.is_dark() {
                    (Icon::Sun, "切换到浅色")
                } else {
                    (Icon::Moon, "切换到深色")
                };
                ToolbarGroup::new("外观与通知").show(ui, |ui| {
                    if IconButton::new(icon, label).show(ui).clicked() {
                        self.set_mode(&ctx, mode.toggled());
                    }
                    if cfg!(target_arch = "wasm32") {
                        if IconButton::new(Icon::Code, "查看源码").show(ui).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(
                                "https://github.com/danmo-ai/danmo-ui",
                            ));
                        }
                    } else if IconButton::new(Icon::Info, "显示通知").show(ui).clicked() {
                        self.gallery.notify(&ctx, "命令已执行：这是一条示例通知");
                    }
                });
                if let (Page::Extra(_), Some(extra)) = (self.page, &mut self.extra) {
                    extra.actions(ui);
                }
                ui.min_rect().left()
            })
            .inner;
        let title_rect = Rect::from_min_max(
            egui::pos2(start, inner.top()),
            egui::pos2((end - theme.spacing.sm).max(start), inner.bottom()),
        );
        let mut title = ui.new_child(
            UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        title.add(
            egui::Label::new(
                egui::RichText::new(self.title())
                    .font(theme.heading_font(spec::HEADING_SMALL.size))
                    .color(theme.palette.label_primary),
            )
            .truncate()
            .selectable(false),
        );
        ui.painter().hline(
            bar.x_range(),
            bar.bottom() - 0.5,
            Stroke::new(1.0, theme.palette.border),
        );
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
