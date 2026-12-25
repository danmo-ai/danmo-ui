//! Browser demo for the Danmo design system.
//!
//! The native component gallery lives in `examples/component-gallery`; this
//! example intentionally depends only on the design system crates so the wasm
//! bundle stays small and avoids PDF / Office / tree-sitter dependencies.

use danmo_ui_core::{
    all_themes, motion, theme_info, Icon, Keybinding, Theme, ThemeMode, DEFAULT_THEME_ID,
};
use danmo_ui_egui::{
    apply_theme, fonts, theme, virtual_list, ActionCard, AppBar, Badge, Button, ButtonVariant,
    Card, CheckboxGroup, ColSpan, Collapse, ColorPicker, ControlSize, CountBadge, DateTimeField,
    Drawer, IconButton, InputNumber, ListRow, Notice, PillTabs, Progress, RadioGroup, RangeSlider,
    RangeValue, Row, SectionTabs, Select, Skeleton, Slider, Stack, StackedBarChart, StackedPoint,
    StatusChip, Switch, TabItem, Table, TableColumn, Tabs, TextInput, ToastHost, Tone, Tooltip,
    TreeItem, TreeState,
};
use egui::{Align, Color32, Context, Layout, Margin, RichText, ScrollArea, Sense, Vec2};

const WEB_FONT: &[u8] = include_bytes!("../assets/DanmoSansSC.ttf");
const WEB_FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/DanmoSansSC-SemiBold.ttf");

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([640.0, 520.0])
            .with_title("Danmo UI · Web 演示"),
        ..Default::default()
    };
    eframe::run_native(
        "Danmo UI · Web 演示",
        options,
        Box::new(|cc| Ok(Box::new(WebDemo::new_headless(&cc.egui_ctx)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    // The browser entry point is the wasm-bindgen `start` function below.
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub async fn start() -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen::{JsCast, JsValue};

    console_error_panic_hook::set_once();
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("no document"))?;
    if let Some(loading) = document.get_element_by_id("loading") {
        loading.remove();
    }
    let canvas = document
        .get_element_by_id("danmo_canvas")
        .ok_or_else(|| JsValue::from_str("missing #danmo_canvas"))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| JsValue::from_str("#danmo_canvas is not a canvas"))?;
    let options = eframe::WebOptions {
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(|cc| Ok(Box::new(WebDemo::new_headless(&cc.egui_ctx)))),
        )
        .await
}

struct WebDemo {
    theme_id: &'static str,
    mode: ThemeMode,
    section: usize,
    nav_open: bool,
    nav_drawer: bool,
    toasts: ToastHost,
    text: String,
    number: f64,
    slider: f32,
    radio: usize,
    checks: [bool; 3],
    switch: bool,
    tab: usize,
    tree: TreeState,
    tree_selected: Option<String>,
    progress: f32,
    drawer_left: bool,
    drawer_right: bool,
    pill_tab: usize,
    section_tab: usize,
    table_selected: Option<usize>,
    range: RangeValue,
    accent: Color32,
    date_value: String,
    virtual_tree: TreeState,
    virtual_selected: Option<String>,
    big_tree: Vec<TreeItem>,
}

const SECTIONS: [(&str, &str); 7] = [
    ("overview", "概览"),
    ("themes", "主题"),
    ("buttons", "按钮"),
    ("inputs", "输入"),
    ("feedback", "反馈"),
    ("layout", "布局与导航"),
    ("chrome", "应用外壳"),
];

#[cfg(target_arch = "wasm32")]
fn section_slug(index: usize) -> &'static str {
    SECTIONS
        .get(index)
        .map(|(slug, _)| *slug)
        .unwrap_or("overview")
}

fn section_from_slug(slug: &str) -> Option<usize> {
    SECTIONS.iter().position(|(name, _)| *name == slug)
}

#[cfg(target_arch = "wasm32")]
fn query_param(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

#[cfg(target_arch = "wasm32")]
fn sync_url(section: usize, theme_id: &str, mode: ThemeMode) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let appearance = if mode.is_dark() { "dark" } else { "light" };
    let href = format!(
        "?section={}&theme={theme_id}&mode={appearance}",
        section_slug(section)
    );
    let _ = window.history().and_then(|history| {
        history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&href))
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn query_param(_name: &str) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn sync_url(_section: usize, _theme_id: &str, _mode: ThemeMode) {}

impl WebDemo {
    fn new_headless(ctx: &Context) -> Self {
        danmo_ui_egui::install(ctx);
        fonts::install_embedded_fonts(
            ctx,
            fonts::EmbeddedFont {
                name: "danmo-web-cjk",
                bytes: WEB_FONT.to_vec(),
                index: 0,
            },
            Some(fonts::EmbeddedFont {
                name: "danmo-web-cjk-semibold",
                bytes: WEB_FONT_SEMIBOLD.to_vec(),
                index: 0,
            }),
        );
        let section = query_param("section")
            .and_then(|slug| section_from_slug(&slug))
            .unwrap_or(0);
        let theme_id = query_param("theme")
            .and_then(|id| theme_info(&id).map(|info| info.id))
            .unwrap_or(DEFAULT_THEME_ID);
        let mode = match query_param("mode").as_deref() {
            Some("light") => ThemeMode::Light,
            _ => ThemeMode::Dark,
        };
        let mut demo = Self {
            theme_id,
            mode,
            section,
            nav_open: true,
            nav_drawer: false,
            toasts: ToastHost::new(),
            text: "danmo-work".to_owned(),
            number: 120.0,
            slider: 42.0,
            radio: 0,
            checks: [true, false, true],
            switch: true,
            tab: 0,
            tree: TreeState::new(),
            tree_selected: Some("runtime".to_owned()),
            progress: 0.62,
            drawer_left: query_param("drawer").as_deref() == Some("left"),
            drawer_right: query_param("drawer").as_deref() == Some("right"),
            pill_tab: 0,
            section_tab: 0,
            table_selected: None,
            range: RangeValue::new(20.0, 80.0),
            accent: Color32::from_rgb(0x0a, 0x84, 0xff),
            date_value: "2026-12-08 09:30".to_owned(),
            virtual_tree: TreeState::new(),
            virtual_selected: None,
            big_tree: (0..1000)
                .map(|index| {
                    TreeItem::new(format!("n{index}"), format!("node-{index:04}"))
                        .icon(Icon::FileText)
                })
                .collect(),
        };
        demo.tree.expand_all(&tree_items());
        apply_theme(ctx, &Theme::named(demo.theme_id, demo.mode));
        sync_url(section, demo.theme_id, demo.mode);
        demo
    }

    /// Select a bundled theme, keeping the current appearance.
    fn set_theme(&mut self, ctx: &Context, id: &str) {
        self.theme_id = theme_info(id).map_or(DEFAULT_THEME_ID, |info| info.id);
        self.apply(ctx);
    }

    /// Select an appearance for the current theme.
    fn set_mode(&mut self, ctx: &Context, mode: ThemeMode) {
        self.mode = mode;
        self.apply(ctx);
    }

    fn apply(&self, ctx: &Context) {
        apply_theme(ctx, &Theme::named(self.theme_id, self.mode));
        sync_url(self.section, self.theme_id, self.mode);
    }

    fn set_section(&mut self, index: usize) {
        self.section = index;
        sync_url(self.section, self.theme_id, self.mode);
    }

    fn notify(&mut self, ctx: &Context, text: &str) {
        self.toasts.success(ctx, text);
    }

    fn intro(ui: &mut egui::Ui, title: &str, description: &str) {
        let theme = theme(ui.ctx());
        ui.label(
            RichText::new(title)
                .size(26.0)
                .strong()
                .color(theme.palette.label_primary),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(description)
                .size(13.0)
                .color(theme.palette.label_tertiary),
        );
        ui.add_space(20.0);
    }

    fn section(&mut self, ui: &mut egui::Ui) {
        match self.section {
            0 => self.overview(ui),
            1 => self.themes(ui),
            2 => self.buttons(ui),
            3 => self.inputs(ui),
            4 => self.feedback(ui),
            5 => self.layout(ui),
            _ => self.chrome(ui),
        }
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "Danmo UI",
            "Native 设计系统的浏览器演示：同一套 Token 与组件，也可以编译为 WebAssembly。",
        );
        let theme = theme(ui.ctx());
        Card::new().fill(theme.palette.bg_base).padding(24.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                Badge::new("WebAssembly").tone(Tone::Accent).show(ui);
                Badge::new("egui 0.38").show(ui);
                Badge::new("glow / WebGL2").show(ui);
                Badge::new("MIT").tone(Tone::Success).show(ui);
            });
            ui.add_space(14.0);
            ui.label(
                RichText::new("不依赖 Chromium 的 UI，也能在浏览器里预览")
                    .size(30.0)
                    .strong()
                    .color(theme.palette.label_primary),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "桌面端使用 eframe + wgpu 原生渲染；此页面是独立的 wasm 演示，\n仅依赖 danmo-ui-core 与 danmo-ui-egui。",
                )
                .size(13.5)
                .color(theme.palette.label_secondary),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                if Button::primary("浏览组件")
                    .icon(Icon::Sparkles)
                    .show(ui)
                    .clicked()
                {
                    self.set_section(2);
                }
                if Button::new("切换主题")
                    .icon(Icon::Palette)
                    .show(ui)
                    .clicked()
                {
                    self.set_section(1);
                }
            });
        });

        ui.add_space(16.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 24.0) / 3.0;
            for (title, text, icon) in [
                (
                    "Native-first",
                    "桌面仍走原生窗口，浏览器只是可选演示目标。",
                    Icon::Sparkles,
                ),
                (
                    "同一套 Token",
                    "颜色、字号、间距、圆角全部来自 danmo-ui-core。",
                    Icon::Palette,
                ),
                (
                    "可复用组件",
                    "按钮、输入、导航、反馈与 Shell 组件在这里同样可用。",
                    Icon::Grid,
                ),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        Card::new().show(ui, |ui| {
                            icon.paint(
                                ui.painter(),
                                egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(20.0)),
                                theme.palette.accent,
                            );
                            ui.add_space(26.0);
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
            }
        });
    }

    fn themes(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "主题",
            "JSON token 主题：theme.json 为默认，themes.json 覆盖各自的 token。",
        );
        let theme = theme(ui.ctx());
        Card::new()
            .title("主题")
            .subtitle("点击切换，主题与明暗状态写入 URL")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
                    for info in all_themes() {
                        let preview = Theme::named(info.id, self.mode);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(150.0, 78.0), Sense::click());
                        let radius = egui::CornerRadius::same(theme.radius.card);
                        let swatch = preview.swatch();
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 38.0)),
                            egui::CornerRadius::ZERO,
                            swatch.stage,
                        );
                        let mut x = rect.left();
                        for (color, width) in [
                            (swatch.sidebar, 22.0),
                            (swatch.surface, 40.0),
                            (swatch.primary, 10.0),
                            (swatch.accent, 6.0),
                        ] {
                            let band = egui::Rect::from_min_size(
                                egui::Pos2::new(x, rect.top()),
                                Vec2::new(width, 38.0),
                            );
                            ui.painter()
                                .rect_filled(band, egui::CornerRadius::ZERO, color);
                            x += width;
                        }
                        ui.painter().rect_stroke(
                            rect,
                            radius,
                            egui::Stroke::new(1.0, theme.palette.border),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            egui::Pos2::new(rect.left() + 8.0, rect.bottom() - 25.0),
                            egui::Align2::LEFT_CENTER,
                            info.name,
                            egui::FontId::proportional(11.0),
                            theme.palette.label_primary,
                        );
                        ui.painter().text(
                            egui::Pos2::new(rect.left() + 8.0, rect.bottom() - 10.0),
                            egui::Align2::LEFT_CENTER,
                            info.id,
                            egui::FontId::proportional(9.5),
                            theme.palette.label_tertiary,
                        );
                        let selected = self.theme_id == info.id;
                        if selected {
                            ui.painter().rect_stroke(
                                rect,
                                radius,
                                egui::Stroke::new(1.5, theme.palette.accent),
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
    }

    fn buttons(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "按钮",
            "主要、次要、幽灵、危险与链接变体；尺寸、图标、快捷键与加载状态。",
        );
        let theme = theme(ui.ctx());
        Card::new().title("按钮变体").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if Button::primary("保存更改")
                    .icon(Icon::Check)
                    .show(ui)
                    .clicked()
                {
                    self.notify(ui.ctx(), "已保存（Web 演示）");
                }
                if Button::new("预览").icon(Icon::Play).show(ui).clicked() {
                    self.notify(ui.ctx(), "预览已打开（Web 演示）");
                }
                if Button::ghost("更多")
                    .icon(Icon::MoreHorizontal)
                    .show(ui)
                    .clicked()
                {
                    self.notify(ui.ctx(), "更多操作（Web 演示）");
                }
                if Button::danger("删除").icon(Icon::Trash).show(ui).clicked() {
                    self.notify(ui.ctx(), "删除（Web 演示）");
                }
                Button::new("文档").variant(ButtonVariant::Link).show(ui);
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                Button::new("Small").size(ControlSize::Small).show(ui);
                Button::new("Medium").show(ui);
                Button::new("Large").size(ControlSize::Large).show(ui);
                Button::primary("加载中").loading(true).show(ui);
                Button::new("禁用").enabled(false).show(ui);
                Button::new("快捷键")
                    .shortcut(Keybinding::key(egui::Key::S).command())
                    .show(ui);
            });
        });
        ui.add_space(14.0);
        Card::new().title("图标按钮").show(ui, |ui| {
            ui.horizontal(|ui| {
                IconButton::new(Icon::Search, "搜索").show(ui);
                IconButton::new(Icon::Copy, "复制").show(ui);
                IconButton::new(Icon::Refresh, "刷新").show(ui);
                IconButton::new(Icon::Sliders, "设置").show(ui);
                IconButton::new(Icon::PanelRight, "面板")
                    .selected(true)
                    .show(ui);
                IconButton::new(Icon::Close, "关闭")
                    .variant(ButtonVariant::Secondary)
                    .show(ui);
            });
        });
        let _ = theme;
    }

    fn inputs(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "输入",
            "文本框、数字、滑块、单选与复选共享焦点环与无障碍名称。",
        );
        Card::new().title("文本与数字").show(ui, |ui| {
            TextInput::new(&mut self.text)
                .label("项目名称")
                .hint("例如 danmo-work")
                .icon(Icon::Folder)
                .show(ui);
            ui.add_space(12.0);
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
        });
        ui.add_space(14.0);
        Card::new().title("选择").show(ui, |ui| {
            Switch::new(&mut self.switch, "自动同步").show(ui);
            ui.add_space(10.0);
            RadioGroup::new(
                "web-radio",
                &mut self.radio,
                &[(0, "串行"), (1, "并行"), (2, "自动")],
            )
            .label("工具调度")
            .horizontal()
            .show(ui);
            ui.add_space(10.0);
            CheckboxGroup::new(
                "web-checks",
                &mut self.checks,
                &["工具审批", "自动同步", "离线模式"],
            )
            .label("功能开关")
            .horizontal()
            .show(ui);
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
                ColorPicker::new("web-accent", &mut self.accent)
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
                DateTimeField::new("web-date", &mut self.date_value)
                    .label("开始时间")
                    .with_time(true)
                    .show(ui);
            });
    }

    fn feedback(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "反馈",
            "Badge、StatusChip、Notice、Progress、图表与状态点。",
        );
        let theme = theme(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (label, tone) in [
                ("待运行", Tone::Neutral),
                ("运行中", Tone::Accent),
                ("已完成", Tone::Success),
                ("有风险", Tone::Warning),
                ("已失败", Tone::Danger),
            ] {
                Badge::new(label).tone(tone).dot().show(ui);
            }
        });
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
        ui.add_space(14.0);
        Card::new().title("进度与通知").show(ui, |ui| {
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
            Progress::new(self.progress).show(ui);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if Button::new("显示 Toast").show(ui).clicked() {
                    self.notify(ui.ctx(), "这是一条 Web Toast");
                }
                Button::new("成功").icon(Icon::Check).show(ui);
            });
            ui.add_space(12.0);
            Card::new()
                .title("堆叠柱状图")
                .subtitle("StackedBarChart · 图例与可访问摘要")
                .show(ui, |ui| {
                    let points = [
                        StackedPoint::new("12/01").push(120_000.0).push(24_000.0),
                        StackedPoint::new("12/02").push(640_000.0).push(62_000.0),
                        StackedPoint::new("12/03").push(310_000.0).push(41_000.0),
                    ];
                    StackedBarChart::new(
                        "web-stacked",
                        &points,
                        &[("输入", Tone::Accent), ("输出", Tone::Neutral)],
                    )
                    .height(130.0)
                    .show(ui);
                });
            ui.add_space(12.0);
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
                });
            ui.add_space(12.0);
            Notice::info("目录已更新")
                .body("Provider Index 的 hash 未变化，本次只更新已启用的 Provider Shard。")
                .show(ui);
            ui.add_space(8.0);
            Notice::warning("模型尚未缓存")
                .body("离线状态下无法解析该模型，请刷新 Provider 或显式注册自定义模型。")
                .show(ui);
        });
        let _ = theme;
    }

    fn layout(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "布局与导航",
            "Card、Collapse、ActionCard、ListRow、Tree、Tabs 与虚拟列表。",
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
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 12.0) / 2.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("折叠与操作").show(ui, |ui| {
                    Collapse::new("web-collapse", "迁移阶段")
                        .subtitle("3 项")
                        .open(true)
                        .show(ui, |ui| {
                            ListRow::new("Phase 2").trailing("只读文档").show(ui);
                            ListRow::new("Phase 3").trailing("Native 主工作流").show(ui);
                            ListRow::new("Phase 5").trailing("Office 基础编辑").show(ui);
                        });
                    ui.add_space(10.0);
                    let action = ActionCard::new(Icon::Sparkles, "Native 文档工作台")
                        .description(
                            "Markdown、代码、PDF 与 Office 只读 Surface 共享同一套设计令牌。",
                        )
                        .action("打开")
                        .show(ui);
                    if action.is_some_and(|response| response.clicked()) {
                        self.notify(ui.ctx(), "ActionCard：打开（Web 演示）");
                    }
                });
            });
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                Card::new().title("树与页签").show(ui, |ui| {
                    self.tree.show(ui, &tree_items(), &mut self.tree_selected);
                    ui.add_space(8.0);
                    let tabs = [
                        TabItem::new("会话").icon(Icon::Sparkles),
                        TabItem::new("文件").icon(Icon::FileText),
                        TabItem::new("轨迹").icon(Icon::GitBranch).badge("3"),
                    ];
                    Tabs::new("web-tabs", &mut self.tab, &tabs).show(ui);
                });
            });
        });
        ui.add_space(14.0);
        Card::new()
            .title("紧凑页签")
            .subtitle("PillTabs 用于工作区切换，SectionTabs 用于页面内分区")
            .show(ui, |ui| {
                let pills = [
                    TabItem::new("全部").badge("8"),
                    TabItem::new("进行中").icon(Icon::Play).badge("3"),
                    TabItem::new("已归档"),
                ];
                PillTabs::new("web-pills", &mut self.pill_tab, &pills).show(ui);
                ui.add_space(14.0);
                let sections = [
                    TabItem::new("大纲"),
                    TabItem::new("变更").icon(Icon::GitBranch),
                    TabItem::new("历史"),
                ];
                SectionTabs::new("web-sections", &mut self.section_tab, &sections).show(ui);
            });
        ui.add_space(14.0);
        let columns = [
            TableColumn::new("步骤").width(70.0),
            TableColumn::new("类型"),
            TableColumn::new("耗时").width(90.0),
        ];
        Card::new()
            .title("虚拟表格")
            .subtitle("1000 行；仅渲染可见窗口")
            .show(ui, |ui| {
                Table::new("web-table", &columns, 1000)
                    .max_height(180.0)
                    .selection(&mut self.table_selected)
                    .show(ui, |ui, row, column| {
                        let text = match column {
                            0 => format!("#{:04}", row + 1),
                            1 if row % 7 == 0 => "工具调用".to_owned(),
                            _ => "文本".to_owned(),
                        };
                        ui.label(RichText::new(text).size(12.0).color(if column == 0 {
                            theme.palette.label_tertiary
                        } else {
                            theme.palette.label_secondary
                        }));
                    });
            });
        ui.add_space(14.0);
        Card::new()
            .title("虚拟树")
            .subtitle("1000 行；只渲染可见行")
            .show(ui, |ui| {
                self.virtual_tree.show_virtual(
                    ui,
                    &self.big_tree,
                    &mut self.virtual_selected,
                    180.0,
                );
            });
        ui.add_space(14.0);
        Card::new()
            .title("虚拟列表")
            .subtitle("仅渲染可见行")
            .show(ui, |ui| {
                let width = ui.available_width();
                ui.allocate_ui(Vec2::new(width, 180.0), |ui| {
                    virtual_list(ui, "web-virtual", 28.0, 2000, |ui, index| {
                        ListRow::new(format!("turn-{index:04}").as_str())
                            .icon(Icon::FileText)
                            .trailing(if index % 7 == 0 { "工具" } else { "文本" })
                            .selected(index == 0)
                            .show(ui);
                    });
                });
            });
        let _ = theme;
    }

    fn chrome(&mut self, ui: &mut egui::Ui) {
        Self::intro(
            ui,
            "应用外壳",
            "AppBar、Tooltip 与遮罩抽屉：页面 chrome 也来自同一套 token。",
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
                Button::primary("运行")
                    .icon(Icon::Play)
                    .size(ControlSize::Small)
                    .show(ui);
            })
            .show(ui);
        ui.add_space(18.0);

        Card::new()
            .title("Tooltip")
            .subtitle("悬停按钮查看；文本与快捷键都走主题样式")
            .show(ui, |ui| {
                Stack::row().gap(10.0).wrap(true).show(ui, |ui| {
                    let save = Button::primary("保存").icon(Icon::Check).show(ui);
                    Tooltip::new("保存到本地")
                        .shortcut(Keybinding::key(egui::Key::S).command())
                        .show(&save);
                    let copy = Button::new("复制").icon(Icon::Copy).show(ui);
                    Tooltip::new("复制当前选区").show(&copy);
                });
            });
        ui.add_space(14.0);

        Card::new()
            .title("抽屉")
            .subtitle("遮罩、滑入动画，Esc / 遮罩 / 关闭按钮均可收起")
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
                });
            });
    }

    fn show_drawers(&mut self, ctx: &Context) {
        let theme = theme(ctx);
        Drawer::left("web-drawer-left", &mut self.drawer_left)
            .motion(motion::SNAPPY)
            .title("导航")
            .subtitle("左抽屉 · 300pt")
            .width(300.0)
            .show(ctx, |ui| {
                ListRow::new("概览")
                    .icon(Icon::Sparkles)
                    .selected(true)
                    .show(ui);
                ListRow::new("会话").icon(Icon::FileText).show(ui);
                ListRow::new("轨迹")
                    .icon(Icon::GitBranch)
                    .trailing("3")
                    .show(ui);
                ui.add_space(12.0);
                ui.label(
                    RichText::new("抽屉内容是任意 Ui，打开时遮罩内容区。")
                        .size(12.0)
                        .color(theme.palette.label_tertiary),
                );
            });

        Drawer::right("web-drawer-right", &mut self.drawer_right)
            .motion(motion::SNAPPY)
            .title("检查器")
            .subtitle("右抽屉 · 360pt")
            .width(360.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Turn #128 · 运行中")
                        .size(13.0)
                        .color(theme.palette.label_secondary),
                );
                ui.add_space(10.0);
                Card::new().title("运行信息").show(ui, |ui| {
                    ui.label(
                        RichText::new("模型  claude-sonnet-4.6")
                            .size(12.0)
                            .color(theme.palette.label_tertiary),
                    );
                    ui.label(
                        RichText::new("预算  42%")
                            .size(12.0)
                            .color(theme.palette.label_tertiary),
                    );
                });
            });
    }

    fn show_toast(&mut self, ctx: &Context) {
        self.toasts.show(ctx);
    }
}

impl eframe::App for WebDemo {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let theme = Theme::named(self.theme_id, self.mode);
        let spacing = theme.spacing;

        egui::Panel::top("web-top")
            .exact_size(52.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.palette.bg_base)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(8),
                        theme.palette.accent,
                    );
                    Icon::Sparkles.paint_with(
                        ui.painter(),
                        rect.shrink(5.0),
                        egui::Stroke::new(1.6, theme.palette.label_on_accent),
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
                        RichText::new("Web 演示")
                            .size(13.0)
                            .color(theme.palette.label_tertiary),
                    );
                    ui.add_space(8.0);
                    Badge::new("wasm32")
                        .tone(Tone::Accent)
                        .bordered(false)
                        .show(ui);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut current = self.theme_id;
                        let options: Vec<(&'static str, &'static str)> = all_themes()
                            .iter()
                            .map(|info| (info.id, info.name))
                            .collect();
                        if Select::new("web-theme", &mut current, &options)
                            .width(150.0)
                            .show(ui)
                            .changed()
                        {
                            self.set_theme(&ctx, current);
                        }
                        let (icon, label) = if self.mode.is_dark() {
                            (Icon::Sun, "切换到浅色")
                        } else {
                            (Icon::Moon, "切换到深色")
                        };
                        if IconButton::new(icon, label).show(ui).clicked() {
                            self.set_mode(&ctx, self.mode.toggled());
                        }
                        if IconButton::new(Icon::Code, "查看源码").show(ui).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(
                                "https://github.com/danmo-ai/danmo-ui",
                            ));
                        }
                        if IconButton::new(Icon::Sidebar, "切换导航")
                            .selected(self.nav_open || self.nav_drawer)
                            .show(ui)
                            .clicked()
                        {
                            let docked = ctx.content_rect().width()
                                >= 200.0 + danmo_ui_core::spec::layout::COMPACT;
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
            && ctx.content_rect().width() >= 200.0 + danmo_ui_core::spec::layout::COMPACT;
        if dock_nav {
            egui::Panel::left("web-nav")
                .exact_size(200.0)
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
                    let icons = [
                        Icon::Sparkles,
                        Icon::Palette,
                        Icon::Command,
                        Icon::Keyboard,
                        Icon::Alert,
                        Icon::List,
                        Icon::Sidebar,
                    ];
                    for (index, ((_, label), icon)) in SECTIONS.iter().zip(icons).enumerate() {
                        if ListRow::new(label)
                            .icon(icon)
                            .selected(self.section == index)
                            .show(ui)
                            .clicked()
                        {
                            self.set_section(index);
                        }
                    }
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("WebAssembly · glow")
                                .size(11.0)
                                .color(theme.palette.label_quaternary),
                        );
                        ui.label(
                            RichText::new("桌面仍为原生 eframe + wgpu")
                                .size(11.0)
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
                        ui.add_space(24.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(26.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(920.0_f32.min(ui.available_width() - 26.0));
                                self.section(ui);
                                ui.add_space(48.0);
                            });
                        });
                    });
            });

        if !dock_nav {
            let mut open = self.nav_drawer;
            Drawer::left("web-nav-drawer", &mut open)
                .title("组件")
                .show(&ctx, |ui| {
                    for (index, (_, label)) in SECTIONS.iter().enumerate() {
                        if ListRow::new(label)
                            .selected(self.section == index)
                            .show(ui)
                            .clicked()
                        {
                            self.set_section(index);
                            self.nav_drawer = false;
                        }
                    }
                });
            self.nav_drawer = open;
        } else {
            self.nav_drawer = false;
        }

        self.show_drawers(&ctx);
        self.show_toast(&ctx);
        let _ = spacing;
    }
}

fn tree_items() -> Vec<TreeItem> {
    vec![
        TreeItem::new("danmo-work", "danmo-work")
            .icon(Icon::Folder)
            .child(TreeItem::new("native", "native").icon(Icon::Folder))
            .child(TreeItem::new("core", "core").icon(Icon::Folder)),
        TreeItem::new("danmo-agent", "danmo-agent")
            .icon(Icon::Folder)
            .child(TreeItem::new("runtime", "runtime.rs").icon(Icon::Code)),
    ]
}
