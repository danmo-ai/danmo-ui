//! Native main-workflow shell: sessions, agent stream, tool cards, composer and
//! inspector, assembled only from the design system. All data is fake; no
//! network or product state is involved.

use danmo_ui::egui::{self, Align, Context, Layout, Margin, RichText, ScrollArea};
use danmo_ui::markdown::MarkdownView;
use danmo_ui::prelude::*;
use danmo_ui::{Command, CommandRegistry};

pub struct WorkflowShell {
    preset: ThemePreset,
    sessions: Vec<Session>,
    selected_session: usize,
    stream: Vec<StreamMessage>,
    draft: String,
    palette: CommandPaletteState,
    commands: CommandRegistry,
    toasts: ToastHost,
    inspector_open: bool,
    sidebar_open: bool,
    streaming: Option<Streaming>,
}

struct Session {
    title: &'static str,
    preview: &'static str,
    time: &'static str,
}

enum StreamMessage {
    User {
        author: &'static str,
        time: &'static str,
        text: String,
    },
    Agent {
        author: &'static str,
        time: &'static str,
        markdown: Box<MarkdownView>,
    },
    System {
        text: String,
    },
    Tool {
        name: &'static str,
        status: ToolStatus,
        summary: &'static str,
        preview: &'static str,
        body: &'static str,
    },
}

struct Streaming {
    target: usize,
    chars: Vec<char>,
    cursor: usize,
}

const AGENT_INTRO: &str = r#"## 当前进度

- 组件层：表单、页签、外壳、ToolCard、Skeleton 已完成
- 文档 Surface：Markdown 流式、diff / mermaid fence、PDF 选区
- 性能：Table / Tree / List 虚拟化，row_pitch 滚动

| 模块 | 状态 |
|---|---|
| Markdown | 流式 / diff / mermaid 占位 |
| PDF | 文本层与几何选区 |
| Office | 只读 |

下一步先搭主工作流壳，验证会话流与工具卡。"#;

const AGENT_FOLLOWUP: &str = r#"`read_file` 已完成，README 共 240 行。

```diff
+ 接入主工作流示例
+ 补齐 MessageBubble / Composer
- 继续堆组件
```

接下来需要你确认优先级。"#;

const STREAM_REPLY: &str = r#"好的，我按这个顺序推进：

1. 先搭主工作流壳：会话流 + 工具卡 + Composer。
2. 再补 Mermaid 图形渲染与 find 跳转。
3. 最后补 Office 编辑与 IME 矩阵。

需要我现在开始第一步吗？"#;

impl WorkflowShell {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_headless(&cc.egui_ctx)
    }

    pub fn new_headless(ctx: &Context) -> Self {
        danmo_ui_egui::install(ctx);
        let mut shell = Self {
            preset: ThemePreset::MacDark,
            sessions: vec![
                Session {
                    title: "重构方案讨论",
                    preview: "先梳理剩余工作，再给实现计划",
                    time: "现在",
                },
                Session {
                    title: "PDF 文本层回归",
                    preview: "多栏与竖排语料",
                    time: "昨天",
                },
                Session {
                    title: "Provider 目录",
                    preview: "缓存与离线占位",
                    time: "周一",
                },
            ],
            selected_session: 0,
            stream: Vec::new(),
            draft: String::new(),
            palette: CommandPaletteState::new(),
            commands: CommandRegistry::new(),
            toasts: ToastHost::new(),
            inspector_open: true,
            sidebar_open: true,
            streaming: None,
        };
        shell.build_commands();
        shell.seed_stream();
        shell
    }

    fn build_commands(&mut self) {
        self.commands
            .register(Command::new("workflow.new", "新建会话").category("工作流"))
            .register(Command::new("workflow.inspector", "切换检查器").category("视图"))
            .register(Command::new("workflow.stream", "模拟流式回复").category("工作流"))
            .register(Command::new("theme.toggle", "切换深色 / 浅色主题").category("外观"))
            .register(Command::new("theme.mac-dark", "主题：Mac 深色").category("外观"))
            .register(Command::new("theme.mac-light", "主题：Mac 浅色").category("外观"))
            .register(Command::new("theme.nord", "主题：Nord").category("外观"))
            .register(Command::new("theme.tokyo", "主题：Tokyo Night").category("外观"))
            .register(Command::new("theme.minimal", "主题：Minimal 浅色").category("外观"));
    }

    fn seed_stream(&mut self) {
        self.stream = vec![
            StreamMessage::System {
                text: "会话已创建 · claude-sonnet-4.6 · 上下文 12%".to_owned(),
            },
            StreamMessage::User {
                author: "你",
                time: "12:04",
                text: "先梳理 danmo-ui 的剩余工作，再给出下一步实现计划。".to_owned(),
            },
            StreamMessage::Agent {
                author: "Danmo",
                time: "12:04",
                markdown: Box::new(MarkdownView::new(AGENT_INTRO).selectable(true)),
            },
            StreamMessage::Tool {
                name: "read_file",
                status: ToolStatus::Completed,
                summary: "README.md",
                preview: "已读取 240 行",
                body: "README.md · 240 行 · 8.4 KB",
            },
            StreamMessage::Agent {
                author: "Danmo",
                time: "12:05",
                markdown: Box::new(MarkdownView::new(AGENT_FOLLOWUP).selectable(true)),
            },
        ];
    }

    pub fn message_count(&self) -> usize {
        self.stream.len()
    }

    pub fn draft(&self) -> &str {
        &self.draft
    }

    pub fn inspector_open(&self) -> bool {
        self.inspector_open
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming.is_some()
    }

    fn set_preset(&mut self, ctx: &Context, preset: ThemePreset) {
        self.preset = preset;
        danmo_ui_egui::apply_theme(ctx, &Theme::preset(preset));
    }

    fn send(&mut self) {
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.draft.clear();
        self.stream.push(StreamMessage::User {
            author: "你",
            time: "12:06",
            text,
        });
        self.stream.push(StreamMessage::Agent {
            author: "Danmo",
            time: "12:06",
            markdown: Box::new(MarkdownView::new("").streaming(true).selectable(true)),
        });
        let target = self.stream.len() - 1;
        self.streaming = Some(Streaming {
            target,
            chars: STREAM_REPLY.chars().collect(),
            cursor: 0,
        });
    }

    fn start_mock_stream(&mut self) {
        self.stream.push(StreamMessage::Agent {
            author: "Danmo",
            time: "12:07",
            markdown: Box::new(MarkdownView::new("").streaming(true).selectable(true)),
        });
        let target = self.stream.len() - 1;
        self.streaming = Some(Streaming {
            target,
            chars: STREAM_REPLY.chars().collect(),
            cursor: 0,
        });
    }

    fn tick_stream(&mut self, ctx: &Context) {
        let Some(streaming) = self.streaming.as_mut() else {
            return;
        };
        let remaining = streaming.chars.len().saturating_sub(streaming.cursor);
        if remaining == 0 {
            if let Some(StreamMessage::Agent { markdown, .. }) =
                self.stream.get_mut(streaming.target)
            {
                markdown.set_streaming(false);
            }
            self.streaming = None;
            return;
        }
        let take = remaining.min(6);
        let chunk: String = streaming.chars[streaming.cursor..streaming.cursor + take]
            .iter()
            .collect();
        streaming.cursor += take;
        if let Some(StreamMessage::Agent { markdown, .. }) = self.stream.get_mut(streaming.target) {
            let mut source = markdown.source().to_owned();
            source.push_str(&chunk);
            markdown.set_source(source);
            markdown.set_streaming(true);
        }
        ctx.request_repaint();
    }

    fn handle_command(&mut self, ctx: &Context, id: &str) {
        match id {
            "workflow.new" => {
                self.sessions.insert(
                    0,
                    Session {
                        title: "新会话",
                        preview: "开始新的任务",
                        time: "现在",
                    },
                );
                self.selected_session = 0;
                self.stream.clear();
                self.streaming = None;
                self.stream.push(StreamMessage::System {
                    text: "新会话已创建".to_owned(),
                });
            }
            "workflow.inspector" => self.inspector_open = !self.inspector_open,
            "workflow.stream" => self.start_mock_stream(),
            "theme.toggle" => {
                let preset = self.preset.toggled();
                self.set_preset(ctx, preset);
            }
            "theme.mac-dark" => self.set_preset(ctx, ThemePreset::MacDark),
            "theme.mac-light" => self.set_preset(ctx, ThemePreset::MacLight),
            "theme.nord" => self.set_preset(ctx, ThemePreset::NordDark),
            "theme.tokyo" => self.set_preset(ctx, ThemePreset::TokyoNight),
            "theme.minimal" => self.set_preset(ctx, ThemePreset::MinimalLight),
            _ => {}
        }
    }

    pub fn show_ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        self.tick_stream(&ctx);

        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.palette.toggle();
        }
        let registry = self.commands.clone();
        if let Some(id) = CommandPalette::new(&mut self.palette).show(&ctx, &registry) {
            self.handle_command(&ctx, id.as_str());
        }

        let theme = Theme::preset(self.preset);
        let spacing = theme.spacing;

        egui::Panel::top("workflow-top")
            .exact_size(52.0)
            .frame(egui::Frame::new().fill(theme.palette.bg_base))
            .show(root, |ui| {
                let mut toggle_sidebar = false;
                let mut toggle_inspector = false;
                let mut open_palette = false;
                let mut next_preset = None;
                let preset = self.preset;
                let inspector_open = self.inspector_open;
                let title = self.sessions[self.selected_session].title;
                AppBar::new("Danmo Work")
                    .subtitle(title)
                    .border(false)
                    .leading(|ui| {
                        if IconButton::new(Icon::Sidebar, "切换会话列表")
                            .show(ui)
                            .clicked()
                        {
                            toggle_sidebar = true;
                        }
                    })
                    .actions(|ui| {
                        let mut selected = preset;
                        let options: Vec<(ThemePreset, &str)> = ThemePreset::ALL
                            .iter()
                            .map(|preset| (*preset, preset.label()))
                            .collect();
                        if Select::new("workflow-theme", &mut selected, &options)
                            .width(140.0)
                            .show(ui)
                            .changed()
                        {
                            next_preset = Some(selected);
                        }
                        let inspector_label = if inspector_open {
                            "隐藏检查器"
                        } else {
                            "打开检查器"
                        };
                        if IconButton::new(Icon::PanelRight, inspector_label)
                            .selected(inspector_open)
                            .show(ui)
                            .clicked()
                        {
                            toggle_inspector = true;
                        }
                        if Button::new("搜索")
                            .icon(Icon::Search)
                            .shortcut(Keybinding::key(egui::Key::K).command())
                            .show(ui)
                            .clicked()
                        {
                            open_palette = true;
                        }
                    })
                    .show(ui);

                if toggle_sidebar {
                    self.sidebar_open = !self.sidebar_open;
                }
                if toggle_inspector {
                    self.inspector_open = !self.inspector_open;
                }
                if open_palette {
                    self.palette.open();
                }
                if let Some(preset) = next_preset {
                    self.set_preset(&ctx, preset);
                }
            });

        if self.sidebar_open {
            egui::Panel::left("workflow-sessions")
                .exact_size(240.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme.palette.bg_base)
                        .inner_margin(Margin::symmetric(10, 12)),
                )
                .show(root, |ui| {
                    if Button::primary("新建会话")
                        .icon(Icon::Plus)
                        .full_width()
                        .show(ui)
                        .clicked()
                    {
                        self.handle_command(&ctx, "workflow.new");
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("会话")
                            .size(12.0)
                            .color(theme.palette.label_tertiary),
                    );
                    ui.add_space(6.0);
                    for (index, session) in self.sessions.iter().enumerate() {
                        if ListRow::new(session.title)
                            .trailing(session.time)
                            .selected(index == self.selected_session)
                            .show(ui)
                            .clicked()
                        {
                            self.selected_session = index;
                        }
                        ui.label(
                            RichText::new(session.preview)
                                .size(11.0)
                                .color(theme.palette.label_quaternary),
                        );
                        ui.add_space(6.0);
                    }
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.label(
                            RichText::new("Native · egui · wgpu")
                                .size(11.0)
                                .color(theme.palette.label_quaternary),
                        );
                    });
                });
        }

        if self.inspector_open {
            egui::Panel::right("workflow-inspector")
                .exact_size(300.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(theme.palette.bg_base)
                        .inner_margin(Margin::symmetric(14, 12)),
                )
                .show(root, |ui| {
                    Inspector::new("Turn #128")
                        .subtitle("运行中 · 3/12 步")
                        .show(ui, |ui| {
                            inspector_section(ui, "run", "运行信息", |ui| {
                                inspector_kv(ui, "模型", "claude-sonnet-4.6");
                                inspector_kv(ui, "预算", "42%");
                                inspector_callout(
                                    ui,
                                    Tone::Success,
                                    "目录已同步",
                                    "Provider Index hash 未变化",
                                );
                            });
                            inspector_section(ui, "tools", "工具调用", |ui| {
                                inspector_list(
                                    ui,
                                    &[("read_file", "完成"), ("apply_patch", "等待审批")],
                                );
                            });
                            inspector_section(ui, "context", "上下文", |ui| {
                                Progress::new(0.12).show(ui);
                            });
                        });
                });
        }

        let mut submitted = false;
        egui::Panel::bottom("workflow-composer")
            .frame(egui::Frame::new().fill(theme.palette.bg_page))
            .show(root, |ui| {
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(18.0);
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 18.0).min(820.0));
                        let result = Composer::new("workflow-composer-input", &mut self.draft)
                            .placeholder("给 Danmo 发消息，⌘Enter 发送")
                            .hint("模型 claude-sonnet-4.6 · 上下文 12%")
                            .show(ui);
                        submitted = result.submitted;
                    });
                    ui.add_space(18.0);
                });
                ui.add_space(10.0);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme.palette.bg_page))
            .show(root, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(self.streaming.is_some())
                    .show(ui, |ui| {
                        ui.add_space(18.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(20.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 20.0).min(820.0));
                                for (index, message) in self.stream.iter_mut().enumerate() {
                                    match message {
                                        StreamMessage::System { text } => {
                                            MessageBubble::new(MessageRole::System).show(
                                                ui,
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(text.as_str())
                                                            .size(12.0)
                                                            .color(theme.palette.label_tertiary),
                                                    );
                                                },
                                            );
                                        }
                                        StreamMessage::User { author, time, text } => {
                                            MessageBubble::new(MessageRole::User)
                                                .author(author)
                                                .time(time)
                                                .text(ui, text);
                                        }
                                        StreamMessage::Agent {
                                            author,
                                            time,
                                            markdown,
                                        } => {
                                            MessageBubble::new(MessageRole::Agent)
                                                .author(author)
                                                .time(time)
                                                .show(ui, |ui| markdown.show(ui));
                                        }
                                        StreamMessage::Tool {
                                            name,
                                            status,
                                            summary,
                                            preview,
                                            body,
                                        } => {
                                            let id = format!("workflow-tool-{index}");
                                            ToolCard::new(&id, name)
                                                .status(*status)
                                                .summary(summary)
                                                .preview(preview)
                                                .link("查看")
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(*body)
                                                            .size(12.0)
                                                            .color(theme.palette.label_secondary),
                                                    );
                                                });
                                        }
                                    }
                                    ui.add_space(16.0);
                                }
                            });
                        });
                    });
            });

        if submitted {
            self.send();
            self.toasts.success(&ctx, "已发送，正在生成回复…");
        }

        self.toasts.show(&ctx);
        let _ = spacing;
    }
}

impl eframe::App for WorkflowShell {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show_ui(root);
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([980.0, 640.0])
            .with_title("Danmo Work · 主工作流"),
        ..Default::default()
    };
    eframe::run_native(
        "Danmo Work · 主工作流",
        options,
        Box::new(|cc| Ok(Box::new(WorkflowShell::new(cc)))),
    )
}
