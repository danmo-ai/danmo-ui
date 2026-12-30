//! Document pages: Markdown, code, diff, PDF, Office and WebView surfaces.

use std::path::PathBuf;

use danmo_ui::egui::{
    self, Align, Context, Key, Layout, Margin, Modifiers, RichText, ScrollArea, Sense, Vec2,
};
use danmo_ui::prelude::*;
use danmo_ui::{DocumentCapabilities, SavePolicy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceKind {
    Markdown,
    Code,
    Diff,
    Pdf,
    Word,
    Sheet,
    Slides,
    WebView,
    InlineWeb,
    Legacy,
}

struct DocInfo {
    id: &'static str,
    title: &'static str,
    kind: &'static str,
    path: &'static str,
    surface: SurfaceKind,
    policy: SavePolicy,
    capabilities: DocumentCapabilities,
    icon: Icon,
}

pub struct Workbench {
    active: usize,
    docs: Vec<DocInfo>,
    commands: CommandRegistry,
    toasts: ToastHost,
    inspector_open: bool,
    inspector_drawer: bool,
    inspector_docked: bool,
    search_open: bool,
    toc_open: bool,
    source_mode: bool,
    search: String,
    search_focus: bool,
    markdown: MarkdownView,
    code: CodeView,
    diff: DiffView,
    pdf: PdfView,
    word: WordView,
    sheet: SheetView,
    slides: SlidesView,
    web: danmo_webview::WebViewPanel,
    inline_web: danmo_webview::WebViewPanel,
}

impl Workbench {
    pub fn new() -> Self {
        let docs = vec![
            DocInfo {
                id: "refactor",
                title: "重构方案摘要.md",
                kind: "Markdown",
                path: "docs/refactor/ui-layer.md",
                surface: SurfaceKind::Markdown,
                policy: SavePolicy::Editable,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Markdown),
                icon: Icon::FileText,
            },
            DocInfo {
                id: "runtime",
                title: "runtime.rs",
                kind: "Rust",
                path: "native/crates/danmo-agent/runtime.rs",
                surface: SurfaceKind::Code,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Code {
                    language: "Rust".into(),
                }),
                icon: Icon::Code,
            },
            DocInfo {
                id: "diff",
                title: "变更审查 · tool.rs",
                kind: "Diff",
                path: "native/crates/danmo-agent/tool.rs",
                surface: SurfaceKind::Diff,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::READ_ONLY,
                icon: Icon::GitBranch,
            },
            DocInfo {
                id: "pdf",
                title: "UI 方案示例.pdf",
                kind: "PDF",
                path: "assets/samples/sample.pdf",
                surface: SurfaceKind::Pdf,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Pdf),
                icon: Icon::File,
            },
            DocInfo {
                id: "word",
                title: "文档 Surface 示例.docx",
                kind: "Word",
                path: "assets/samples/sample.docx",
                surface: SurfaceKind::Word,
                policy: SavePolicy::Editable,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Word),
                icon: Icon::FileText,
            },
            DocInfo {
                id: "sheet",
                title: "模型目录.xlsx",
                kind: "Sheet",
                path: "assets/samples/sample.xlsx",
                surface: SurfaceKind::Sheet,
                policy: SavePolicy::Editable,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Sheet),
                icon: Icon::Grid,
            },
            DocInfo {
                id: "slides",
                title: "迁移边界.pptx",
                kind: "Slides",
                path: "assets/samples/sample.pptx",
                surface: SurfaceKind::Slides,
                policy: SavePolicy::Editable,
                capabilities: DocumentCapabilities::for_kind(&danmo_ui::DocumentKind::Slides),
                icon: Icon::PanelRight,
            },
            DocInfo {
                id: "web",
                title: "BetterOffice（WebView）",
                kind: "WebView",
                path: "https://betteroffice.dev",
                surface: SurfaceKind::WebView,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::READ_ONLY,
                icon: Icon::ExternalLink,
            },
            DocInfo {
                id: "legacy",
                title: "legacy.usheet.json",
                kind: "Univer IR",
                path: "archive/legacy.usheet.json",
                surface: SurfaceKind::Legacy,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::READ_ONLY,
                icon: Icon::File,
            },
            DocInfo {
                id: "inline-web",
                title: "内联 HTML（WebView）",
                kind: "WebView",
                path: "inline://webview",
                surface: SurfaceKind::InlineWeb,
                policy: SavePolicy::ReadOnly,
                capabilities: DocumentCapabilities::READ_ONLY,
                icon: Icon::ExternalLink,
            },
        ];
        let mut workbench = Self {
            active: 0,
            docs,
            commands: CommandRegistry::new(),
            toasts: ToastHost::new(),
            inspector_open: true,
            inspector_drawer: false,
            inspector_docked: true,
            search_open: false,
            toc_open: true,
            source_mode: false,
            search: String::new(),
            search_focus: false,
            markdown: MarkdownView::with_title(MARKDOWN_SOURCE, "重构方案摘要.md").with_base_dir(
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/samples"),
            ),
            code: CodeView::new(CODE_SOURCE, Language::Rust).font_size(12.5),
            diff: DiffView::new(DIFF_OLD, DIFF_NEW, Language::Rust),
            pdf: PdfView::from_bytes(PDF_SAMPLE.to_vec()).expect("sample pdf"),
            word: WordView::from_bytes(WORD_SAMPLE.to_vec()).expect("sample docx"),
            sheet: SheetView::from_bytes(SHEET_SAMPLE.to_vec()).expect("sample xlsx"),
            web: danmo_webview::WebViewPanel::new("https://betteroffice.dev"),
            inline_web: danmo_webview::WebViewPanel::with_html(INLINE_PAGE),
            slides: SlidesView::from_bytes(SLIDES_SAMPLE.to_vec())
                .expect("sample pptx")
                .with_image_picker(|| {
                    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../assets/samples/architecture.png");
                    std::fs::read(path)
                        .ok()
                        .map(|bytes| (bytes, "image/png".to_owned()))
                }),
        };
        workbench.build_commands();
        workbench
    }

    fn build_commands(&mut self) {
        self.commands
            .register(Command::new("doc.refactor", "打开：重构方案摘要").category("文档"))
            .register(Command::new("doc.runtime", "打开：runtime.rs").category("文档"))
            .register(Command::new("doc.diff", "打开：变更审查").category("文档"))
            .register(Command::new("doc.pdf", "打开：UI 方案示例.pdf").category("文档"))
            .register(Command::new("doc.word", "打开：文档 Surface 示例.docx").category("文档"))
            .register(Command::new("doc.sheet", "打开：模型目录.xlsx").category("文档"))
            .register(Command::new("doc.slides", "打开：迁移边界.pptx").category("文档"))
            .register(Command::new("doc.web", "打开：BetterOffice（WebView）").category("文档"))
            .register(Command::new("doc.inline-web", "打开：内联 HTML（WebView）").category("文档"))
            .register(Command::new("doc.legacy", "打开：legacy.usheet.json").category("文档"))
            .register(
                Command::new("view.toc", "切换目录")
                    .category("视图")
                    .keyword("toc outline"),
            )
            .register(Command::new("view.source", "切换 Markdown 源码 / 预览").category("视图"))
            .register(Command::new("view.inspector", "切换检查器").category("视图"))
            .register(Command::new("doc.export", "另存副本").category("文件"))
            .register(Command::new("search.focus", "在文档中搜索").category("查找"));
    }

    fn notify(&mut self, ctx: &Context, text: impl Into<String>) {
        self.toasts.success(ctx, text);
    }

    fn doc(&self) -> &DocInfo {
        &self.docs[self.active.min(self.docs.len() - 1)]
    }

    pub fn active_doc(&self) -> usize {
        self.active
    }

    fn toggle_inspector(&mut self, docked: bool) {
        if docked {
            self.inspector_open = !self.inspector_open;
            self.inspector_drawer = false;
        } else if self.inspector_drawer {
            self.inspector_drawer = false;
        } else {
            self.inspector_drawer = true;
            self.inspector_open = true;
        }
    }

    pub fn open_doc(&mut self, index: usize) {
        self.active = index.min(self.docs.len() - 1);
        self.search.clear();
        self.markdown.set_search("");
        self.code.set_search("");
        self.pdf.set_search("");
        self.source_mode = false;
        self.toc_open = true;
    }

    /// Run a document command. Returns `None` when `id` belongs elsewhere,
    /// otherwise whether the document pages should come forward.
    pub fn handle_command(&mut self, ctx: &Context, id: &CommandId) -> Option<bool> {
        self.commands.get(id)?;
        if id.as_str() != "doc.export" {
            if let Some(name) = id.as_str().strip_prefix("doc.") {
                if let Some(index) = self.docs.iter().position(|doc| doc.id == name) {
                    self.open_doc(index);
                }
                return Some(true);
            }
        }
        match id.as_str() {
            "view.toc" => self.toc_open = !self.toc_open,
            "view.source" => self.source_mode = !self.source_mode,
            "view.inspector" => {
                let docked = self.inspector_docked;
                self.toggle_inspector(docked);
            }
            "search.focus" => self.search_focus = true,
            "doc.export" => {
                let title = self.doc().title;
                if self.doc().policy.allows_export() {
                    self.notify(
                        ctx,
                        format!("已请求另存副本：{title}（Host 导出接口待接入）"),
                    );
                } else {
                    self.notify(ctx, "该文档为只读，禁止导出".to_owned());
                }
            }
            _ => {}
        }
        Some(true)
    }

    pub fn commands(&self) -> Vec<Command> {
        self.commands.commands().to_vec()
    }

    pub fn items(&self) -> Vec<web_demo::NavItem> {
        self.docs
            .iter()
            .map(|doc| web_demo::NavItem {
                title: doc.title,
                icon: doc.icon,
                keyword: doc.kind,
            })
            .collect()
    }

    fn sync_search(&mut self) {
        self.markdown.set_search(self.search.clone());
        self.code.set_search(self.search.clone());
        self.diff.set_search(self.search.clone());
        self.pdf.set_search(self.search.clone());
    }

    pub fn sheet_active(&self) -> usize {
        self.sheet.active_sheet()
    }

    pub fn pdf_search_hits(&self) -> usize {
        self.pdf.search_hits()
    }

    pub fn pdf_search(&mut self, query: &str) {
        self.pdf.set_search(query);
    }

    pub fn pdf_select(&mut self, page: usize, start: usize, end: usize) {
        self.pdf.select_range(page, start, end);
    }

    pub fn search_query(&self) -> &str {
        &self.search
    }

    pub fn markdown_search_index(&self) -> usize {
        self.markdown.search_index()
    }

    pub fn search_hits(&self) -> usize {
        match self.doc().surface {
            SurfaceKind::Markdown => self.markdown.search_hits(),
            SurfaceKind::Code => self.code.search_hits(),
            SurfaceKind::Diff => self.diff.search_hits(),
            SurfaceKind::Pdf => self.pdf.search_hits(),
            _ => 0,
        }
    }
}

impl Workbench {
    pub fn show_ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            self.search_focus = true;
        }
        let theme = theme(ctx);
        let palette = theme.palette;
        let window_w = root.available_rect_before_wrap().width();
        let compact = danmo_ui::core::spec::layout::COMPACT;
        let can_dock_inspector = window_w >= 300.0 + compact;
        let dock_inspector = self.inspector_open && can_dock_inspector;
        self.inspector_docked = can_dock_inspector;

        egui::Panel::top("wb-toolbar")
            .exact_size(46.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_page)
                    .inner_margin(Margin::symmetric(10, 0)),
            )
            .show(root, |ui| {
                let toolbar_w = ui.available_width();
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(self.doc().kind)
                            .font(theme.font_id(TextRole::Caption))
                            .color(palette.label_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if matches!(self.doc().surface, SurfaceKind::Markdown) {
                            let label = if self.source_mode { "预览" } else { "源码" };
                            if Button::new(label)
                                .icon(if self.source_mode {
                                    Icon::FileText
                                } else {
                                    Icon::Code
                                })
                                .size(ControlSize::Small)
                                .selected(self.source_mode)
                                .show(ui)
                                .clicked()
                            {
                                self.source_mode = !self.source_mode;
                            }
                        }
                        if matches!(self.doc().surface, SurfaceKind::Code) {
                            let wrap = self.code.is_wrapped();
                            if IconButton::new(Icon::List, "自动换行")
                                .size(ControlSize::Small)
                                .selected(wrap)
                                .show(ui)
                                .clicked()
                            {
                                self.code.set_wrap(!wrap);
                            }
                        }
                        let searchable = matches!(
                            self.doc().surface,
                            SurfaceKind::Markdown | SurfaceKind::Code | SurfaceKind::Diff
                        );
                        let compact_search = toolbar_w < danmo_ui::core::spec::layout::COMPACT;
                        if searchable
                            && compact_search
                            && !self.search_open
                            && self.search.is_empty()
                        {
                            if IconButton::new(Icon::Search, "搜索文档")
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                self.search_open = true;
                                self.search_focus = true;
                            }
                        } else if searchable {
                            let response = TextInput::new(&mut self.search)
                                .search(true)
                                .placeholder("搜索文档…")
                                .accessible_name("搜索文档")
                                .id_salt("wb-search")
                                .width(196.0_f32.min(ui.available_width().max(120.0)))
                                .show(ui);
                            if response.changed() {
                                self.sync_search();
                            }
                            if response.has_focus()
                                && ui.input(|input| input.key_pressed(Key::Escape))
                            {
                                self.search.clear();
                                self.sync_search();
                            }
                            if response.has_focus()
                                && ui.input(|input| input.key_pressed(Key::Enter))
                            {
                                let back = ui.input(|input| input.modifiers.shift);
                                match self.doc().surface {
                                    SurfaceKind::Markdown => {
                                        if back {
                                            self.markdown.search_prev();
                                        } else {
                                            self.markdown.search_next();
                                        }
                                    }
                                    SurfaceKind::Code => {
                                        if back {
                                            self.code.prev_match();
                                        } else {
                                            self.code.next_match();
                                        }
                                    }
                                    SurfaceKind::Diff => {
                                        if back {
                                            self.diff.prev_match();
                                        } else {
                                            self.diff.next_match();
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if self.search_focus {
                                response.request_focus();
                                self.search_focus = false;
                            }
                            if !self.search.is_empty() {
                                ui.add_space(4.0);
                                Badge::new(format!("{} 处匹配", self.search_hits())).show(ui);
                                if matches!(self.doc().surface, SurfaceKind::Markdown)
                                    && self.search_hits() > 0
                                {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}/{}",
                                            self.markdown.search_index() + 1,
                                            self.search_hits()
                                        ))
                                        .size(11.0)
                                        .color(palette.label_tertiary),
                                    );
                                    if IconButton::new(Icon::ChevronUp, "上一个匹配")
                                        .size(ControlSize::Small)
                                        .show(ui)
                                        .clicked()
                                    {
                                        self.markdown.search_prev();
                                    }
                                    if IconButton::new(Icon::ChevronDown, "下一个匹配")
                                        .size(ControlSize::Small)
                                        .show(ui)
                                        .clicked()
                                    {
                                        self.markdown.search_next();
                                    }
                                }
                                if matches!(self.doc().surface, SurfaceKind::Diff) {
                                    if let Some((position, total)) = self.diff.active_match() {
                                        ui.label(
                                            egui::RichText::new(format!("{position}/{total}"))
                                                .size(11.0)
                                                .color(palette.label_tertiary),
                                        );
                                        if IconButton::new(Icon::ChevronUp, "上一个匹配")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.diff.prev_match();
                                        }
                                        if IconButton::new(Icon::ChevronDown, "下一个匹配")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.diff.next_match();
                                        }
                                    }
                                }
                                if matches!(self.doc().surface, SurfaceKind::Code) {
                                    if let Some((position, total)) = self.code.active_match() {
                                        ui.label(
                                            egui::RichText::new(format!("{position}/{total}"))
                                                .size(11.0)
                                                .color(palette.label_tertiary),
                                        );
                                        if IconButton::new(Icon::ChevronUp, "上一个匹配")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.code.prev_match();
                                        }
                                        if IconButton::new(Icon::ChevronDown, "下一个匹配")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.code.next_match();
                                        }
                                    }
                                }
                            }
                        }
                        if matches!(self.doc().surface, SurfaceKind::Markdown)
                            && !self.source_mode
                            && self.markdown.has_selection()
                        {
                            if IconButton::new(Icon::Close, "清除选区")
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                self.markdown.clear_selection();
                            }
                            if IconButton::new(Icon::Copy, "复制选区")
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                self.markdown.copy_selection();
                            }
                        }
                        if matches!(self.doc().surface, SurfaceKind::Markdown)
                            && IconButton::new(Icon::List, "切换目录")
                                .selected(self.toc_open)
                                .show(ui)
                                .clicked()
                        {
                            self.toc_open = !self.toc_open;
                        }
                    });
                });
            });

        if dock_inspector {
            egui::Panel::right("wb-inspector")
                .exact_size(300.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(palette.bg_elevated)
                        .inner_margin(Margin::symmetric(14, 12)),
                )
                .show(root, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        // The floating bar paints over the content; keep values
                        // and chips clear of its 6 px lane.
                        .content_margin(Margin {
                            right: 8,
                            ..Margin::ZERO
                        })
                        .show(ui, |ui| {
                            self.inspector(ui);
                        });
                });
        }

        egui::Panel::bottom("wb-status")
            .exact_size(26.0)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(12, 0)))
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let doc = self.doc();
                    ui.label(
                        RichText::new(doc.path)
                            .size(11.0)
                            .color(palette.label_tertiary),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(doc.kind)
                            .size(11.0)
                            .color(palette.label_quaternary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "搜索 {} · 命中 {}",
                                if self.search.is_empty() {
                                    "—"
                                } else {
                                    self.search.as_str()
                                },
                                self.search_hits()
                            ))
                            .size(11.0)
                            .color(palette.label_tertiary),
                        );
                        ui.add_space(12.0);
                        ui.label(RichText::new("加载完成").size(11.0).color(palette.success));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg_page))
            .show(root, |ui| match self.doc().surface {
                SurfaceKind::Markdown => {
                    ScrollArea::vertical()
                        .id_salt("wb-markdown-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(18.0);
                            ui.horizontal_top(|ui| {
                                ui.add_space(30.0);
                                ui.vertical(|ui| {
                                    let reading = theme.spacing.reading_width;
                                    ui.set_max_width(reading.min(ui.available_width() - 30.0));
                                    if self.source_mode {
                                        self.markdown.show_source(ui);
                                    } else {
                                        self.markdown.show(ui);
                                    }
                                    ui.add_space(60.0);
                                });
                            });
                        });
                }
                SurfaceKind::Code => {
                    self.code.show(ui);
                }
                SurfaceKind::Diff => {
                    ui.add_space(10.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width() - 28.0);
                            self.diff.show(ui);
                        });
                    });
                }
                SurfaceKind::Pdf => {
                    self.pdf.show(ui);
                }
                SurfaceKind::Word => {
                    self.word.show(ui);
                }
                SurfaceKind::Sheet => {
                    self.sheet.show(ui);
                }
                SurfaceKind::Slides => {
                    self.slides.show(ui);
                }
                SurfaceKind::WebView => {
                    self.web.show(ui);
                }
                SurfaceKind::InlineWeb => {
                    self.inline_web.show(ui);
                }
                SurfaceKind::Legacy => {
                    self.legacy_surface(ui);
                }
            });

        if !dock_inspector {
            let mut open = self.inspector_drawer;
            Drawer::right("wb-inspector-drawer", &mut open)
                .title("检查器")
                .show(ctx, |ui| self.inspector(ui));
            self.inspector_drawer = open;
        } else {
            self.inspector_drawer = false;
        }

        self.toasts.show(ctx);
    }

    pub fn actions(&mut self, ui: &mut egui::Ui) {
        let docked = self.inspector_docked;
        let open = if docked {
            self.inspector_open
        } else {
            self.inspector_drawer
        };
        if IconButton::new(Icon::PanelRight, "切换检查器")
            .selected(open)
            .show(ui)
            .clicked()
        {
            self.toggle_inspector(docked);
        }
    }

    pub fn sync_webviews(
        &mut self,
        window: &eframe::EmbeddedViews,
        ctx: &Context,
        output: &egui::PlatformOutput,
    ) {
        self.web.sync(window, ctx, output);
        self.inline_web.sync(window, ctx, output);
    }
}

impl Default for Workbench {
    fn default() -> Self {
        Self::new()
    }
}

impl Workbench {
    fn inspector(&mut self, ui: &mut egui::Ui) {
        let doc = self.doc();
        let title = doc.title;
        let kind = doc.kind;
        let path = doc.path;
        let policy = doc.policy;
        let capabilities = doc.capabilities;
        let surface = doc.surface;
        let doc_id = doc.id;
        Inspector::new(title).subtitle(kind).show(ui, |ui| {
            inspector_section(ui, "meta", "元数据", |ui| {
                danmo_ui_egui::layout::property_row(ui, "路径", path);
                danmo_ui_egui::layout::property_row(ui, "类型", kind);
                danmo_ui_egui::layout::property_row(ui, "ID", doc_id);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    Badge::new(policy.label())
                        .tone(match policy {
                            SavePolicy::Editable => Tone::Success,
                            SavePolicy::SaveCopyOnly => Tone::Warning,
                            SavePolicy::ReadOnly => Tone::Neutral,
                        })
                        .show(ui);
                    Badge::new(if capabilities.read {
                        "可读取"
                    } else {
                        "不可读取"
                    })
                    .show(ui);
                });
            });

            inspector_section(ui, "caps", "能力与写回策略", |ui| {
                let caps = [
                    ("读取", capabilities.read),
                    ("编辑", capabilities.edit),
                    ("保存", capabilities.save),
                    ("另存", capabilities.save_copy),
                    ("搜索", capabilities.search),
                    ("选择", capabilities.selection),
                    ("目录", capabilities.toc),
                ];
                let cap_theme = theme(ui.ctx());
                let cap_palette = cap_theme.palette;
                ui.horizontal_wrapped(|ui| {
                    for (label, enabled) in caps {
                        ui.allocate_ui_with_layout(
                            Vec2::new(62.0, 16.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let color = if enabled {
                                    cap_palette.label_secondary
                                } else {
                                    cap_palette.label_quaternary
                                };
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                (if enabled { Icon::Check } else { Icon::Close }).paint(
                                    ui.painter(),
                                    rect,
                                    color,
                                );
                                ui.label(
                                    RichText::new(label)
                                        .font(cap_theme.font_id(TextRole::Caption))
                                        .color(if enabled {
                                            cap_palette.label_secondary
                                        } else {
                                            cap_palette.label_quaternary
                                        }),
                                );
                            },
                        );
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let save = Button::primary("保存")
                        .icon(Icon::Check)
                        .enabled(capabilities.save && policy == SavePolicy::Editable)
                        .show(ui);
                    if save.clicked() {
                        self.notify(ui.ctx(), format!("已保存：{title}"));
                    }
                    if save.hovered() && policy != SavePolicy::Editable {
                        ui.label(
                            RichText::new("策略不允许写回")
                                .size(11.0)
                                .color(theme(ui.ctx()).palette.label_tertiary),
                        );
                    }
                    if Button::new("另存副本")
                        .icon(Icon::Copy)
                        .enabled(capabilities.export && policy.allows_export())
                        .show(ui)
                        .clicked()
                    {
                        self.notify(
                            ui.ctx(),
                            format!("已请求另存副本：{title}（Host 导出接口待接入）"),
                        );
                    }
                });
            });

            if surface == SurfaceKind::Markdown {
                inspector_section(ui, "toc", "目录", |ui| {
                    if self.toc_open {
                        if let Some(index) = self.markdown.show_toc(ui) {
                            self.notify(ui.ctx(), format!("跳转到标题 #{}", index + 1));
                        }
                    } else {
                        ui.label(
                            RichText::new("目录已隐藏")
                                .size(12.0)
                                .color(theme(ui.ctx()).palette.label_tertiary),
                        );
                    }
                });
            }

            if surface == SurfaceKind::Diff {
                inspector_section(ui, "diff", "变更统计", |ui| {
                    let stats = self.diff.stats();
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "新增",
                        &format!("+{}", stats.additions),
                    );
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "删除",
                        &format!("-{}", stats.deletions),
                    );
                });
            }

            if surface == SurfaceKind::Pdf {
                inspector_section(ui, "pdf", "PDF 页面", |ui| {
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "页数",
                        &self.pdf.page_count().to_string(),
                    );
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "当前页",
                        &(self.pdf.current_page() + 1).to_string(),
                    );
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "缩放",
                        &format!("{:.0}%", self.pdf.zoom() * 100.0),
                    );
                });
            }

            if surface == SurfaceKind::Word {
                inspector_section(ui, "word", "Word 结构", |ui| {
                    let document = self.word.document();
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "段落",
                        &document.block_count().to_string(),
                    );
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "表格",
                        &document.table_count().to_string(),
                    );
                });
            }

            if surface == SurfaceKind::Sheet {
                inspector_section(ui, "sheet", "工作簿", |ui| {
                    let workbook = self.sheet.workbook();
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "工作表",
                        &workbook.sheet_count().to_string(),
                    );
                    if let Some(sheet) = workbook.sheet(self.sheet.active_sheet()) {
                        danmo_ui_egui::layout::property_row(ui, "当前", &sheet.name);
                        danmo_ui_egui::layout::property_row(
                            ui,
                            "已用单元格",
                            &sheet.used_cells().to_string(),
                        );
                    }
                });
            }

            if surface == SurfaceKind::Slides {
                inspector_section(ui, "slides", "演示文稿", |ui| {
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "幻灯片",
                        &self.slides.presentation().slide_count().to_string(),
                    );
                    danmo_ui_egui::layout::property_row(
                        ui,
                        "当前",
                        &(self.slides.current_slide() + 1).to_string(),
                    );
                });
            }

            inspector_section(ui, "search", "查找", |ui| {
                let (query, hits) = if surface == SurfaceKind::Pdf {
                    (self.pdf.search().to_owned(), self.pdf.search_hits())
                } else {
                    (self.search.clone(), self.search_hits())
                };
                danmo_ui_egui::layout::property_row(
                    ui,
                    "查询",
                    if query.is_empty() {
                        "—"
                    } else {
                        query.as_str()
                    },
                );
                danmo_ui_egui::layout::property_row(ui, "命中", &hits.to_string());
            });

            inspector_section(ui, "agent", "Agent 审查流程", |ui| {
                Notice::info("修改前快照")
                    .body("Agent 只能编辑 Editable 文档；提交前创建 pre-turn snapshot。")
                    .show(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    Badge::new("keep").tone(Tone::Success).dot().show(ui);
                    Badge::new("revert").tone(Tone::Warning).dot().show(ui);
                    Badge::new("accept").show(ui);
                });
            });
        });
    }

    fn legacy_surface(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        ui.add_space(24.0);
        ui.horizontal_top(|ui| {
            ui.add_space(28.0);
            ui.vertical(|ui| {
                let reading = theme.spacing.reading_width;
                ui.set_max_width(reading.min(ui.available_width() - 28.0));
                Notice::danger("无法安全读取旧 Univer IR")
                    .body("该文件不在本阶段迁移范围内。原文件保持不变，并生成明确报告；不会为读取遗留格式重新引入 Univer 运行时。")
                    .show(ui);
                ui.add_space(14.0);
                Card::new().title("迁移建议").show(ui, |ui| {
                    ui.label(
                        RichText::new("• 能迁移的内容转换为对应 OOXML 与快照\n• 无法可靠迁移的内容保留原文件并记录原因\n• Markdown、CSV、源码和普通媒体保持原路径与格式")
                            .size(12.0)
                            .color(theme.palette.label_secondary),
                    );
                });
                ui.add_space(18.0);
                EmptyState::new(Icon::Alert, "已进入只读保护")
                    .description("原始文件、快照与导出副本分开管理。")
                    .action("查看迁移报告")
                    .show(ui);
            });
        });
    }
}

const PDF_SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pdf");
const WORD_SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");
const SHEET_SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");
const SLIDES_SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

const MARKDOWN_SOURCE: &str = r##"# danmo-work UI 层重构

> 目标：Native 优先，正常启动不加载 Chromium。本文只描述 **UI 层**，Agent 引擎内核不在本阶段范围。

当前桌面端仍是 Vue + Tauri。新的 Native 工作流从设计令牌与只读文档开始，逐阶段替换，而不是一次性重写。

![Danmo UI 架构](architecture.png)

## 背景与边界

- 保留现有控制面、Turn Log、工具系统与渠道
- 新建 Native UI 层，复用同一套 Token
- 文档组件分别实现，不构建万能文档模型
- 同时迁移 UI 与 Agent Loop 会显著增加定位成本

### 迁移顺序

1. 设计令牌与基础组件
2. Markdown / PDF / 代码查看
3. 会话、Composer、File Stage
4. Office 只读与基础编辑

## 接口边界

| 层 | 负责 | 不负责 |
|---|---|---|
| danmo-ui | Token、组件、文档 Surface | 会话、业务数据 |
| danmo-work | 产品界面与文件工作流 | 通用 UI 组件 |
| danmo-agent | Agent Loop 与模型协议 | 产品 UI |

## 文档宿主协议

宿主只统一生命周期、能力声明、不透明快照与数据保护门：

```rust
pub struct DocumentMeta {
    pub id: DocumentId,
    pub kind: DocumentKind,
    pub save_policy: SavePolicy,
    pub capabilities: DocumentCapabilities,
}
```

对于无法安全写回的文档，只允许阅读或另存副本：

- [x] 只读模式阻止覆盖
- [x] SaveCopyOnly 允许导出
- [ ] Office 基础编辑（下一阶段）

## 图表与变更

```mermaid
flowchart LR
  A[Markdown] --> B[Native Render]
  B --> C[Selection]
```

```diff
@@ -1,3 +1,4 @@
 pub struct DocumentMeta {
-    pub kind: DocumentKind,
+    pub kind: DocumentKind,
+    pub title: String,
 }
```

## 中文与 IME

Native UI 必须默认加载系统 CJK 字体，否则所有中文都会显示为方块。输入法候选框、焦点与滚动区域需要在 Windows、macOS、Linux 分别验收。

[查看完整重构方案](https://example.com/plan)
"##;

const CODE_SOURCE: &str = r#"//! Minimal run state machine for the native agent runtime.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Streaming { step: usize },
    WaitingApproval { tool: String },
    Executing { tool: String },
    Done,
    Cancelled,
    Failed { reason: String },
}

pub struct RunContext {
    pub run_id: String,
    pub model: String,
    pub started_at: Instant,
    pub budget_tokens: usize,
}

impl RunContext {
    pub fn new(run_id: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            run_id: run_id.into(),
            model: model.into(),
            started_at: Instant::now(),
            budget_tokens: 120_000,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }
}

pub fn classify(tool: &str, read_only: bool) -> RunState {
    if read_only {
        RunState::Executing { tool: tool.to_owned() }
    } else {
        RunState::WaitingApproval { tool: tool.to_owned() }
    }
}

pub fn budget_exhausted(used: usize, budget: usize) -> bool {
    used >= budget
}

fn main() {
    let context = RunContext::new("run-128", "claude-sonnet-4.6");
    let state = classify("read_file", true);
    println!("{} {:?} {:?}", context.run_id, state, context.elapsed());
}
"#;

const DIFF_OLD: &str = r#"pub fn classify(tool: &str) -> RunState {
    RunState::Executing { tool: tool.to_owned() }
}

pub fn budget_exhausted(used: usize) -> bool {
    used > 100_000
}
"#;

const DIFF_NEW: &str = r#"pub fn classify(tool: &str, read_only: bool) -> RunState {
    if read_only {
        RunState::Executing { tool: tool.to_owned() }
    } else {
        RunState::WaitingApproval { tool: tool.to_owned() }
    }
}

pub fn budget_exhausted(used: usize, budget: usize) -> bool {
    used >= budget
}

pub fn remaining(used: usize, budget: usize) -> usize {
    budget.saturating_sub(used)
}
"#;

const INLINE_PAGE: &str = r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<title>Danmo WebView</title>
<style>
  :root { color-scheme: dark; }
  body { margin: 0; font: 15px/1.6 -apple-system, "PingFang SC", system-ui, sans-serif;
         background: #141416; color: #ececef; display: grid; place-items: center; min-height: 100vh; }
  main { max-width: 620px; padding: 48px; }
  h1 { font-size: 28px; margin: 0 0 8px; }
  p { color: #a4a4ad; margin: 0 0 16px; }
  code { background: #242428; border-radius: 6px; padding: 2px 6px; }
  a { color: #7aa7ff; }
</style>
</head>
<body>
<main>
  <h1>Danmo WebView</h1>
  <p>这是 wry 子 WebView，位置和大小由 egui 的 <code>EmbeddedView</code> 矩形驱动。</p>
  <p>可在地址栏输入网址跳转，或用工具栏后退 / 前进 / 刷新。</p>
  <p><a href="https://betteroffice.dev">betteroffice.dev</a></p>
</main>
</body>
</html>"#;
