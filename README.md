# danmo-ui

简体中文 | [English](README.en.md)

Danmo 桌面产品的 Native 设计系统与文档 Surface。基于 **egui / eframe + wgpu**，正常启动不加载 Chromium。

本仓库只负责 **UI 层**：设计令牌、通用组件、Shell 组件，以及 Markdown / 代码 / Diff / PDF / 图像 / Office 文档界面。Agent Loop、模型目录、协议/方言等引擎内核不在本仓库范围内。

![组件画廊](docs/screenshots/gallery.png)

![文档 Workbench](docs/screenshots/workbench.png)

![主题预设](docs/screenshots/themes.png)

![数据展示与表格](docs/screenshots/components.png)

![应用外壳](docs/screenshots/chrome.png)

![更多控件](docs/screenshots/controls.png)

![页签与计数徽标](docs/screenshots/navigation.png)

![Web 演示](docs/screenshots/web-demo.png)

![Web 演示 · 浅色主题](docs/screenshots/web-demo-light.png)

![PDF、Word、Sheet、Slides 只读 / 编辑 Surface](docs/screenshots/surfaces.png)

![Mermaid 与 Diff fence](docs/screenshots/markdown-fences.png)

## 当前状态

**Phase 0 / Phase 2 切片已落地**（含 PDF、图像、Office 只读 / 编辑 Surface 与嵌入式 WebView），可独立构建、运行与测试：

- 设计规范：以 Rust 参考实现的设计系统为基准（MIT，见 `THIRD_PARTY_NOTICES.md`），组件类型、尺寸与迁移状态见 [`docs/design-system.md`](docs/design-system.md)；颜色、字体、间距、圆角、动效复用桌面端的 JSON 主题系统（`theme.json` 为默认，`themes.json` 提供 47 套内置主题，light / dark 双模式，按配色命名）
- 质感与动效：悬停 / 按下 100ms / 80ms cubic-out 交叉淡入；开关、单选、复选、输入框焦点与清除按钮平滑过渡；Tabs 下划线、PillTabs / SectionTabs 选中块与 Segmented 滑块用弹簧滑动；Select 箭头旋转、弹层 / 提示 / 对话框 / 通知缓动入场；Loader、Skeleton 与 TextShimmer 按 30fps 采样；全部尊重 Reduce Motion（瞬时落到目标态且不再请求重绘）
- 基础组件：按钮、图标按钮、Field / TextInput / TextArea / InlineInput、数字输入、勾选、勾选组、单选组、开关、下拉、分段、页签、滑块、RangeSlider、ColorPicker、DateTimeField、Keycap、Avatar、DiffChanges、ProgressCircle、TextShimmer、StatusChip、图表（BarChart / LineChart / Sparkline / StackedBarChart，基于 `egui_plot`）
- 结构组件：Card、Section、Toolbar、Divider、EmptyState、Collapse、ActionCard、WorkspacePane、虚拟列表、虚拟化树、虚拟表格（可点击排序表头、横向滚动）、可拖拽分栏、Stack 与 Row / Col 响应式栅格
- Shell 组件：Inspector（kv / list / callout / empty / stack 组合件）、PrefForm / PrefPane（脏状态跟踪）、CommandPalette、MenuButton / MenuItem / 右键 `context_menu`
- 应用外壳：AppBar、Tooltip（支持朝上弹出，避开原生 WebView 遮挡）、Drawer（遮罩、滑入动画、Esc / 遮罩 / 关闭按钮）、Dialog / Confirm、ToastHost
- 反馈组件：Badge、CountBadge、StatusDot、StatusChip（可悬停的进程状态胶囊，支持 tone / pulse / meta / chevron）、Notice、Progress、Spinner、Skeleton
- 导航页签：Tabs、PillTabs（图标 / 计数）、SectionTabs（分区页签，全宽下划线）、Segmented
- 文档 Surface：
  - Image：`ImageView` 默认适应窗口，支持 10%–800% 缩放、拖拽平移、双击切换适应 / 原始；`FrameView` 复用单个纹理承载连续直播帧，解码出错时保留上一帧
  - Markdown：标题、正文、列表、引用、表格、代码块、任务列表、TOC、搜索高亮与上 / 下一个跳转、源码模式、本地图片；流式渲染（自动闭合未完成 fence + 光标）、diff fence、mermaid 基础 flowchart 自动布局、跨块文本选择；远程图片由 Host 注入 `ImageLoader`
  - Code：行级虚拟化（变高换行也走同一套偏移）、行号、tree-sitter 语法着色、字符级选择（跨行）与行号栏整行选择、自动换行开关、搜索（匹配物化 + n/m 计数 + Enter / Shift+Enter 跳转）、复制、二进制与读取失败的空态
  - Diff：统一 / 分栏视图、行号、统计、tree-sitter 语法着色、`DiffView::from_patch` 审阅 git patch；未修改段落按 20 行折叠（点击展开、双击全部、表头一键展开 / 折叠），替换行做词级高亮，`]` / `[` 跳变更、`j` / `k` 移行、Esc 清除、⌘C 复制行；搜索与 Code 共用 n/m 跳转
  - PDF：纯 Rust 渲染（hayro）、连续滚动、缩放 / 适应宽度、缩略图、文本层搜索、几何选区、选区复制与命中高亮
  - Word：BetterOffice 排版与分页栅格化，逐页滚动预览、缩放、文本统计与复制；点选段落即可编辑文字，工具栏可套用正文 / 标题 1-3、在上方或下方插入段落、删除段落（写回模型后重新排版）
  - Sheet：BetterOffice 打开并重算公式，单元格几何（列宽 / 行高 / 合并）来自引擎；拖选区域、整行 / 整列选择，支持合并 / 取消合并、插入 / 删除行列、边框预设（全部 / 外框 / 内部 / 无）；行号与列标固定在滚动区域边缘，支持冻结行列；区域复制 / 粘贴走 TSV，Delete 清空选区；双击（或再次点击）单元格就地编辑，公式栏可编辑，撤销 / 重做，脏状态与 `save_bytes`
  - Slides：BetterOffice 解析与逐页栅格化，缩略图与阅读画布；功能区含选择 / 文本框 / 矩形 / 椭圆 / 圆角矩形 / 线条，拖拽即可画图形，另有加粗 / 斜体 / 下划线 / 对齐、撤销 / 重做与删除图形；选中形状后有 8 个手柄可拖动移动 / 缩放，方向键微移；双击文本框编辑文字（编辑器内可对选中片段加粗 / 倾斜 / 下划线，未选中则作用于整段）；工具栏可插入图片（宿主通过 `with_image_picker` 提供字节）；拖动缩略图可调整顺序（`move_slide`）
  - 编辑入口：三个 Surface 都走 BetterOffice 的编辑会话（Yrs / change set），不经过 MCP 或 Agent；宿主决定何时写回
  - 工具栏：三个 Surface 共用 `danmo_ui_egui::ribbon` 分组功能区（图标按钮 + 居中的分组标题 + 组间分隔线，按钮行统一高度），分组取自 BetterOffice 原生工具栏（历史记录 / 幻灯片 / 工具 / 字体 / 文本格式 / 形状格式 / 数字格式 / 颜色 / 对齐 / 插入）；未接入的项按原生位置保留并禁用
  - 常用快捷键：三个 Surface 统一 ⌘Z / ⇧⌘Z（撤销 / 恢复，Word 引擎未暴露）、⌘C / ⌘V（复制 / 粘贴，表格为单元格文本，幻灯片为图形）、Delete 清除（表格清空单元格、幻灯片删除图形）；幻灯片另有 ⌘D 复制当前页、⌘B / ⌘I（文档加粗 / 倾斜）
  - Office 引擎：DOCX / XLSX / PPTX 的解析、布局、公式计算与栅格化统一交给 [BetterOffice](https://betteroffice.dev)（Apache-2.0，纯 Rust），UI 只负责交互与呈现
- 无头 Office 封装：`danmo-office` 提供统一打开 / 读取 / 保存、段落索引、单元格区域、幻灯片形状大纲、PDF 文本与搜索、按页 PNG 导出、CSV ↔ 工作簿转换，供宿主封装内置工具，见 [docs/office.md](docs/office.md)
- 数据保护门：`SavePolicy`（Editable / SaveCopyOnly / ReadOnly）与 Effective Capabilities
- 中文优先：Inter 440 / 530 / 600 + 系统 CJK 字体回退、符号字体回退、单色 Noto Emoji 子集、中文 IME 使用 egui 原生输入
- 可访问性：可交互组件提供可访问名称，组件级 kittest 交互测试与 a11y golden
- 预览与视觉回归：kittest 渲染 PNG（手动执行）与 kit-diff 像素快照

尚未进入本仓库的内容：

- Word / Sheet / Slides 更深入的富文本与结构编辑（run 级样式、批注、修订、复杂行列操作）
- Markdown 远程图片缓存与离线占位、Markdown 字符级文本选择
- LSP、多光标编辑、完整源码双向编辑
- Mermaid 更多图表类型（sequence / class / state 等）
- Windows / Linux 中文 IME 真机矩阵

## Crates

| Crate | 职责 |
|---|---|
| `danmo-ui-core` | Token、JSON 主题（47 套）、图标、命令、快捷键、弹簧动效预设、TestId |
| `danmo-ui-egui` | egui 通用组件、布局、字体安装、主题应用、动效与绘制辅助 |
| `danmo-shell-egui` | Inspector、PrefForm / PrefPane、CommandPalette、Menu 辅助 |
| `danmo-document-core` | 文档宿主协议、能力声明、SavePolicy、不透明快照 |
| `danmo-image` | 图像解码与缓存、`ImageView` 查看器、`FrameView` 连续帧 Surface |
| `danmo-markdown` | Markdown 阅读 / 源码模式 / TOC / 搜索 / Mermaid 基础流程图 |
| `danmo-code-view` | 虚拟化代码查看、tree-sitter 语法着色、统一 / 分栏 Diff |
| `danmo-pdf` | 纯 Rust PDF 渲染、缩略图、缩放、文本层搜索与几何选区 |
| `danmo-webview` | 嵌入式 wry 子 WebView（地址栏、站点图标、前进后退刷新、元素批注），由 egui `EmbeddedView` 矩形驱动 |
| `danmo-word` | docx Surface（BetterOffice 分页预览、段落编辑、缩放、文本复制） |
| `danmo-sheet` | xlsx 虚拟网格与工作表（BetterOffice 公式重算、单元格 / 结构编辑） |
| `danmo-slides` | pptx 幻灯片画布（BetterOffice 栅格化、幻灯片 / 形状 / 文本编辑） |
| `danmo-office` | 无头文档理解 / 编辑封装层（统一打开 / 读取 / 保存、按页 PNG 导出、CSV 双向转换），见 [docs/office.md](docs/office.md) |
| `danmo-ui` | Facade 与 prelude |
| `component-gallery` | 组件画廊（示例应用） |
| `document-workbench` | 文档工作台（示例应用，含 WebView Surface） |
| `web-demo` | 浏览器 / WebAssembly 组件演示 |
| `webview-demo` | 原生窗口内的 wry WebView 示例（`cargo run -p webview-demo`） |

依赖方向：产品 → `danmo-ui` → 各组件 crate。组件 crate 不依赖任何产品业务、数据库或 Agent 运行时。

## 快速开始

要求 Rust **1.100+**（见 `rust-toolchain.toml`）。Office 引擎的 `betteroffice-xlsx-render` 使用了 1.100 稳定的整数位运算 API，1.95 无法编译。

```bash
cargo run -p component-gallery      # 组件画廊
cargo run -p document-workbench     # 文档工作台
```

系统需要可用的中文与符号字体。默认按平台查找（PingFang / 微软雅黑 / Noto Sans CJK / Apple Symbols / DejaVu 等），也可以用环境变量覆盖：

```bash
export DANMO_UI_CJK_FONT="/path/to/font.ttc#0"
```

## 原生 WebView（可选）

`danmo-webview` 用 [wry](https://github.com/tauri-apps/wry) 在窗口里嵌一个平台 WebView，位置来自 egui 的 `EmbeddedView` 矩形；宿主在 `App::output_hook` 里调用 `WebViewPanel::sync` 把它摆到矩形上。

```bash
cargo run -p webview-demo            # 原生窗口 + 地址栏 + 内联 HTML 示例
cargo run -p document-workbench      # 文档树里的「BetterOffice（WebView）」Surface
```

```rust
let mut panel = WebViewPanel::new("https://betteroffice.dev");
// App::ui(): let window = frame.embedded_views().clone(); panel.show(ui);
// App::output_hook(): panel.sync(window, ctx, &output.platform_output);
```

- 地址栏使用共享 `TextInput`，内嵌站点图标（HTTPS / HTTP / 本地）；页面加载完成由 wry 回调同步地址与历史
- egui 弹出浮层时自动隐藏子视图，避免原生子视图压住菜单；贴在 WebView 上方的 chrome（例如工具提示）可用 `Tooltip::above()` / `IconButton::tooltip_above()`
- 元素批注：选择模式在页面内绘制暗底、聚光灯、元素标签与顶部提示条；选中后回传 selector / 文本 / 位置。面板内提供批注卡片（元素徽标、快捷意图、多行输入、快捷键）与批注列表（悬停即时高亮页面、删除），「填入输入框」交回宿主
- Linux 构建需要系统 webkit2gtk 开发包；wasm 演示不使用该 crate

## 浏览器演示（可选）

`examples/web-demo` 是独立的 WebAssembly 演示，只依赖设计系统核心组件，不包含 PDF / Office / tree-sitter，用来验证浏览器中的主题与组件体验。

```bash
cargo install trunk
cd examples/web-demo
trunk serve
# 打开 http://127.0.0.1:8080
```

也可以 `cargo run -p web-demo` 在桌面窗口里预览同一份界面。

页面支持深链接，方便分享某个分区或主题：
`http://127.0.0.1:8080/?section=themes&theme=frost-blue&mode=light`。
分区：`overview` / `themes` / `buttons` / `inputs` / `feedback` / `layout` / `chrome`；
主题：`all_themes()` 中的 id（如 `graphite-blue` / `fog-teal` / `night-blue` / `frost-blue`），明暗：`mode=dark|light`。
抽屉深链接：`?section=chrome&drawer=right`（`left` 或 `right`）。

浏览器端没有系统字体，演示内置两套按需裁剪的 Noto Sans SC 子集（400 / 600，OFL，各约 100 KB）；
桌面端行为不变，仍优先加载系统 CJK 字体。

Native 桌面仍是默认目标，正常启动不加载 Chromium；Web 演示只是可选的预览入口。

![Web 演示 · 主题](docs/screenshots/web-demo-themes.png)

## 验证

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p web-demo --target wasm32-unknown-unknown
```

渲染预览（手动，需要可用的 wgpu 适配器）：

```bash
cargo test -p component-gallery --test preview -- --ignored --nocapture
cargo test -p component-gallery --test preview_extra -- --ignored --nocapture
cargo test -p document-workbench --test preview -- --ignored --nocapture
cargo test -p document-workbench --test preview_extra -- --ignored --nocapture

# 可访问性 golden / 视觉对拍（kit-diff 需要 GPU）
UPDATE_A11Y_GOLDEN=1 cargo test -p component-gallery --test a11y_golden
UPDATE_KIT_SNAPSHOTS=1 cargo test -p component-gallery --test kit_diff -- --ignored
```

PNG 输出在仓库根目录的 `target/` 下。

## 设计约束

- 颜色、字体、间距、圆角只来自 `danmo-ui-core`，不在组件里硬编码。
- 动效只动 opacity、位置和颜色，不做弹跳；缓动 / 弹簧与时长统一从 `motion` 模块与主题 `Motion` 读取，Reduce Motion 下瞬时切换且不请求重绘。
- 主题沿用桌面端的 JSON token：`theme.json` 为默认，`themes.json` 按 token 覆盖，`danmo-ui-core` 负责解析成 Native `Palette`，不依赖 CSS。
- 组件不感知会话、项目、Agent、数据库等产品概念。Agent 工作流原语（MessageBubble / Composer / ToolCard）与页面组合位于 `danmo-work/native`，不在本仓库。
- 文档 Surface 各自实现，不构建统一文档模型；共享的只有生命周期、能力声明、不透明快照和保存策略。
- 无法安全写回的文档只允许阅读或另存副本；Agent 编辑前必须创建快照。
- UI 与 Agent 通过明确 API / DTO 衔接，禁止把 Agent 数据目录当作隐式协议。
- 图标为内置矢量绘制，不依赖图标字体下载。

## 字体

- Inter 440 / 530 / 600 为内置静态字重（SIL OFL），提供 UI 正文、标签与标题；epaint 不合成字重，三个字面缺一不可。
- 桌面端优先加载系统 CJK 字体（PingFang / 微软雅黑 / Noto Sans CJK），叠加符号字体；最后回退到内置单色 Noto Emoji 子集，覆盖 emoji 而不出现豆腐块。
- Web 演示内置两套 Noto Sans SC 按需子集（400 / 600，OFL），见 `examples/web-demo/assets/OFL.txt`。
- 桌面端可用 `DANMO_UI_CJK_FONT` 覆盖 CJK 字体路径。

## 第三方代码

- PdfCraft 文本层（MIT OR Apache-2.0）
- BetterOffice（Apache-2.0）：DOCX / XLSX / PPTX 解析、布局、公式计算与栅格化
- wry（Apache-2.0 OR MIT）、hayro（MIT OR Apache-2.0）
- Inter / Noto Sans SC / Noto Emoji（SIL OFL 1.1）
- 完整声明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 文档

- [架构与实现说明](docs/architecture.md)
- [设计规范](docs/design-system.md)
- [无头 Office 封装](docs/office.md)
- [路线图与阶段边界](docs/roadmap.md)
- [贡献指南](CONTRIBUTING.md)

## License

MIT © 2026 Danmo AI
