# danmo-ui

简体中文 | [English](README.en.md)

[![License](https://img.shields.io/github/license/danmo-ai/danmo-ui)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.100-orange)](https://www.rust-lang.org/)

Danmo 桌面产品的 **Native 设计系统与文档 Surface**。基于 **egui / eframe + wgpu**，正常启动不加载 Chromium。

本仓库只负责 **UI 层**：设计令牌、通用组件、Shell 组件，以及 Markdown / 代码 / Diff / PDF / 图像 / Word / Sheet / Slides / WebView 文档界面。Agent Loop、模型目录、协议 / 方言等引擎内核在 [danmo-agent](https://github.com/danmo-ai/danmo-agent) 与 [danmo-work](https://github.com/danmo-ai/danmo-work)，不在本仓库范围内。

`danmo-work/native` 直接以本仓库作为产品 UI 的组件、主题与文档 Surface 来源；产品业务原语（MessageBubble / Composer / ToolCard / 会话布局）留在宿主。

![组件画廊](docs/screenshots/gallery.png)

![文档 Workbench](docs/screenshots/workbench.png)

![主题预设](docs/screenshots/themes.png)

![数据展示与表格](docs/screenshots/components.png)

![应用外壳](docs/screenshots/chrome.png)

![更多控件](docs/screenshots/controls.png)

![页签与计数徽标](docs/screenshots/navigation.png)

![Web 演示 · 主题](docs/screenshots/web-demo-themes.png)

![Web 演示](docs/screenshots/web-demo.png)

![Web 演示 · 浅色主题](docs/screenshots/web-demo-light.png)

![PDF、Word、Sheet、Slides 只读 / 编辑 Surface](docs/screenshots/surfaces.png)

![Mermaid 与 Diff fence](docs/screenshots/markdown-fences.png)

## 当前状态

**UI / Surface 层已收口**（含 PDF、图像、Office 只读 / 编辑 Surface、无头 Office 封装与嵌入式 WebView），可独立构建、运行与测试：

- **设计系统**：以 Rust 参考实现的设计系统为基准（MIT，见 `THIRD_PARTY_NOTICES.md`）；组件类型、尺寸与迁移状态见 [docs/design-system.md](docs/design-system.md)，其中 §4.2.1 规定宿主产品页按钮层级、尺寸、图标语义与本地化术语。颜色、字体、间距、圆角、动效复用桌面端 JSON 主题系统（`theme.json` 默认，`themes.json` 提供 47 套内置主题，light / dark 双模式，按配色命名）。
- **质感与动效**：悬停 / 按下 100ms / 80ms cubic-out 交叉淡入；开关、单选、复选、输入框焦点与清除按钮平滑过渡；Tabs 下划线、PillTabs / SectionTabs 选中块与 Segmented 滑块弹簧滑动；Select 箭头旋转，弹层 / 提示 / 对话框 / 通知缓动入场；Loader、Skeleton、TextShimmer 按 30fps 采样；全部尊重 Reduce Motion（瞬时落到目标态且不再请求重绘）。
- **基础控件**：按钮、图标按钮、Field / TextInput（支持 `password` 密钥掩码与 `quiet` 无阴影搜索态）/ TextArea / InlineInput、数字输入、勾选、勾选组、单选组、开关、下拉、分段（含 `quiet` 视图切换）、页签、滑块、RangeSlider、ColorPicker、DateTimeField、Keycap、Avatar、DiffChanges、ProgressCircle、TextShimmer、StatusChip、图表（BarChart / LineChart / Sparkline / StackedBarChart，基于 `egui_plot`）。
- **结构组件**：Card、Section、Toolbar、Divider、EmptyState、Collapse、ActionCard、WorkspacePane、虚拟列表、虚拟化树、虚拟表格（可点击排序表头、横向滚动）、可拖拽分栏、Stack 与 Row / Col 响应式栅格；ListRow 支持 `neutral_selected` 导航选中样式（不画强调色竖条）。
- **Shell 组件**：Inspector（kv / list / callout / empty / stack 组合件）、PrefForm / PrefPane（脏状态跟踪）、CommandPalette（模态焦点陷阱与关闭后焦点恢复）、MenuButton / MenuItem / 右键 `context_menu`。
- **应用外壳**：AppBar、Tooltip（支持朝上弹出，避开原生 WebView 遮挡）、Drawer（遮罩、滑入动画、Esc / 遮罩 / 关闭按钮、模态焦点陷阱与焦点恢复）、Dialog / Confirm（模态焦点陷阱与焦点恢复）、ToastHost。
- **反馈组件**：Badge、CountBadge、StatusDot、StatusChip（可悬停的进程状态胶囊，支持 tone / pulse / meta / chevron）、Notice、Progress、Spinner、Skeleton。
- **导航页签**：Tabs、PillTabs（图标 / 计数）、SectionTabs（全宽下划线）、Segmented，统一 roving focus 与方向键 / Home / End 导航。
- **可访问性**：交互组件提供可访问名称；Select 键盘打开 / 选择 / Esc 归还焦点；SplitPane 分割条方向键调整；Tree / Table 键盘行导航与排序；ImageView 键盘缩放平移；图表提供可访问摘要；覆盖组件级 kittest、键盘测试与 a11y golden。
- **预览与视觉回归**：kittest 渲染 PNG（手动执行）与 kit-diff 像素快照。

## 文档 Surface

- **Image**：`ImageView` 默认适应窗口，支持 10%–800% 缩放、拖拽平移、双击切换适应 / 原始、键盘缩放平移；`FrameView` 复用单个纹理承载连续直播帧，解码出错时保留上一帧。
- **Markdown**：标题、正文、列表、引用、表格（按分隔行对齐左 / 居中 / 右）、脚注引用与定义、数学公式（行内 / 块级 TeX 转可读 Unicode）、安全内联 / 块级 HTML（常用标签样式与实体解码，脚本 / 样式块丢弃）、行内链接（http / https / mailto 悬停提示并新标签页打开）、代码块、任务列表、TOC、搜索高亮与上 / 下一个跳转、源码模式、本地图片、`compact(true)` 窄面板排版；流式渲染（自动闭合未完成 fence + 光标）、代码块语法高亮与搜索命中高亮、diff fence；跨块字符级选择（独立选区模型公开 `selection_state` 与 `insertion_point`，双击选词、三击选行、Shift+方向键扩展、⌘A / ⌘C / Esc）与选区复制 / 清除 API；远程图片由 Host 注入 `ImageLoader`（LRU 纹理与失败缓存、按失败类型占位与重试）。
  - Mermaid：flowchart（`subgraph` 嵌套分组、边标签）、sequence（autonumber 与激活条）、class（类注解）、state、ER、pie、gantt、mindmap、timeline、journey、quadrant、gitGraph、sankey、block、requirement、xychart（柱状 / 折线）、kanban、packet、architecture；除 xychart 外支持 `click` / `href` 外链（仅 http / https / mailto，可聚焦 Link 角色 + Enter / Space）与 `classDef` / `class` / `style` 节点样式，非法样式 / 未知目标 / 重复点击回退源码卡片。
- **Code**：行级虚拟化（变高换行共用偏移模型）、行号、tree-sitter 语法着色、跨行字符级选区与行号栏整行选择、自动换行开关、顶部查找条（⌘F、n/m 计数、上一个 / 下一个、区分大小写、全词匹配、替换当前 / 全部替换、Esc 清除）、跳转到行（⌘G）、括号引号自动配对与配对括号高亮、多行 Tab / Shift+Tab 缩进、Enter 自动缩进、⌘/ 行注释、Alt+↑/↓ 移动行、⌘D 复制行、⌘⇧K 删除行、单缓冲区原文编辑 + 撤销 / 重做、复制、二进制与读取失败空态。
- **Diff**：统一 / 分栏视图、行号、统计、tree-sitter 语法着色、`DiffView::from_patch` 审阅 git patch；未修改段落按 20 行折叠（点击展开、双击全部、表头一键展开 / 折叠），替换行词级高亮，`]` / `[` 跳变更、`j` / `k` 移行、Esc 清除、⌘C 复制行；搜索与 Code 共用 n/m 跳转。
- **PDF**：纯 Rust 渲染（hayro）、连续滚动、页码输入跳转与复制全部文本、缩放 / 适合宽度 / 适合页面 / 原始大小、页面 90° 旋转（同步缩略图 / 选区 / 链接坐标）、缩略图与文档大纲（解析 `/Outlines` 嵌套书签及显式 / 命名目标，点击跳页）、文本层搜索（逐命中导航与当前命中强化高亮）、单页 / 跨页几何选区（双击选词、Shift 点击扩展）、选区复制與命中高亮；页面链接批注渲染为可聚焦 Link 区域（悬停高亮、URI 仅 http / https / mailto 点击 / Enter / Space 新标签页打开，内部 `/Dest` / `GoTo` 跳页）；文本层支持 `/ActualText`、竖排书写方向、弧线 / 路径文字合并、多栏 / 页眉页脚阅读顺序，搜索归一化连字与行尾连字符。
- **Word**（BetterOffice DOCX 排版与分页栅格化，逐页滚动、缩放、文本统计与复制；点选段落编辑）：
  - 文本与段落：正文 / 标题 1–3 与文档自有段落样式、加粗 / 倾斜 / 下划线 / 删除线 / 字体族与字号 / 字符间距 / 文字颜色 / 高亮 / 上下标 / 小型大写 / 全部大写 / 隐藏文字，run 级选区格式（`format_range`）；上 / 下方插入段落、删除段落、上移 / 下移正文段落、两端对齐与分散对齐、从右到左排版；行距、段间距、与下段同页 / 段中不分页 / 孤行控制、缩进增减与首行 / 悬挂 / 右缩进预设、自定义制表位、段前分页、段落底纹 / 边框；项目符号 / 编号列表（9 级嵌套、增 / 降级、取消列表）。
  - 页面：纵向 / 横向、窄 / 常规 / 宽边距、A3 / A4 / A5 / Letter / Legal 纸张、页面顶端 / 居中 / 底端 / 两端对齐、页面边框；默认 / 首页不同 / 奇偶页不同的页眉页脚与关闭开关；文字水印；单 / 两 / 三 / 四栏等宽分栏、18 / 36 / 54 pt 栏间距与栏间分隔线；自动页码（数字 / 页码与总页数 / 中文「第 X 页 / 共 Y 页」）、页码格式（阿拉伯 / 罗马 / 字母）与起始页码。
  - 表格与插入：插入 2×2 / 3×3 / 4×4 表格；「表格行列」插入 / 删除行列、删除当前表格、向右 / 向下合并、拆分、列宽加 / 减 24 pt 与平均分布；「表格样式」单元格底纹 / 边框 / 垂直对齐 / 重复表头；「表格布局」行高（24 / 36 pt、固定 36 pt、自动）、禁止 / 允许跨页断行、单元格内边距、文字方向、表格水平对齐与自动 / 固定布局；超链接段落；宿主提供图片选择器时按比例插入内联图片（保存自动写 media 与关系）；脚注 / 尾注插入与注释编辑条。
  - 审阅与查找：批注与修订侧栏（`resolve_revision` 逐条接受 / 拒绝修订，添加 / 解决 / 重新打开 / 编辑 / 回复 / 删除批注），字体 / 变更菜单按 run 选区应用格式；文档内搜索与替换（命中计数、上 / 下一个、定位段落与滚动、替换当前 / 全部替换）、标题大纲菜单；⌘Z / ⇧⌘Z 最多 64 步快照历史。
- **Sheet**（BetterOffice 打开并重算公式，几何来自引擎）：
  - 网格与编辑：拖选、整行 / 整列选择、合并 / 取消合并、插入 / 删除行列、边框预设、冻结行列、行高 / 列宽预设 / 重置 / `autofit_columns`；双击或再点单元格原地编辑，公式栏可编辑，TSV 复制 / 粘贴，Delete 清空，撤销 / 重做、脏状态与 `save_bytes`。
  - 格式与数据：数字格式（自动 / 文本 / 数字 / 百分比 / 科学 / 货币 / 日期 / 时间 / 小数位）、字体 / 字号 / 颜色 / 填充 / 对齐 / 换行 / 边框；格式刷（复制 / 平铺应用 / 清除剪贴板 / 清除选区格式）；填充（向下 / 向右并翻译相对公式）；区域排序（升序 / 降序，保留样式与公式翻译）；条件格式（cellIs 规则、颜色预设、应用 / 清除、逐条删除，命中格按最高优先级渲染色 / 加粗）。
  - 查找与工作簿：跨表查找 / ⌘F（区分大小写开关、n/m、上 / 下一个、高亮命中格，替换当前 / 全部替换文本单元格并跳过公式）；工作表新建 / 重命名 / 左移 / 右移 / 删除；命名区域编辑条；自动筛选开关与表头下拉指示；超链接条（插入 / 移除，强调色下划线，⌘ 点击打开）。
- **Slides**（BetterOffice 解析与逐页栅格化，缩略图与阅读画布）：
  - 编辑：选择 / 文本框 / 矩形 / 椭圆 / 圆角矩形 / 线条，拖拽绘制；8 手柄移动 / 缩放、方向键微移；双击文本框编辑（选区级加粗 / 倾斜 / 下划线 / 删除线 / 文字颜色，多段保留各段 run 样式、项目符号与对齐）；复制 / 粘贴保留填充、描边与文字；图片插入（宿主流选择器）；表格行列插入（上方 / 下方、左侧 / 右侧、按原列宽复制插入）与删除、单元格双击编辑。
  - 版式与外观：新建 / 复制 / 删除幻灯片、缩略图拖动排序、⌘D 复制当前页；「幻灯片设置」版式切换（自动匹配占位符）与主题色纯色背景；项目符号开关；边框颜色 / 粗细、对齐幻灯片、置顶 / 置底 / 上移 / 下移、形状调整预设（圆角 / 五角星 / 箭头 / 三角形 / 燕尾）；演讲者备注；批注面板（解决 / 重新打开 / 回复 / 删除）。
  - 搜索替换与快捷键：跨页搜索形状文本（n/m、上 / 下一个并选中形状），「替换」展开替换当前 / 全部替换（保留段落对齐、项目符号与 run 样式）；三个 Surface 共用 ⌘Z / ⇧⌘Z、⌘C / ⌘V、Delete；幻灯片另有 ⌘D / ⌘B / ⌘I。
- **编辑入口**：三个 Surface 都走 BetterOffice 编辑会话（Yrs / change set），不经过 MCP 或 Agent；宿主决定何时写回。
- **工具栏**：三个 Surface 共用 `danmo_ui_egui::ribbon` 分组功能区（图标按钮 + 居中分组标题 + 组间分隔线，统一按钮行高；分组取自 BetterOffice 原生工具栏；未接入项按原生位置保留并禁用）。
- **Office 引擎**：DOCX / XLSX / PPTX 解析、布局、公式计算与栅格化统一交给 [BetterOffice](https://betteroffice.dev)（Apache-2.0，纯 Rust），UI 只负责交互与呈现。
- **无头 Office 封装**：`danmo-office` 提供统一打开 / 读取 / 保存、段落索引、单元格区域、幻灯片形状大纲、PDF 文本与搜索、按页 PNG 导出、CSV ↔ 工作簿转换，供宿主封装内置工具，见 [docs/office.md](docs/office.md)。
- **数据保护门**：`SavePolicy`（Editable / SaveCopyOnly / ReadOnly）与 Effective Capabilities；无法安全写回的文档只允许阅读或另存副本。
- **中文优先**：Inter 440 / 530 / 600 + 系统 CJK 字体回退、符号字体回退、单色 Noto Emoji 子集、中文 IME 使用 egui 原生输入。
- **主题重绘**：Markdown / PDF / Word / Sheet / Slides 表面（含 Mermaid 图、工具栏与选区）均随设计主题切换重绘。

## 范围边界

以下内容不在本仓库当前范围内或依赖外部条件：

- Agent Loop、模型目录、协议 / 方言与产品业务原语（位于 danmo-agent / danmo-work/native）
- 受 BetterOffice 当前能力限制的 Office 操作（如 Sheet 行列隐藏 / 移动、实际筛选执行、图表创建与部分复杂形状操作）
- LSP、多光标编辑与完整源码双向编辑
- PDF 真实复杂语料回归、Windows / Linux 中文 IME 真机矩阵与 WebView 跨平台真机回归
- 尚未支持的 Mermaid 语法细节继续回退为源码卡片

## Crates

| Crate | 职责 |
|---|---|
| `danmo-ui-core` | Token、JSON 主题（47 套）、图标、命令、快捷键、弹簧动效预设、TestId |
| `danmo-ui-egui` | egui 通用组件、布局、字体安装、主题应用、动效与绘制辅助 |
| `danmo-shell-egui` | Inspector、PrefForm / PrefPane、CommandPalette、Menu 辅助 |
| `danmo-document-core` | 文档宿主协议、能力声明、SavePolicy、不透明快照 |
| `danmo-image` | 图像解码与缓存、`ImageView` 查看器、`FrameView` 连续帧 Surface |
| `danmo-markdown` | Markdown 阅读 / 源码 / 搜索 / 流式 / 选区 / 安全 HTML / 数学公式 / 完整 Mermaid 图族 |
| `danmo-code-view` | 虚拟化代码查看 / 原文编辑、tree-sitter 语法着色、统一 / 分栏 Diff |
| `danmo-pdf` | 纯 Rust PDF 渲染、缩略图、大纲、缩放、旋转、文本层搜索与几何选区 |
| `danmo-webview` | 嵌入式 wry 子 WebView（地址栏、站点图标、前进后退刷新、缩放、页内查找、打印、外部链接 / 下载策略、失败页重试、元素批注），由 egui `EmbeddedView` 矩形驱动 |
| `danmo-word` | DOCX Surface（BetterOffice 分页预览、段落 / 表格 / 批注修订 / 页面设置编辑） |
| `danmo-sheet` | XLSX 虚拟网格与工作表（BetterOffice 公式重算、单元格 / 结构 / 格式编辑） |
| `danmo-slides` | PPTX 幻灯片画布（BetterOffice 栅格化、幻灯片 / 形状 / 文本 / 表格 / 批注编辑） |
| `danmo-office` | 无头文档理解 / 编辑封装层（统一打开 / 读取 / 保存、按页 PNG 导出、CSV 双向转换），见 [docs/office.md](docs/office.md) |
| `danmo-ui` | Facade 与 prelude |
| `component-gallery` | 组件画廊（示例应用） |
| `document-workbench` | 文档工作台（示例应用，含 WebView Surface） |
| `web-demo` | 浏览器 / WebAssembly 组件演示 |
| `webview-demo` | 原生窗口内的 wry WebView 示例 |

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
- 工具栏「页面缩放」菜单支持放大 / 缩小 / 重置（50%–300%，经 wry `zoom` 同步）；「页面内查找」/ ⌘F 打开查找条，正文文本节点大小写不敏感高亮并显示 n/m 命中，支持区分大小写、上一个 / 下一个与关闭恢复 DOM；「浏览器操作」菜单支持打印页面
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
- 主题沿用桌面端的 JSON token：`theme.json` 默认，`themes.json` 按 token 覆盖，`danmo-ui-core` 解析成 Native `Palette`，不依赖 CSS。
- 组件不感知会话、项目、Agent、数据库等产品概念。Agent 工作流原语（MessageBubble / Composer / ToolCard）与页面组合位于 `danmo-work/native`。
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
- [CHANGELOG](CHANGELOG.md)
- [贡献指南](CONTRIBUTING.md)

## License

MIT © 2026 Danmo AI
