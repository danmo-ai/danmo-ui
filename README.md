# danmo-ui

Danmo 桌面产品的 Native 设计系统与文档 Surface。基于 **egui / eframe + wgpu**，正常启动不加载 Chromium。

本仓库只负责 **UI 层**：设计令牌、基础组件、Shell 组件、Markdown / 代码 / Diff 文档界面。Agent Loop、模型目录、协议/方言等引擎内核不在本仓库范围内。

![组件画廊](docs/screenshots/gallery.png)

![文档 Workbench](docs/screenshots/workbench.png)

## 当前状态

**Phase 0 / Phase 2 基础切片已落地**，可独立构建、运行与测试：

- 设计令牌：颜色、字体、间距、圆角、动效，深色 / 浅色主题
- 基础组件：按钮、图标按钮、文本输入、勾选、开关、下拉、分段、页签
- 结构组件：Card、Section、Toolbar、Divider、EmptyState、虚拟列表、树、可拖拽分栏
- Shell 组件：Inspector、PrefForm（脏状态跟踪）、CommandPalette（模糊搜索 / 快捷键）
- 反馈组件：Badge、StatusDot、Notice、Progress、Spinner、Modal / Confirm
- 文档 Surface：
  - Markdown：标题、正文、列表、引用、表格、代码块、任务列表、TOC、搜索高亮、源码模式
  - Code：行级虚拟化、行号、语法着色、行选择、搜索、复制
  - Diff：统一 / 分栏视图、行号、统计、语法着色
- 数据保护门：`SavePolicy`（Editable / SaveCopyOnly / ReadOnly）与 Effective Capabilities
- 中文优先：系统 CJK 字体回退、符号字体回退、中文 IME 使用 egui 原生输入
- 可访问性：可交互组件提供可访问名称，组件级 kittest 交互测试
- 预览与视觉回归：kittest 渲染 PNG（手动执行）

尚未进入本仓库的内容：

- PDF Surface
- Word / Sheet / Slides（等待 WordCraft / GridCraft / DeckCraft 阶段）
- tree-sitter 增量解析（当前是可替换的轻量 tokenizer）
- Markdown 图片解码与远程图片（当前显示占位）
- 完整字符级文本选择、LSP、多光标编辑

## Crates

| Crate | 职责 |
|---|---|
| `danmo-ui-core` | Token、主题、图标、命令、快捷键、TestId |
| `danmo-ui-egui` | egui 基础组件、布局、字体安装、主题应用 |
| `danmo-shell-egui` | Inspector、PrefForm、CommandPalette |
| `danmo-document-core` | 文档宿主协议、能力声明、SavePolicy、不透明快照 |
| `danmo-markdown` | Markdown 阅读 / 源码编辑 / TOC / 搜索 |
| `danmo-code-view` | 虚拟化代码查看、语法着色、统一 / 分栏 Diff |
| `danmo-ui` | Facade 与 prelude |
| `component-gallery` | 组件画廊（示例应用） |
| `document-workbench` | 文档工作台（示例应用） |

依赖方向：产品 → `danmo-ui` → 各组件 crate。组件 crate 不依赖任何产品业务、数据库或 Agent 运行时。

## 快速开始

要求 Rust **1.95+**（见 `rust-toolchain.toml`）。

```bash
cargo run -p component-gallery      # 组件画廊
cargo run -p document-workbench     # 文档工作台
```

系统需要可用的中文与符号字体。默认按平台查找（PingFang / 微软雅黑 / Noto Sans CJK / Apple Symbols / DejaVu 等），也可以用环境变量覆盖：

```bash
export DANMO_UI_CJK_FONT="/path/to/font.ttc#0"
```

## 验证

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

渲染预览（手动，需要可用的 wgpu 适配器）：

```bash
cargo test -p component-gallery --test preview -- --ignored --nocapture
cargo test -p component-gallery --test preview_extra -- --ignored --nocapture
cargo test -p document-workbench --test preview -- --ignored --nocapture
cargo test -p document-workbench --test preview_extra -- --ignored --nocapture
```

PNG 输出在仓库根目录的 `target/` 下。

## 设计约束

- 颜色、字体、间距、圆角只来自 `danmo-ui-core`，不在组件里硬编码。
- 组件不感知会话、项目、Agent、数据库等产品概念。
- 文档 Surface 各自实现，不构建统一文档模型；共享的只有生命周期、能力声明、不透明快照和保存策略。
- 无法安全写回的文档只允许阅读或另存副本；Agent 编辑前必须创建快照。
- UI 与 Agent 通过明确 API / DTO 衔接，禁止把 Agent 数据目录当作隐式协议。
- 图标为内置矢量绘制，不依赖图标字体下载。

## 文档

- [架构与实现说明](docs/architecture.md)
- [路线图与阶段边界](docs/roadmap.md)
- [贡献指南](CONTRIBUTING.md)

## License

MIT © 2026 Danmo AI