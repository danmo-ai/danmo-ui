//! Component gallery for the Danmo native design system.

use danmo_ui::egui::{
    self, Align, Align2, Color32, Context, CornerRadius, FontId, Key, Layout, Margin, Modifiers,
    RichText, ScrollArea, Sense, Stroke, Vec2,
};
use danmo_ui::prelude::*;
use danmo_ui::{theme_info, Command, CommandId, CommandRegistry, DEFAULT_THEME_ID};

pub struct Gallery {
    theme_id: &'static str,
    mode: ThemeMode,
    section: usize,
    nav_open: bool,
    nav_drawer: bool,
    palette: CommandPaletteState,
    commands: CommandRegistry,
    toasts: ToastHost,
    clicks: usize,
    project_name: String,
    model_id: String,
    error_text: String,
    prompt: String,
    checkbox: bool,
    switch_on: bool,
    selected_model: usize,
    segmented: usize,
    tab: usize,
    tree: TreeState,
    tree_selected: Option<String>,
    list_selected: usize,
    virtual_selected: usize,
    split_ratio: f32,
    dialog_open: bool,
    confirm_open: bool,
    dialog_name: String,
    prefs: PrefFormState,
    pref_model: String,
    pref_auto_update: bool,
    progress: f32,
    slider: f32,
    number: f64,
    radio: usize,
    feature_flags: [bool; 3],
    drawer_left: bool,
    drawer_right: bool,
    pill_tab: usize,
    section_tab: usize,
    table_selected: Option<usize>,
    range: RangeValue,
    accent: Color32,
    date_value: String,
}

impl Gallery {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_headless(&cc.egui_ctx)
    }

    /// Construct without an eframe creation context (tests, previews).
    pub fn new_headless(ctx: &egui::Context) -> Self {
        danmo_ui_egui::install(ctx);
        let mut gallery = Self {
            theme_id: DEFAULT_THEME_ID,
            mode: ThemeMode::Dark,
            section: 0,
            nav_open: true,
            nav_drawer: false,
            palette: CommandPaletteState::new(),
            commands: CommandRegistry::new(),
            toasts: ToastHost::new(),
            clicks: 0,
            project_name: "danmo-work".to_owned(),
            model_id: String::new(),
            error_text: "gateway.internal".to_owned(),
            prompt: "你是一个严谨的短剧策划，先确认目标，再拆解分场。".to_owned(),
            checkbox: true,
            switch_on: true,
            selected_model: 0,
            segmented: 0,
            tab: 0,
            tree: TreeState::new(),
            tree_selected: Some("runtime".to_owned()),
            list_selected: 0,
            virtual_selected: 3,
            split_ratio: 250.0,
            dialog_open: false,
            confirm_open: false,
            dialog_name: String::new(),
            prefs: PrefFormState::default(),
            pref_model: "claude-sonnet-4.6".to_owned(),
            pref_auto_update: true,
            progress: 0.62,
            slider: 42.0,
            number: 120.0,
            radio: 0,
            feature_flags: [true, false, true],
            drawer_left: false,
            drawer_right: false,
            pill_tab: 0,
            section_tab: 0,
            table_selected: None,
            range: RangeValue::new(20.0, 80.0),
            accent: Color32::from_rgb(0x0a, 0x84, 0xff),
            date_value: "2026-12-08 09:30".to_owned(),
        };
        gallery.build_commands();
        let tree = sample_tree();
        gallery.tree.expand_all(&tree);
        gallery
    }

    fn build_commands(&mut self) {
        let sections = [
            ("概览", Icon::Sparkles),
            ("设计令牌", Icon::Palette),
            ("按钮", Icon::Command),
            ("输入", Icon::Keyboard),
            ("导航", Icon::List),
            ("数据展示", Icon::Grid),
            ("布局", Icon::PanelRight),
            ("Shell 组件", Icon::Sliders),
            ("浮层", Icon::Alert),
            ("应用外壳", Icon::Sidebar),
        ];
        for (index, (title, _)) in sections.iter().enumerate() {
            self.commands.register(
                Command::new(format!("nav.{index}"), format!("切换：{title}"))
                    .category("导航")
                    .keyword(*title),
            );
        }
        // A short list in the palette; the theme picker below lists every bundled theme.
        for id in [
            "graphite-blue",
            "fog-teal",
            "night-blue",
            "frost-blue",
            "mist-violet",
            "dusk-violet",
        ] {
            if let Some(info) = theme_info(id) {
                self.commands.register(
                    Command::new(format!("theme.{}", info.id), format!("主题：{}", info.name))
                        .category("外观")
                        .keyword(info.id),
                );
            }
        }
        self.commands
            .register(
                Command::new("theme.toggle", "切换深色 / 浅色主题")
                    .category("外观")
                    .keyword("theme dark light"),
            )
            .register(Command::new("dialog.open", "打开示例对话框").category("演示"))
            .register(Command::new("confirm.open", "打开删除确认").category("演示"))
            .register(Command::new("notify", "显示一条通知").category("演示"));
    }

    /// Select a bundled theme, keeping the current appearance.
    pub fn set_theme(&mut self, ctx: &Context, id: &str) {
        self.theme_id = theme_info(id).map_or(DEFAULT_THEME_ID, |info| info.id);
        self.apply(ctx);
    }

    /// Select an appearance for the current theme.
    pub fn set_mode(&mut self, ctx: &Context, mode: ThemeMode) {
        self.mode = mode;
        self.apply(ctx);
    }

    fn apply(&self, ctx: &Context) {
        danmo_ui_egui::apply_theme(ctx, &Theme::named(self.theme_id, self.mode));
    }

    fn notify(&mut self, ctx: &Context, text: impl Into<String>) {
        self.toasts.success(ctx, text);
    }

    fn handle_command(&mut self, ctx: &Context, id: &CommandId) {
        let id = id.as_str();
        if let Some(index) = id.strip_prefix("nav.") {
            if let Ok(index) = index.parse::<usize>() {
                self.section = index.min(9);
            }
            return;
        }
        match id {
            "theme.toggle" => self.set_mode(ctx, self.mode.toggled()),
            id if id.starts_with("theme.") => self.set_theme(ctx, &id["theme.".len()..]),
            "dialog.open" => {
                self.dialog_name.clear();
                self.dialog_open = true;
            }
            "confirm.open" => self.confirm_open = true,
            "notify" => self.notify(ctx, "命令已执行：这是一条示例通知"),
            _ => {}
        }
    }
}

impl Gallery {
    pub fn show_ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K)) {
            self.palette.toggle();
        }
        let registry = self.commands.clone();
        if let Some(id) = CommandPalette::new(&mut self.palette).show(ctx, &registry) {
            self.handle_command(ctx, &id);
        }

        let theme = Theme::named(self.theme_id, self.mode);
        let spacing = theme.spacing;

        egui::Panel::top("gallery-top")
            .exact_size(52.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.palette.bg_base)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), theme.palette.accent);
                    Icon::Sparkles.paint_with(
                        ui.painter(),
                        rect.shrink(5.0),
                        Stroke::new(1.6, theme.palette.label_on_accent),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Danmo UI")
                            .size(14.0)
                            .strong()
                            .color(theme.palette.label_primary),
                    );
                    ui.label(
                        RichText::new("/")
                            .size(13.0)
                            .color(theme.palette.label_quaternary),
                    );
                    ui.label(
                        RichText::new("组件画廊")
                            .size(13.0)
                            .color(theme.palette.label_tertiary),
                    );
                    ui.add_space(8.0);
                    Badge::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .tone(Tone::Accent)
                        .bordered(false)
                        .show(ui);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Button::new("搜索命令")
                            .icon(Icon::Search)
                            .shortcut(Keybinding::key(Key::K).command())
                            .show(ui)
                            .clicked()
                        {
                            self.palette.open();
                        }
                        ui.add_space(4.0);
                        let (icon, label) = if self.mode.is_dark() {
                            (Icon::Sun, "切换到浅色")
                        } else {
                            (Icon::Moon, "切换到深色")
                        };
                        if IconButton::new(icon, label).show(ui).clicked() {
                            self.set_mode(ctx, self.mode.toggled());
                        }
                        ui.add_space(4.0);
                        if IconButton::new(Icon::Sidebar, "切换导航")
                            .selected(self.nav_open || self.nav_drawer)
                            .show(ui)
                            .clicked()
                        {
                            let docked = ctx.content_rect().width()
                                >= 216.0 + danmo_ui::core::spec::layout::COMPACT;
                            if docked {
                                self.nav_open = !self.nav_open;
                                self.nav_drawer = false;
                            } else if self.nav_drawer {
                                self.nav_drawer = false;
                                self.nav_open = false;
                            } else {
                                self.nav_drawer = true;
                                self.nav_open = true;
                            }
                        }
                    });
                });
            });

        let dock_nav = self.nav_open
            && ctx.content_rect().width() >= 216.0 + danmo_ui::core::spec::layout::COMPACT;
        if dock_nav {
            egui::Panel::left("gallery-nav")
                .exact_size(216.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme.palette.bg_base)
                        .inner_margin(Margin::symmetric(10, 14)),
                )
                .show(root, |ui| {
                    ui.label(
                        RichText::new("组件")
                            .size(12.0)
                            .color(theme.palette.label_tertiary),
                    );
                    ui.add_space(8.0);
                    let sections: [(&str, Icon); 10] = [
                        ("概览", Icon::Sparkles),
                        ("设计令牌", Icon::Palette),
                        ("按钮", Icon::Command),
                        ("输入", Icon::Keyboard),
                        ("导航", Icon::List),
                        ("数据展示", Icon::Grid),
                        ("布局", Icon::PanelRight),
                        ("Shell 组件", Icon::Sliders),
                        ("浮层", Icon::Alert),
                        ("应用外壳", Icon::Sidebar),
                    ];
                    for (index, (label, icon)) in sections.iter().enumerate() {
                        if ListRow::new(label)
                            .icon(*icon)
                            .selected(self.section == index)
                            .show(ui)
                            .clicked()
                        {
                            self.section = index;
                        }
                    }

                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.add_space(6.0);
                        let options: Vec<(&'static str, &'static str)> = all_themes()
                            .iter()
                            .map(|info| (info.id, info.name))
                            .collect();
                        let mut current = self.theme_id;
                        if Select::new("theme-preset", &mut current, &options)
                            .width(ui.available_width())
                            .show(ui)
                            .changed()
                        {
                            self.set_theme(ctx, current);
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Native · egui 0.38 · wgpu")
                                .size(11.5)
                                .color(theme.palette.label_quaternary),
                        );
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme.palette.bg_page))
            .show(root, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(26.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(28.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(980.0_f32.min(ui.available_width() - 28.0));
                                self.section(ui);
                                ui.add_space(48.0);
                            });
                        });
                    });
            });

        if !dock_nav {
            let mut open = self.nav_drawer;
            Drawer::left("gallery-nav-drawer", &mut open)
                .title("组件")
                .show(ctx, |ui| {
                    let sections: [(&str, Icon); 10] = [
                        ("概览", Icon::Sparkles),
                        ("设计令牌", Icon::Palette),
                        ("按钮", Icon::Command),
                        ("输入", Icon::Keyboard),
                        ("导航", Icon::List),
                        ("数据展示", Icon::Grid),
                        ("布局", Icon::PanelRight),
                        ("Shell 组件", Icon::Sliders),
                        ("浮层", Icon::Alert),
                        ("应用外壳", Icon::Sidebar),
                    ];
                    for (index, (label, icon)) in sections.iter().enumerate() {
                        if ListRow::new(label)
                            .icon(*icon)
                            .selected(self.section == index)
                            .show(ui)
                            .clicked()
                        {
                            self.section = index;
                            self.nav_drawer = false;
                        }
                    }
                });
            self.nav_drawer = open;
        } else {
            self.nav_drawer = false;
        }

        self.show_drawers(ctx);
        self.toasts.show(ctx);
        let _ = spacing;
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show_ui(root);
    }
}

impl Gallery {
    pub fn current_section(&self) -> usize {
        self.section
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn theme_id(&self) -> &'static str {
        self.theme_id
    }

    pub fn pill_tab(&self) -> usize {
        self.pill_tab
    }

    pub fn section_tab(&self) -> usize {
        self.section_tab
    }

    pub fn table_selected(&self) -> Option<usize> {
        self.table_selected
    }

    pub fn set_section(&mut self, index: usize) {
        self.section = index.min(9);
    }

    fn section(&mut self, ui: &mut egui::Ui) {
        match self.section {
            0 => self.overview(ui),
            1 => self.tokens(ui),
            2 => self.buttons(ui),
            3 => self.inputs(ui),
            4 => self.navigation(ui),
            5 => self.data(ui),
            6 => self.layout(ui),
            7 => self.shell(ui),
            8 => self.overlays(ui),
            _ => self.chrome(ui),
        }
    }

    fn intro(ui: &mut egui::Ui, title: &str, description: &str) {
        let theme = theme(ui.ctx());
        ui.label(
            RichText::new(title)
                .font(theme.font_id(TextRole::Display))
                .color(theme.palette.label_primary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(description)
                .font(theme.font_id(TextRole::Body))
                .color(theme.palette.label_secondary),
        );
        ui.add_space(20.0);
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "概览",
            "为 Danmo 桌面产品而生的 Native 设计系统：设计令牌、基础组件、Shell 组件与文档 Surface。",
        );
        let theme = theme(ui.ctx());
        Card::new()
            .fill(theme.palette.bg_base)
            .padding(24.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    Badge::new("Native").tone(Tone::Accent).show(ui);
                    Badge::new("egui 0.38").show(ui);
                    Badge::new("wgpu").show(ui);
                    Badge::new("MIT").tone(Tone::Success).show(ui);
                });
                ui.add_space(14.0);
                ui.label(
                    RichText::new("不加载 Chromium 的桌面体验")
                        .font(theme.heading_font(28.0))
                        .color(theme.palette.label_primary),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "同一套 Token 服务于会话、文档、检查器与命令面板。组件不依赖产品业务，\n文档 Surface 各自实现，不构建万能文档模型。",
                    )
                    .font(theme.font_id(TextRole::Prose))
                    .color(theme.palette.label_secondary),
                );
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if Button::primary("打开命令面板")
                        .icon(Icon::Command)
                        .shortcut(Keybinding::key(Key::K).command())
                        .show(ui)
                        .clicked()
                    {
                        self.palette.open();
                    }
                    if Button::new("查看设计令牌")
                        .icon(Icon::Palette)
                        .show(ui)
                        .clicked()
                    {
                        self.section = 1;
                    }
                });
            });

        ui.add_space(16.0);
        Row::new().gutter(12.0).show(ui, |row| {
            for (title, description, icon) in [
                (
                    "Native 优先",
                    "直接使用 egui / wgpu 绘制，正常启动不加载浏览器内核。",
                    Icon::Sparkles,
                ),
                (
                    "中文优先",
                    "系统 CJK 字体回退、中文 IME 与文档语料属于验收范围。",
                    Icon::FileText,
                ),
                (
                    "协作边界",
                    "UI、Agent 与产品业务通过明确接口衔接，不共享隐式文件协议。",
                    Icon::GitBranch,
                ),
            ] {
                row.col(ColSpan::new(24).sm(8), |ui| {
                    Card::new().min_height(126.0).show(ui, |ui| {
                        Icon::paint(
                            icon,
                            ui.painter(),
                            egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(20.0)),
                            theme.palette.accent,
                        );
                        ui.add_space(26.0);
                        ui.label(
                            RichText::new(title)
                                .font(theme.font_id(TextRole::Nav))
                                .color(theme.palette.label_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(description)
                                .font(theme.font_id(TextRole::Body))
                                .color(theme.palette.label_secondary),
                        );
                    });
                });
            }
        });

        ui.add_space(16.0);
        Row::new().gutter(12.0).show(ui, |row| {
            for (mode, label) in [(ThemeMode::Dark, "深色"), (ThemeMode::Light, "浅色")] {
                let preview = Theme::named(self.theme_id, mode);
                row.col(ColSpan::new(24).sm(12), |ui| {
                    let (rect, mut response) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 88.0), Sense::click());
                    let selected = self.mode == mode;
                    let radius = CornerRadius::same(theme.radius.card);
                    let hover_t = danmo_ui_egui::motion::hover(
                        ui.ctx(),
                        response.id.with("hover"),
                        response.hovered(),
                        theme.motion.hover,
                    );
                    let selected_t = danmo_ui_egui::motion::toggle(
                        ui.ctx(),
                        response.id.with("selected"),
                        selected,
                        theme.motion.control,
                    );
                    ui.painter()
                        .rect_filled(rect, radius, preview.palette.bg_page);
                    if hover_t > 0.0 {
                        ui.painter().rect_filled(
                            rect,
                            radius,
                            theme.palette.surface_inset.gamma_multiply(hover_t),
                        );
                    }
                    ui.painter().rect_stroke(
                        rect,
                        radius,
                        Stroke::new(
                            1.0 + selected_t * 0.5,
                            if selected {
                                theme.palette.accent
                            } else {
                                theme.palette.border_subtle
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            rect.expand(2.0),
                            radius,
                            Stroke::new(2.0, theme.palette.focus_ring),
                            egui::StrokeKind::Outside,
                        );
                    }
                    let sidebar =
                        egui::Rect::from_min_size(rect.min, Vec2::new(58.0, rect.height()));
                    ui.painter()
                        .rect_filled(sidebar, radius, preview.palette.bg_base);
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            egui::Pos2::new(rect.left() + 72.0, rect.top() + 18.0),
                            Vec2::new(120.0, 9.0),
                        ),
                        CornerRadius::same(4),
                        preview.palette.label_primary,
                    );
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            egui::Pos2::new(rect.left() + 72.0, rect.top() + 36.0),
                            Vec2::new(180.0, 7.0),
                        ),
                        CornerRadius::same(4),
                        preview.palette.label_tertiary,
                    );
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            egui::Pos2::new(rect.left() + 72.0, rect.top() + 52.0),
                            Vec2::new(64.0, 12.0),
                        ),
                        CornerRadius::same(6),
                        preview.palette.accent,
                    );
                    ui.painter().text(
                        egui::Pos2::new(rect.right() - 14.0, rect.top() + 14.0),
                        Align2::RIGHT_TOP,
                        label,
                        preview.font_id(TextRole::Caption),
                        preview.palette.label_secondary,
                    );
                    if selected {
                        Icon::Check.paint(
                            ui.painter(),
                            egui::Rect::from_center_size(
                                egui::Pos2::new(rect.right() - 18.0, rect.bottom() - 18.0),
                                Vec2::splat(14.0),
                            ),
                            theme.palette.accent,
                        );
                    }
                    let activate = response.clicked()
                        || (response.has_focus()
                            && ui.input(|input| {
                                input.key_pressed(Key::Enter) || input.key_pressed(Key::Space)
                            }));
                    if activate {
                        self.set_mode(ui.ctx(), mode);
                    }
                    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::RadioButton,
                            true,
                            selected,
                            format!("{label}主题预览"),
                        )
                    });
                });
            }
        });
    }

    fn tokens(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "设计令牌",
            "颜色、字体、间距与圆角全部由 danmo-ui-core 拥有，不依赖 CSS 或 Vue Token 链。",
        );
        let theme = theme(ui.ctx());
        let p = theme.palette;

        Card::new()
            .title("主题")
            .subtitle("JSON token 主题，按实际配色命名；点击切换")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                    for info in all_themes() {
                        let preview = Theme::named(info.id, self.mode);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(172.0, 74.0), Sense::click());
                        let radius = CornerRadius::same(theme.radius.control);
                        let swatch = preview.swatch();
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 34.0)),
                            CornerRadius::ZERO,
                            swatch.stage,
                        );
                        let mut x = rect.left();
                        for (color, width) in [
                            (swatch.sidebar, 24.0),
                            (swatch.surface, 46.0),
                            (swatch.primary, 12.0),
                            (swatch.accent, 8.0),
                        ] {
                            let band = egui::Rect::from_min_size(
                                egui::Pos2::new(x, rect.top()),
                                Vec2::new(width, 34.0),
                            );
                            ui.painter().rect_filled(band, CornerRadius::ZERO, color);
                            x += width;
                        }
                        ui.painter().rect_stroke(
                            rect,
                            radius,
                            Stroke::new(1.0, theme.palette.border),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            egui::Pos2::new(rect.left() + 8.0, rect.bottom() - 24.0),
                            Align2::LEFT_CENTER,
                            info.name,
                            FontId::proportional(11.0),
                            theme.palette.label_primary,
                        );
                        ui.painter().text(
                            egui::Pos2::new(rect.left() + 8.0, rect.bottom() - 10.0),
                            Align2::LEFT_CENTER,
                            info.id,
                            FontId::proportional(9.5),
                            theme.palette.label_tertiary,
                        );
                        let selected = self.theme_id == info.id;
                        if selected {
                            ui.painter().rect_stroke(
                                rect,
                                radius,
                                Stroke::new(1.5, theme.palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if response.clicked() {
                            self.set_theme(ui.ctx(), info.id);
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                selected,
                                info.name,
                            )
                        });
                    }
                });
            });

        ui.add_space(14.0);
        Card::new()
            .title("颜色")
            .subtitle("语义色板，组件只读取角色而不是十六进制值")
            .show(ui, |ui| {
                let colors = [
                    ("bg.page", p.bg_page),
                    ("bg.base", p.bg_base),
                    ("bg.elevated", p.bg_elevated),
                    ("fill.secondary", p.fill_secondary),
                    ("border", p.border),
                    ("label.primary", p.label_primary),
                    ("label.secondary", p.label_secondary),
                    ("accent", p.accent),
                    ("success", p.success),
                    ("warning", p.warning),
                    ("danger", p.danger),
                    ("code.bg", p.code_bg),
                ];
                egui::Grid::new("token-colors")
                    .num_columns(3)
                    .spacing([18.0, 14.0])
                    .show(ui, |ui| {
                        for (index, (name, color)) in colors.iter().enumerate() {
                            color_cell(ui, name, *color, &theme);
                            if (index + 1) % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });

        ui.add_space(14.0);
        Card::new()
            .title("字体")
            .subtitle("四个语义字号：caption / nav / body / title，标题层级用字重与颜色表达")
            .show(ui, |ui| {
                for (role, label, text) in [
                    (
                        TextRole::Display,
                        "display 20",
                        "让模型与工具在一个循环里工作",
                    ),
                    (TextRole::Title, "title 16", "重构方案 · UI 层"),
                    (
                        TextRole::Body,
                        "body 14",
                        "会话、文档和检查器共享同一套排版节奏。",
                    ),
                    (
                        TextRole::Caption,
                        "caption 12",
                        "生成于 2026-12-07 · 目录快照 v1",
                    ),
                    (
                        TextRole::Mono,
                        "mono 13",
                        "danmo-agent --catalog current.snapshot",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(92.0, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.label(
                                    RichText::new(label)
                                        .size(12.0)
                                        .color(theme.palette.label_quaternary),
                                );
                            },
                        );
                        let style = theme.text_style(role);
                        ui.label(
                            RichText::new(text)
                                .size(style.size)
                                .color(theme.palette.label_primary),
                        );
                    });
                    ui.add_space(8.0);
                }
            });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("间距").show(ui, |ui| {
                    for (name, value) in [
                        ("xxs", theme.spacing.xxs),
                        ("xs", theme.spacing.xs),
                        ("sm", theme.spacing.sm),
                        ("ms", theme.spacing.ms),
                        ("md", theme.spacing.md),
                        ("lg", theme.spacing.lg),
                        ("xl", theme.spacing.xl),
                        ("xxl", theme.spacing.xxl),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(name)
                                    .size(12.0)
                                    .color(theme.palette.label_tertiary),
                            );
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(value * 4.0, 8.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(2),
                                theme.palette.accent,
                            );
                            ui.label(
                                RichText::new(format!("{value:.0}"))
                                    .size(11.0)
                                    .color(theme.palette.label_quaternary),
                            );
                        });
                    }
                });
            });
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("圆角").show(ui, |ui| {
                    for (name, radius) in [
                        ("xs", theme.radius.xs),
                        ("button", theme.radius.button),
                        ("input", theme.radius.input),
                        ("control", theme.radius.control),
                        ("card", theme.radius.card),
                        ("pill", theme.radius.pill),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(name)
                                    .size(12.0)
                                    .color(theme.palette.label_tertiary),
                            );
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(90.0, 22.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(radius.min(20)),
                                theme.palette.fill_tertiary,
                            );
                            ui.label(
                                RichText::new(format!("{radius}"))
                                    .size(11.0)
                                    .color(theme.palette.label_quaternary),
                            );
                        });
                    }
                });
            });
        });
        let _ = ui;
    }

    fn buttons(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "按钮",
            "一个按钮组件覆盖主要、次要、幽灵、危险与链接变体；快捷键、加载与禁用状态内置。",
        );
        let theme = theme(ui.ctx());
        Card::new().title("变体").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if Button::primary("保存更改")
                    .icon(Icon::Check)
                    .show(ui)
                    .clicked()
                {
                    self.clicks += 1;
                    self.notify(ui.ctx(), "已保存（示例）");
                }
                if Button::new("预览").icon(Icon::Play).show(ui).clicked() {
                    self.clicks += 1;
                }
                if Button::ghost("更多操作")
                    .icon(Icon::MoreHorizontal)
                    .show(ui)
                    .clicked()
                {
                    self.clicks += 1;
                }
                if Button::danger("删除会话")
                    .icon(Icon::Trash)
                    .show(ui)
                    .clicked()
                {
                    self.clicks += 1;
                }
                if Button::new("查看文档")
                    .variant(ButtonVariant::Link)
                    .icon(Icon::ExternalLink)
                    .show(ui)
                    .clicked()
                {
                    self.clicks += 1;
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("点击次数：{}", self.clicks))
                    .size(12.0)
                    .color(theme.palette.label_tertiary),
            );
        });

        ui.add_space(14.0);
        Card::new().title("尺寸与状态").show(ui, |ui| {
            ui.horizontal(|ui| {
                Button::new("Small").size(ControlSize::Small).show(ui);
                Button::new("Medium").size(ControlSize::Medium).show(ui);
                Button::new("Large").size(ControlSize::Large).show(ui);
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                Button::primary("加载中").loading(true).show(ui);
                Button::new("已选中").selected(true).show(ui);
                Button::new("禁用").enabled(false).show(ui);
                Button::primary("禁用主要").enabled(false).show(ui);
                Button::new("带快捷键")
                    .shortcut(Keybinding::key(Key::S).command())
                    .show(ui);
            });
        });

        ui.add_space(14.0);
        Card::new()
            .title("图标按钮")
            .subtitle("必须提供可访问名称，悬停显示提示")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    IconButton::new(Icon::Search, "搜索").show(ui);
                    IconButton::new(Icon::Copy, "复制").show(ui);
                    IconButton::new(Icon::Refresh, "刷新").show(ui);
                    IconButton::new(Icon::Sliders, "设置").show(ui);
                    IconButton::new(Icon::Sidebar, "侧栏")
                        .selected(true)
                        .show(ui);
                    IconButton::new(Icon::Close, "关闭")
                        .variant(ButtonVariant::Secondary)
                        .show(ui);
                });
            });
    }

    fn inputs(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "输入",
            "文本、勾选、开关、下拉与分段控件共享焦点环和中文输入法行为。",
        );
        Card::new().title("文本输入").show(ui, |ui| {
            TextInput::new(&mut self.project_name)
                .label("项目名称")
                .hint("例如 danmo-work")
                .icon(Icon::Folder)
                .show(ui);
            ui.add_space(12.0);
            TextInput::new(&mut self.model_id)
                .label("模型 ID")
                .hint("provider/model")
                .icon(Icon::Search)
                .mono(true)
                .show(ui);
            ui.add_space(12.0);
            TextInput::new(&mut self.error_text)
                .label("网关地址")
                .error("无法解析主机名，请检查网络或 Base URL")
                .show(ui);
            ui.add_space(12.0);
            TextInput::new(&mut self.prompt)
                .label("系统提示词")
                .hint("描述角色、边界与输出格式")
                .multiline(3)
                .show(ui);
        });

        ui.add_space(14.0);
        Card::new().title("数值与单选").show(ui, |ui| {
            Slider::new(&mut self.slider)
                .range(0.0, 100.0)
                .step(1.0)
                .label("采样温度")
                .show(ui);
            ui.add_space(10.0);
            InputNumber::new(&mut self.number)
                .range(0.0, 1000.0)
                .step(10.0)
                .label("最大步数")
                .width(220.0)
                .show(ui);
            ui.add_space(10.0);
            RadioGroup::new(
                "gallery-radio",
                &mut self.radio,
                &[(0, "串行"), (1, "并行"), (2, "自动")],
            )
            .label("工具调度")
            .horizontal()
            .show(ui);
            ui.add_space(10.0);
            CheckboxGroup::new(
                "gallery-checkboxes",
                &mut self.feature_flags,
                &["工具审批", "自动同步", "离线模式"],
            )
            .label("功能开关")
            .horizontal()
            .show(ui);
        });

        ui.add_space(14.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("选择").show(ui, |ui| {
                    Checkbox::new(&mut self.checkbox, "启用工具审批").show(ui);
                    ui.add_space(10.0);
                    Switch::new(&mut self.switch_on, "自动同步模型目录").show(ui);
                    ui.add_space(12.0);
                    let models = [
                        ("Claude Sonnet 4.6", "claude-sonnet-4.6"),
                        ("GPT-5.2", "gpt-5.2"),
                        ("Gemini 3 Pro", "gemini-3-pro"),
                    ];
                    let options: Vec<(usize, &str)> = models
                        .iter()
                        .enumerate()
                        .map(|(index, (label, _))| (index, *label))
                        .collect();
                    Select::new("default-model", &mut self.selected_model, &options)
                        .label("默认模型")
                        .width(ui.available_width())
                        .show(ui);
                });
            });
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("分段").show(ui, |ui| {
                    let modes = [(0, "串行"), (1, "并行"), (2, "自动")];
                    Segmented::new("run-mode", &mut self.segmented, &modes)
                        .full_width(true)
                        .show(ui);
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(match self.segmented {
                            0 => "逐项执行工具，事件顺序最稳定。",
                            1 => "并行执行只读工具，需要更严格的结果合并。",
                            _ => "由运行时根据工具声明与预算决定。",
                        })
                        .size(12.0)
                        .color(theme(ui.ctx()).palette.label_tertiary),
                    );
                });
            });
        });
        ui.add_space(14.0);
        Card::new()
            .title("更多控件")
            .subtitle("RangeSlider、ColorPicker 与 DateTimeField")
            .show(ui, |ui| {
                RangeSlider::new(&mut self.range)
                    .range(0.0, 100.0)
                    .step(5.0)
                    .label("预算范围")
                    .show(ui);
                ui.add_space(12.0);
                ColorPicker::new("gallery-accent", &mut self.accent)
                    .label("强调色")
                    .swatches(&[
                        Color32::from_rgb(0x0a, 0x84, 0xff),
                        Color32::from_rgb(0xa9, 0x6b, 0xff),
                        Color32::from_rgb(0x32, 0xd7, 0x4b),
                        Color32::from_rgb(0xff, 0x9f, 0x0a),
                        Color32::from_rgb(0xff, 0x45, 0x3a),
                    ])
                    .show(ui);
                ui.add_space(12.0);
                DateTimeField::new("gallery-date", &mut self.date_value)
                    .label("开始时间")
                    .with_time(true)
                    .show(ui);
            });
    }

    fn navigation(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "导航",
            "会话侧栏、文档树与页签共用选中态、焦点与键盘语义。",
        );
        let items = [
            TabItem::new("会话").icon(Icon::Sparkles).badge("12"),
            TabItem::new("文件").icon(Icon::FileText),
            TabItem::new("轨迹").icon(Icon::GitBranch).badge("3"),
        ];
        Tabs::new("gallery-tabs", &mut self.tab, &items).show(ui);
        ui.add_space(10.0);
        ui.label(
            RichText::new(format!("当前页签：{}", ["会话", "文件", "轨迹"][self.tab]))
                .size(12.0)
                .color(theme(ui.ctx()).palette.label_tertiary),
        );

        ui.add_space(18.0);
        Card::new()
            .title("紧凑页签")
            .subtitle("PillTabs 用于工作区切换，SectionTabs 用于页面内分区")
            .show(ui, |ui| {
                let pills = [
                    TabItem::new("全部").badge("8"),
                    TabItem::new("进行中").icon(Icon::Play).badge("3"),
                    TabItem::new("已归档"),
                ];
                PillTabs::new("gallery-pills", &mut self.pill_tab, &pills).show(ui);
                ui.add_space(14.0);
                let sections = [
                    TabItem::new("大纲"),
                    TabItem::new("变更").icon(Icon::GitBranch),
                    TabItem::new("历史"),
                ];
                SectionTabs::new("gallery-sections", &mut self.section_tab, &sections).show(ui);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "当前：{} / {}",
                        ["全部", "进行中", "已归档"][self.pill_tab],
                        ["大纲", "变更", "历史"][self.section_tab]
                    ))
                    .size(12.0)
                    .color(theme(ui.ctx()).palette.label_tertiary),
                );
            });

        ui.add_space(18.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("列表行").show(ui, |ui| {
                    let rows = [
                        ("重构方案", Icon::FileText, "2 分钟前"),
                        ("Agent 运行时", Icon::Code, "昨天"),
                        ("分镜脚本", Icon::Play, "周一"),
                        ("素材目录", Icon::Folder, "上周"),
                    ];
                    for (index, (title, icon, trailing)) in rows.iter().enumerate() {
                        if ListRow::new(title)
                            .icon(*icon)
                            .trailing(trailing)
                            .selected(self.list_selected == index)
                            .show(ui)
                            .clicked()
                        {
                            self.list_selected = index;
                        }
                    }
                });
            });
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("树").show(ui, |ui| {
                    let tree = sample_tree();
                    self.tree.show(ui, &tree, &mut self.tree_selected);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "选中：{}",
                            self.tree_selected.as_deref().unwrap_or("无")
                        ))
                        .size(12.0)
                        .color(theme(ui.ctx()).palette.label_tertiary),
                    );
                });
            });
        });
    }

    fn data(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "数据展示",
            "状态、进度、通知与虚拟列表。列表只渲染可见行。",
        );
        let theme = theme(ui.ctx());
        let columns = [
            TableColumn::new("步骤").width(80.0),
            TableColumn::new("类型"),
            TableColumn::new("耗时").width(90.0),
        ];
        Card::new()
            .title("虚拟表格")
            .subtitle("2000 行；仅渲染可见窗口，行点击选中")
            .show(ui, |ui| {
                Table::new("gallery-table", &columns, 2000)
                    .max_height(200.0)
                    .selection(&mut self.table_selected)
                    .show(ui, |ui, row, column| {
                        let text = match column {
                            0 => format!("#{:04}", row + 1),
                            1 if row % 7 == 0 => "工具调用".to_owned(),
                            1 => "文本".to_owned(),
                            _ => format!("{} ms", 80 + (row * 37) % 920),
                        };
                        ui.label(RichText::new(text).size(12.0).color(if column == 0 {
                            theme.palette.label_tertiary
                        } else {
                            theme.palette.label_secondary
                        }));
                    });
            });
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            for (label, tone, dot) in [
                ("待运行", Tone::Neutral, true),
                ("运行中", Tone::Accent, true),
                ("已完成", Tone::Success, true),
                ("有风险", Tone::Warning, true),
                ("已失败", Tone::Danger, true),
            ] {
                if dot {
                    Badge::new(label).tone(tone).dot().show(ui);
                } else {
                    Badge::new(label).tone(tone).show(ui);
                }
            }
        });
        ui.add_space(14.0);
        Card::new().title("进度").show(ui, |ui| {
            Progress::new(self.progress).show(ui);
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("目录同步 {:.0}%", self.progress * 100.0))
                    .size(12.0)
                    .color(theme.palette.label_tertiary),
            );
        });
        ui.add_space(14.0);
        Card::new()
            .title("图表")
            .subtitle("StackedBarChart · 基于 egui_plot，带图例与可访问摘要")
            .show(ui, |ui| {
                let points = [
                    StackedPoint::new("12/01").push(120_000.0).push(24_000.0),
                    StackedPoint::new("12/02").push(640_000.0).push(62_000.0),
                    StackedPoint::new("12/03").push(310_000.0).push(41_000.0),
                ];
                StackedBarChart::new(
                    "gallery-stacked",
                    &points,
                    &[("输入", Tone::Accent), ("输出", Tone::Neutral)],
                )
                .name("Tokens")
                .height(150.0)
                .show(ui);
            });

        ui.add_space(14.0);
        Card::new()
            .title("骨架屏")
            .subtitle("加载占位；Reduce Motion 时保持静止")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    Skeleton::circle(28.0).show(ui);
                    ui.vertical(|ui| {
                        Skeleton::text().show(ui);
                        ui.add_space(6.0);
                        Skeleton::new(ui.available_width() * 0.6, 12.0).show(ui);
                    });
                });
                ui.add_space(8.0);
                Skeleton::text().show(ui);
            });
        ui.add_space(14.0);
        Card::new().title("通知").show(ui, |ui| {
            ui.horizontal(|ui| {
                CountBadge::new(3).show(ui, |ui| {
                    IconButton::new(Icon::Sparkles, "通知").show(ui);
                });
                ui.add_space(12.0);
                CountBadge::new(128).show(ui, |ui| {
                    IconButton::new(Icon::FileText, "归档").show(ui);
                });
                ui.add_space(12.0);
                CountBadge::new(0).show(ui, |ui| {
                    IconButton::new(Icon::Check, "消息").show(ui);
                });
            });
            ui.add_space(10.0);
            Notice::info("目录已更新")
                .body("Provider Index 的 hash 未变化，本次只更新了已启用的 Provider Shard。")
                .show(ui);
            ui.add_space(8.0);
            Notice::warning("模型尚未缓存")
                .body("离线状态下无法解析该模型，请刷新 Provider 或显式注册自定义模型。")
                .show(ui);
            ui.add_space(8.0);
            Notice::danger("文件无法写回")
                .body("该文档存在内容丢失风险，已切换为只读模式。")
                .show(ui);
        });

        ui.add_space(14.0);
        Card::new()
            .title("虚拟列表")
            .subtitle("5000 行，仅绘制可见区域")
            .show(ui, |ui| {
                let width = ui.available_width();
                ui.allocate_ui(Vec2::new(width, 230.0), |ui| {
                    virtual_list(ui, "gallery-virtual", 30.0, 5000, |ui, index| {
                        if ListRow::new(format!("turn-{index:05}").as_str())
                            .icon(Icon::FileText)
                            .trailing(if index % 7 == 0 { "工具" } else { "文本" })
                            .selected(self.virtual_selected == index)
                            .show(ui)
                            .clicked()
                        {
                            self.virtual_selected = index;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("选中行：{}", self.virtual_selected))
                        .size(12.0)
                        .color(theme.palette.label_tertiary),
                );
            });
    }

    fn layout(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "布局",
            "可拖拽分栏与卡片组合。分栏比例由调用方持有，便于持久化。",
        );
        let theme = theme(ui.ctx());
        Card::new()
            .title("响应式栅格")
            .subtitle("Row / Col：24 栏；sm 断点三等分")
            .show(ui, |ui| {
                Row::new().gutter(12.0).show(ui, |row| {
                    for (title, body) in [
                        ("会话", "左侧列表与状态"),
                        ("文档", "Markdown / PDF / Office"),
                        ("设置", "PrefPane 与偏好表单"),
                    ] {
                        row.col(ColSpan::new(24).sm(8), |ui| {
                            Card::new().title(title).show(ui, |ui| {
                                ui.label(
                                    RichText::new(body)
                                        .size(12.0)
                                        .color(theme.palette.label_tertiary),
                                );
                            });
                        });
                    }
                });
            });
        ui.add_space(14.0);
        Card::new().title("可拖拽分栏").show(ui, |ui| {
            let width = ui.available_width();
            ui.allocate_ui(Vec2::new(width, 260.0), |ui| {
                SplitPane::horizontal("gallery-split", &mut self.split_ratio)
                    .min_first(150.0)
                    .min_second(260.0)
                    .show(
                        ui,
                        |ui| {
                            Card::new().fill(theme.palette.bg_base).show(ui, |ui| {
                                for index in 0..6 {
                                    ListRow::new(format!("会话 {index}").as_str())
                                        .selected(index == 0)
                                        .show(ui);
                                }
                            });
                        },
                        |ui| {
                            Card::new().fill(theme.palette.bg_base).show(ui, |ui| {
                                ui.label(
                                    RichText::new("右侧内容")
                                        .size(13.0)
                                        .strong()
                                        .color(theme.palette.label_primary),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "拖拽中间分隔线调整比例，双击不会重置，保持简单可预期。",
                                    )
                                    .size(12.0)
                                    .color(theme.palette.label_tertiary),
                                );
                            });
                        },
                    );
            });
        });

        ui.add_space(14.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Collapse::new("gallery-collapse", "折叠面板")
                    .subtitle("3 个阶段")
                    .open(true)
                    .show(ui, |ui| {
                        for (title, text) in [
                            ("Phase 2", "只读文档与组件"),
                            ("Phase 3", "Native 主工作流"),
                            ("Phase 5", "Office 基础编辑"),
                        ] {
                            ListRow::new(title).trailing(text).show(ui);
                        }
                    });
            });
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                ActionCard::new(Icon::Sparkles, "Native 文档工作台")
                    .description("Markdown、代码、PDF 与 Office 只读 Surface 共享同一套设计令牌。")
                    .action("打开 Workbench")
                    .show(ui);
            });
        });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            for (title, text, icon) in [
                (
                    "文档 Workbench",
                    "Markdown、代码与 diff 各自实现，共享宿主协议。",
                    Icon::FileText,
                ),
                (
                    "模型设置",
                    "UI 只消费 Host 返回的 DTO，不读写目录缓存。",
                    Icon::Sliders,
                ),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        Card::new().show(ui, |ui| {
                            Icon::paint(
                                icon,
                                ui.painter(),
                                egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0)),
                                theme.palette.accent,
                            );
                            ui.add_space(24.0);
                            ui.label(
                                RichText::new(title)
                                    .size(14.0)
                                    .strong()
                                    .color(theme.palette.label_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(text)
                                    .size(12.0)
                                    .color(theme.palette.label_tertiary),
                            );
                        });
                    },
                );
                ui.add_space(12.0);
            }
        });
    }

    fn shell(&mut self, ui: &mut egui::Ui) {
        Self::intro(ui, "Shell 组件", "检查器、偏好表单与命令面板。");
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            StatusChip::new("浏览器活动中")
                .tone(Tone::Accent)
                .pulse(true)
                .meta("example.com")
                .show(ui);
            StatusChip::new("已完成").tone(Tone::Success).show(ui);
            StatusChip::new("查看详情")
                .tone(Tone::Neutral)
                .actionable(true)
                .show(ui);
        });
        ui.add_space(10.0);
        Row::new().gutter(12.0).show(ui, |row| {
            row.col(ColSpan::new(24).sm(12), |ui| {
                Card::new().show(ui, |ui| {
                    Inspector::new("检查器")
                        .subtitle("Turn #128 · 运行中")
                        .show(ui, |ui| {
                            inspector_section(ui, "run", "运行信息", |ui| {
                                danmo_ui_egui::layout::property_row(
                                    ui,
                                    "模型",
                                    "claude-sonnet-4.6",
                                );
                                danmo_ui_egui::layout::property_row(ui, "步骤", "3 / 12");
                                danmo_ui_egui::layout::property_row(ui, "预算", "42%");
                            });
                            inspector_section(ui, "tools", "工具调用", |ui| {
                                Badge::new("read_file").tone(Tone::Success).show(ui);
                                ui.add_space(4.0);
                                Badge::new("git_diff").tone(Tone::Accent).show(ui);
                            });
                        });
                });
            });
            row.col(ColSpan::new(24).sm(12), |ui| {
                PrefPane::new("偏好表单")
                    .description("只影响新会话与目录同步")
                    .show(ui, |ui| {
                        PrefForm::new(&mut self.prefs).show(ui, |form| {
                            form.text("默认模型", Some("只影响新会话"), &mut self.pref_model);
                            form.toggle(
                                "自动更新目录",
                                Some("一天最多尝试一次"),
                                &mut self.pref_auto_update,
                            );
                            form.checkbox(
                                "发送诊断信息",
                                Some("不包含对话内容"),
                                &mut self.checkbox,
                            );
                        });
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            Badge::new(if self.prefs.dirty {
                                "有未保存更改"
                            } else {
                                "已保存"
                            })
                            .tone(if self.prefs.dirty {
                                Tone::Warning
                            } else {
                                Tone::Success
                            })
                            .show(ui);
                            if Button::primary("保存")
                                .enabled(self.prefs.dirty)
                                .show(ui)
                                .clicked()
                            {
                                self.prefs.dirty = false;
                                self.notify(ui.ctx(), "偏好已保存（示例）");
                            }
                        });
                    });
            });
            row.col(ColSpan::new(24).sm(12), |ui| {
                Card::new().title("菜单").show(ui, |ui| {
                    MenuButton::new("更多操作")
                        .icon(Icon::MoreHorizontal)
                        .show(ui, |ui| {
                            if menu_item(ui, "重命名", Some(Icon::FileText), None, true).clicked()
                            {
                                self.notify(ui.ctx(), "已选择：重命名");
                            }
                            if menu_item(ui, "复制链接", Some(Icon::Copy), None, true).clicked()
                            {
                                self.notify(ui.ctx(), "已选择：复制链接");
                            }
                            menu_separator(ui);
                            menu_item(ui, "删除", Some(Icon::Trash), None, false);
                        });
                });
            });
            row.col(ColSpan::new(24).sm(12), |ui| {
                Card::new().title("快捷键").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        danmo_ui_egui::feedback::kbd(
                            ui,
                            Keybinding::key(Key::K).command().current_platform(),
                        );
                        ui.label(
                            RichText::new("命令面板")
                                .size(12.0)
                                .color(theme(ui.ctx()).palette.label_tertiary),
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        danmo_ui_egui::feedback::kbd(
                            ui,
                            Keybinding::key(Key::P).command().shift().current_platform(),
                        );
                        ui.label(
                            RichText::new("快速打开文件")
                                .size(12.0)
                                .color(theme(ui.ctx()).palette.label_tertiary),
                        );
                    });
                });
            });
        });
    }

    fn overlays(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "浮层",
            "模态对话框、确认流程与命令面板。Esc、点击背景与显式按钮都能关闭。",
        );
        let theme = theme(ui.ctx());
        Card::new().title("对话框").show(ui, |ui| {
            ui.horizontal(|ui| {
                if Button::primary("重命名会话").show(ui).clicked() {
                    self.dialog_name = "重构方案讨论".to_owned();
                    self.dialog_open = true;
                }
                if Button::danger("删除会话")
                    .icon(Icon::Trash)
                    .show(ui)
                    .clicked()
                {
                    self.confirm_open = true;
                }
                if Button::new("打开命令面板")
                    .icon(Icon::Command)
                    .show(ui)
                    .clicked()
                {
                    self.palette.open();
                }
            });
        });
        ui.add_space(14.0);
        Card::new().title("空状态").show(ui, |ui| {
            EmptyState::new(Icon::FileText, "还没有打开文档")
                .description("从左侧选择一个文件，或让 Agent 创建一份新的 Markdown。")
                .action("新建文档")
                .show(ui);
        });
        let _ = theme;
    }
    fn chrome(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "应用外壳",
            "顶部 AppBar、悬浮 Tooltip 与遮罩抽屉；页面 chrome 也由同一套令牌驱动。",
        );

        AppBar::new("Danmo Work")
            .subtitle("项目 / 重构方案")
            .leading(|ui| {
                IconButton::new(Icon::ChevronLeft, "返回")
                    .size(ControlSize::Small)
                    .show(ui);
            })
            .actions(|ui| {
                IconButton::new(Icon::Search, "搜索").show(ui);
                IconButton::new(Icon::PanelRight, "打开检查器").show(ui);
                Button::primary("运行")
                    .icon(Icon::Play)
                    .size(ControlSize::Small)
                    .show(ui);
            })
            .show(ui);
        ui.add_space(18.0);

        Card::new()
            .title("Tooltip")
            .subtitle("悬停查看；延迟与位置沿用 egui，样式来自主题")
            .show(ui, |ui| {
                Stack::row().gap(10.0).wrap(true).show(ui, |ui| {
                    let save = Button::primary("保存").icon(Icon::Check).show(ui);
                    Tooltip::new("保存到本地")
                        .shortcut(Keybinding::key(Key::S).command())
                        .show(&save);

                    let copy = Button::new("复制").icon(Icon::Copy).show(ui);
                    Tooltip::new("复制当前选区").show(&copy);

                    let icon_only = IconButton::new(Icon::Refresh, "刷新").show(ui);
                    Tooltip::new("重新加载文档").show(&icon_only);
                });
            });
        ui.add_space(14.0);

        Card::new()
            .title("抽屉")
            .subtitle("覆盖式侧栏：遮罩、滑入动画、Esc / 遮罩 / 关闭按钮")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if Button::new("打开左抽屉")
                        .icon(Icon::Sidebar)
                        .show(ui)
                        .clicked()
                    {
                        self.drawer_left = true;
                    }
                    if Button::new("打开右抽屉")
                        .icon(Icon::PanelRight)
                        .show(ui)
                        .clicked()
                    {
                        self.drawer_right = true;
                    }
                    ui.label(
                        RichText::new("抽屉内容是任意 Ui；演示里放了导航与检查器。")
                            .size(12.0)
                            .color(theme(ui.ctx()).palette.label_tertiary),
                    );
                });
            });
    }

    fn show_drawers(&mut self, ctx: &egui::Context) {
        Drawer::left("gallery-drawer-left", &mut self.drawer_left)
            .motion(danmo_ui::motion::SNAPPY)
            .title("导航")
            .subtitle("左抽屉 · 300pt")
            .width(300.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("抽屉内容：工作区")
                        .size(12.0)
                        .color(theme(ui.ctx()).palette.label_tertiary),
                );
                ui.add_space(6.0);
                ListRow::new("会话")
                    .icon(Icon::Sparkles)
                    .selected(true)
                    .show(ui);
                ListRow::new("文件").icon(Icon::FileText).show(ui);
                ListRow::new("轨迹")
                    .icon(Icon::GitBranch)
                    .trailing("3")
                    .show(ui);
                ui.add_space(12.0);
                Notice::info("覆盖式抽屉")
                    .body("打开时遮罩内容区，Esc、点击遮罩或关闭按钮都能收起。")
                    .show(ui);
            });

        Drawer::right("gallery-drawer-right", &mut self.drawer_right)
            .motion(danmo_ui::motion::SNAPPY)
            .title("检查器")
            .subtitle("右抽屉 · 360pt")
            .width(360.0)
            .show(ctx, |ui| {
                Inspector::new("Turn #128")
                    .subtitle("运行中 · 3/12 步")
                    .show(ui, |ui| {
                        inspector_section(ui, "run", "运行信息", |ui| {
                            danmo_ui_egui::layout::property_row(ui, "模型", "claude-sonnet-4.6");
                            danmo_ui_egui::layout::property_row(ui, "预算", "42%");
                        });
                        inspector_section(ui, "tools", "工具调用", |ui| {
                            Badge::new("read_file").tone(Tone::Success).show(ui);
                            ui.add_space(4.0);
                            Badge::new("git_diff").tone(Tone::Accent).show(ui);
                        });
                    });
            });
    }
}

fn color_cell(ui: &mut egui::Ui, name: &str, color: Color32, theme: &Theme) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(160.0, 46.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(theme.radius.button), color);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(theme.radius.button),
            Stroke::new(1.0, theme.palette.border),
            egui::StrokeKind::Inside,
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(name)
                .size(11.5)
                .color(theme.palette.label_secondary),
        );
        let hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        ui.label(
            RichText::new(hex)
                .size(10.5)
                .color(theme.palette.label_quaternary),
        );
    });
}

fn sample_tree() -> Vec<TreeItem> {
    vec![
        TreeItem::new("danmo-work", "danmo-work")
            .icon(Icon::Folder)
            .child(
                TreeItem::new("native", "native")
                    .icon(Icon::Folder)
                    .child(TreeItem::new("app", "danmo-app").icon(Icon::Code))
                    .child(TreeItem::new("file-stage", "danmo-file-stage").icon(Icon::Code)),
            )
            .child(
                TreeItem::new("core", "core")
                    .icon(Icon::Folder)
                    .child(
                        TreeItem::new("runtime", "runtime")
                            .icon(Icon::Code)
                            .badge("3"),
                    )
                    .child(TreeItem::new("service", "service").icon(Icon::Code)),
            )
            .child(
                TreeItem::new("docs", "docs")
                    .icon(Icon::Folder)
                    .child(TreeItem::new("refactor", "重构拆分方案.md").icon(Icon::FileText)),
            ),
        TreeItem::new("danmo-agent", "danmo-agent")
            .icon(Icon::Folder)
            .child(TreeItem::new("agent-core", "agent-core").icon(Icon::Code))
            .child(TreeItem::new("agentd", "agentd").icon(Icon::Terminal)),
    ]
}
