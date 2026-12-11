# 架构与实现说明

## 1. 依赖方向

```text
component-gallery / document-workbench
                │
                ▼
            danmo-ui (facade)
        ┌───────┼──────────────────────────────┐
        ▼       ▼              ▼               ▼
 danmo-shell-egui  danmo-markdown  danmo-code-view
        │               │              │
        └───────────────┴──────────────┘
                        │
        ┌───────────────┼───────────────┐
        ▼               ▼               ▼
    danmo-pdf      danmo-word      danmo-sheet / danmo-slides
                        │               │
                        └── betteroffice ──┘
                        ▼
                danmo-document-core
                        ▼
                  danmo-ui-egui
                        ▼
                  danmo-ui-core
```

- `danmo-ui-core` 只依赖 egui 的基础类型（`Color32`、`Key`、`Id` 等），不依赖运行时、网络或文件系统。
- 组件 crate 不依赖产品业务、SQLite、Agent 运行时。
- 示例应用负责组装，不把业务状态塞回组件。

## 2. 主题与字体

主题由 `Theme` 携带：

- `Palette`：语义色（surface / label / border / accent / success / warning / danger / syntax）。
- `Typography`：caption 11 / nav 13 / body 13 / prose 14 / title 17 / display 20 / mono 14；Inter 440 / 530 / 600。
- `Spacing`、`Radius`、`Motion`。
- `spec`：v2 设计规范的字号 / 字重、控件几何与焦点环。

组件类型与尺寸以 [`design-system.md`](design-system.md) 和 `theme/spec.rs` 为准。视觉基准是 opencode-rune 的 Rust UI（MIT，见 `THIRD_PARTY_NOTICES.md`；OpenCode 为其上游归属），不直接对照 Web 版；本仓库不包含上游应用代码。

主题是数据：`danmo-ui-core/assets/theme.json` 是默认主题（石墨蓝），`themes.json` 提供 47 套内置主题，每套按 light / dark 覆盖自己的 token。token 可以是 `#rrggbbaa` 字面量，也可以引用 palette（`grey-1100`、`alpha-light-6`），首次读取时解析。

内置主题按实际配色命名（id 如 `graphite-blue` / `fog-teal`，显示名如「石墨蓝」「雾灰青」），不沿用上游的产品或编辑器品牌名；上游 id 保留在 `ThemeInfo::source_id`，便于对照和更新 `themes.json`。

`Theme::named(id, mode)` 把主题解析成 `Palette` 与圆角等度量；`all_themes()` / `theme_info(id)` 列出内置主题，`ThemeInfo::swatch(dark)` 给出五段预览色，供主题选择器使用。应用只需保存主题 id 与明暗模式，不依赖 CSS 变量。

`danmo_ui_egui::apply_theme(ctx, &theme)` 同时设置 egui 的 Dark/Light style 并写入 context，组件通过 `ThemeExt::danmo_theme()` 读取。

字体安装：

- egui 默认字体不含中文；`fonts.rs` 加载系统 CJK 字体作为 Proportional / Monospace 的 fallback。
- 快捷键使用 ⌘ / ⇧ / ↑ 等符号，额外加载系统符号字体，避免缺字 panic。
- 不内嵌大型 CJK 字体，保持仓库体积。

## 3. 文档宿主协议

`danmo-document-core` 只统一：

```rust
DocumentId / DocumentKind
LoadState / LoadProgress / DocumentError
DocumentCapabilities
Viewport / Zoom / HostFocus / HostIme
ImportRequest / ExportRequest / ExportProgress
EngineSnapshot   // 不透明字节，宿主只存储与版本化
SavePolicy
DocumentEventEnvelope
DocumentMeta
```

不统一内容模型：

- Markdown 的块与内联样式由 `danmo-markdown` 定义。
- Sheet 的单元格、公式由 `betteroffice-xlsx` 的计算结果定义。
- Word / Slides 同理。

`SavePolicy` 是数据安全门：

| 策略 | 可写回 | 可导出 | 典型对象 |
|---|---|---|---|
| Editable | 是 | 是 | Markdown、已验证的基础能力 |
| SaveCopyOnly | 否 | 是 | Word / Sheet / Slides 基础能力 |
| ReadOnly | 否 | 否 | PDF、旧 Univer IR、代码查看 |

`DocumentMeta::can_write_back()` 与 `can_export()` 同时考虑能力声明和策略。

## 4. Markdown 渲染

流程：

```text
pulldown-cmark events
  → 线性渲染状态机（列表 / 引用 / 表格 / 代码块）
  → LayoutJob（字体、颜色、搜索高亮、链接下划线）
  → egui Label / Grid / Frame
```

- TOC 由单独的事件扫描生成，使用标题文本生成稳定 anchor。
- 搜索对 ASCII 大小写不敏感，对中文精确匹配；匹配区间在渲染时生成高亮背景。
- 列表的 tight / loose 语义都处理：tight list 不产生 Paragraph 事件时在 `End(Item)` 刷新内联内容。
- 代码块提供语言标签与复制按钮；暂不做语法高亮（代码 Surface 已有 tokenizer，后续可复用）。
- 本地图片通过 `image` 解码并缓存为 egui 纹理；缺失 / 远程图片显示带说明的回退卡片。
- `MarkdownOptions::streaming` 会在渲染前补齐未闭合的代码 fence，并在末尾绘制光标；`selectable` 让段落、标题、表格与代码标签参与 egui 的跨标签选择。
- `diff` / `patch` fence 按行着色（新增 / 删除 / hunk）；`mermaid` fence 解析 `flowchart LR|TD` / `graph` 的节点与 `-->` 边并自动布局，其他语法回退为占位卡片并保留源码。
- 搜索支持命中高亮与当前命中强调；`search_next` / `search_prev` 会滚动到所在块。
- 本地图片由 `image` 解码；远程图片通过 `MarkdownView::with_image_loader` 交给 Host，加载失败会缓存并显示说明。

## 5. 代码视图

- `ropey` 保存文本缓冲，行级虚拟化只绘制可见行。
- 行号、选择区间、搜索高亮、复制快捷键均在手绘 canvas 中完成。
- 语法着色优先使用 tree-sitter（Rust / Go / TypeScript / Python / JSON）；无 grammar 时回退到单行 tokenizer。
- `Language` 从扩展名推断；未知语言退化为纯文本。
- 大文件不进行全量行布局，只对可见行创建 `LayoutJob`。

## 6. Diff

- `similar::TextDiff::from_lines` 生成操作序列。
- Replace 操作把删除行与插入行按序配对，供分栏视图对齐。
- 统一视图把 Replace 展开为「删除行 + 插入行」。
- 分栏视图左右两侧按最长行计算内容宽度，放在水平滚动区域，避免截断长行。
- 统计新增 / 删除行数；语法着色复用代码视图 tokenizer。

## 6.5 Code 与 Diff 交互

- Diff 的折叠是纯状态机：`gaps` 记录未修改段落的 (起点, 长度)，`folds` 记录 Folded{top,bottom} / Expanded；`visible()` 把折叠段渲染成"分隔条 + 上下文"，统一与分栏各有一份 gaps（Replace 配对让两者行号不同），折叠状态共享。
- 词级高亮只在 Replace 行对内部做二次 `TextDiff::from_words`，取首个到末个变更词的连续区间；两侧分别作为 `Overlays.emphasis` 传进 `line_job`。
- Code 搜索在 `set_search` 时物化全部命中，当前命中通过 `active_match` 索引，`next_match` / `prev_match` 负责滚动；渲染不再逐行重算。
- Code 的 `from_path` 捕获读取失败为 `LoadState::Failed`，二进制文件只给大小与空态，不把内容当文本渲染。

## 7. PDF Surface

- `hayro` 在 CPU 上把页面栅格化为 RGBA，同时通过自定义 `Device` 采集 glyph。
- 页面按需渲染并缓存为 egui 纹理，只渲染视口内页面。
- 支持连续滚动、缩放 / 适应宽度、缩略图、文本搜索命中导航、几何选区与复制。
- 文本层记录每个 glyph 的 `rect` / `quad` / 书写方向，选区按 quad 绘制，搜索在归一化文本上映射回 glyph 范围。
- 文本层参考并移植自 PdfCraft 的 `pdfcraft-render`（MIT OR Apache-2.0），见 `THIRD_PARTY_NOTICES.md`。
- `SavePolicy = ReadOnly`。

## 8. Office 只读 Surface

三个 Office Surface 共用 [BetterOffice](https://github.com/openooxml/betteroffice)（Apache-2.0，纯 Rust 的 OOXML 引擎）作为底层：解析、样式继承、排版、公式计算与栅格化都由引擎完成，本仓库只做内容映射、交互与呈现。引擎以原生 crate 运行，不引入 Chromium / OnlyOffice / Univer。

- **Word**：直接驱动 `docx-edit` / `docx-layout` / `docx-raster`：打开时**只排版一次**并保留整份文档的 display list，页数与每页尺寸直接从 `display_list.pages` 读到，不需要逐页试渲染；之后每页只做一次栅格化（不再重新排版），按可见区渲染并缓存为 egui 纹理。字体链由 `betteroffice-fonts` 的 Latin / Intl / CJK 打包字体解析，图片按 `word/_rels` 关系与 `scoped_image_key` 归集。文本模型（段落 / 标题 / 表格计数、全文复制）来自 facade 的 `paragraphs()` 与 `structure()`（关闭栅格特性，只做解析）。该管线移植自 BetterOffice 的 native viewer 与 opencode-rune 的 `crates/office-preview`（Apache-2.0）。
- **Sheet**：`betteroffice-xlsx` 以 `open_recalculated` 打开并重算公式，`export_structured` 返回稀疏单元格（A1、值、公式、引擎格式化后的显示文本），映射到虚拟网格；公式栏显示公式，复制取格式化文本。选区是矩形（锚点 + 活动格），`edit_cells` 一次写入多格（TSV 粘贴、清空选区），合并与行列操作走 `apply_ops` 的 `MergeCells` / `UnmergeCells` / `InsertRows` 等，均为一步撤销。
- **Slides**：`betteroffice-pptx` 的 `snapshot()` 提供幻灯片文本，`render_png` 逐页栅格化，缩略图与画布共用纹理缓存。

渲染按需：打开时付一次排版成本，滚动到可见页时每帧最多栅格化一页，纹理按 (页, 缩放) 缓存并限制在 32 张。

### 编辑

三个 Surface 都直接接引擎的编辑会话，UI 只做选区、输入与重渲染：

- **Word**：点击页面时按 display list 中 glyph run 的 `block_key`（`body:pN`，有 `w14:paraId` 时优先用它）定位段落，提交走 `replace_paragraph_text_at`，保存后用同一管线重新排版（页数可能变化，纹理缓存整体失效）。
- **Sheet**：单元格编辑走 `edit_cell`（公式以 `=` 开头），引擎重算并返回变更；撤销 / 重做走 `undo` / `redo`，每次变更后重新导出稀疏单元格刷新缓存。几何（`cell_rect`）与行 / 列命中（二分查找）都来自引擎。
- **Slides**：画布点击走 `hit_test` 取形状，找到其 text story，提交走 `set_story_paragraphs`（保留首个 run 的样式），随后重渲染该页。功能区（按 BetterOffice / Office 的分组样式）提供 `add_shape` / `add_text_box`（拖拽出矩形，EMU = px × 9525）、`remove_shape`、`format_text` 与 `set_paragraph_alignment`，历史走引擎的 `undo` / `redo`。

常用操作：快捷键在 Surface 内统一处理，输入框聚焦时让位给文本编辑（`egui_wants_keyboard_input`）。表格的 ⌘C / ⌘V 走系统剪贴板的文本（粘贴事件取第一行、按单元格输入解析），幻灯片复制的是引擎快照里的预设几何 + 矩形 + 解析后的填充色，粘贴即 `add_shape` 偏移 24px；删除、撤销、恢复、复制幻灯片都直接调引擎。

写回策略：三个 Surface 暴露 `save_bytes()`，自身从不写文件；`SavePolicy` 默认 `Editable`，宿主可把某个文档降为 `SaveCopyOnly` / `ReadOnly`，UI 与能力声明都按策略收敛。

## 9. 组件层

基础控件覆盖按钮、图标按钮、文本 / 数字输入、勾选 / 勾选组 / 单选组、开关、下拉、分段、页签（Tabs / PillTabs / SectionTabs）、滑块、RangeSlider、ColorPicker、DateTimeField、Toolbar、Card、Collapse、ActionCard、列表、树、虚拟化树、虚拟表格、虚拟列表、分栏、Stack、Row / Col 响应式栅格、Inspector、PrefForm / PrefPane、MenuButton、CommandPalette、Dialog、ToastHost、AppBar、Tooltip、Drawer、CountBadge、Skeleton 等。

应用外壳（AppBar / Tooltip / Drawer）与页签体系（Tabs / PillTabs / SectionTabs）已补齐。Agent 工作流原语与页面组合（MessageBubble / Composer / ToolCard）属于产品 UI，位于 `danmo-work/native`。与 dq-ui 的剩余共享差距主要是 DatePicker、RangeSlider / ColorPicker / DateTimeField 等。

## 10. 动效与强调色

`danmo-ui-core::motion` 提供弹簧预设：`SNAPPY`（180ms UI 过渡）、`SMOOTH`、`GENTLE`、`BOUNCY`，以及 `SpringSpec` / `SpringState` 半隐式 Euler 积分。组件用 `danmo_ui_egui::motion::spring` / `spring_bool` 读取，状态存在 `Context` 中；设置 `set_reduce_motion(ctx, true)` 或环境变量 `DANMO_REDUCE_MOTION=1` 时直接返回目标值，不请求重绘。`Drawer` 已支持 `.motion(motion::SNAPPY)`。

强调色直接取主题的 `text-text-accent`；pressed 在 OKLCH 空间下调亮度，半透明 tint / surface / border 由 accent 派生，on-accent 文字按相对亮度选择；中性面与语义色全部来自主题 token。

## 11. 应用外壳

`AppBar` 提供全宽标题栏：leading 插槽、标题 / 副标题、右侧动作区，底部发丝线；高度与内边距来自组件常量，颜色来自 theme。

`Tooltip` 挂在任意 `Response` 上，复用 egui 的悬停延迟与定位，文本、快捷键提示和最大宽度由设计系统控制。

`Drawer` 是覆盖式侧栏：scrim 遮罩、按 `Motion::normal` 滑入、Esc / 遮罩 / 关闭按钮三种收起方式。它从 `Context` 渲染，调用方在 update 循环里传入 `&mut bool`，内容与 Dialog 一样是任意 `Ui`。

三个组件都不感知会话、项目或 Agent，只消费 theme 与调用方状态。

导航页签分三档：`Tabs` 用于常规页签，`PillTabs` 用于紧凑的工作区切换（可带图标与计数），`SectionTabs` 用于页面内分区（全宽基线 + 强调色下划线）。`CountBadge` 以覆盖方式挂在内容右上角，数字超过上限显示 `99+`，为零时默认隐藏。

## 12. WebView（原生）

`danmo-webview` 用 wry 在窗口里嵌一个平台 WebView：

- egui 侧用 `egui::EmbeddedView` 占住矩形，矩形随布局进入 `PlatformOutput::embedded_views`；
- 宿主在 `eframe::App::output_hook` 里调用 `WebViewPanel::sync`，首次用 `Frame::embedded_views()`（实现 `HasWindowHandle`）`build_as_child` 创建子视图，之后每帧 `set_bounds` / `set_visible`；
- 地址栏、后退 / 前进 / 刷新由组件自身处理，页面加载完成由 wry 的 page-load 回调写回地址栏与历史；egui 有弹层打开时自动隐藏 WebView，避免原生子视图压住菜单；地址规范化（缺协议补 `https://`、本地路径转 `file://`）有单测；
- 该 crate 只在桌面目标构建；Linux 需要 webkit2gtk 开发包，wasm 演示不依赖它。
- Workbench 把 `WebViewPanel` 作为第 8 种 Surface（只读）：文档树 / 命令面板可打开，原生视图由 `App::output_hook` 同步；无窗口的 kittest 预览只画占位框与地址栏。

## 13. Web 演示

`examples/web-demo` 使用 `wasm32-unknown-unknown` + `eframe`（glow/WebGL2）提供浏览器预览。它只依赖 `danmo-ui-core` 与 `danmo-ui-egui`，因此不引入 PDF、Office、tree-sitter 和文件系统依赖。字体使用按需裁剪的 Noto Sans SC 子集（OFL），避免浏览器端依赖系统字体。

该演示不改变 Native 桌面形态：桌面仍使用 eframe + wgpu，正常启动不加载 Chromium。分区、主题与明暗可通过查询参数深链接（`?section=themes&theme=frost-blue&mode=light`），主题 id 与 `all_themes()` 中的配色命名一致。

## 14. Shell 组件

Agent 工作流原语（MessageBubble、Composer、ToolCard）与页面组合（会话侧栏、Agent Stream）位于 `danmo-work/native`，不放进本仓库。

`Row` / `ColSpan`：24 栏栅格，支持 `sm/md/lg/xl` 断点（768 / 992 / 1200 / 1920），按可用宽度解析 span 并自动换行。

`PrefPane`：带标题与说明的偏好分组容器；`inspector_empty` / `inspector_stack` 补齐 Inspector 的空态与紧凑分组。

`Inspector`：右栏标题、副标题、可折叠 section（状态存入 egui memory），并提供 `inspector_kv` / `inspector_list` / `inspector_callout` 组合件。
- `PrefForm`：两列表单，label / description / control，`PrefFormState::dirty` 聚合变更。
- `CommandPalette`：模糊评分、分类、快捷键展示、↑↓ / Enter / Esc、点击背景关闭；打开时自动聚焦搜索框。

## 15. 可访问性与测试

- 所有可交互自定义组件调用 `Response::widget_info` 或 `accessible_name`，保证屏幕阅读器与 kittest 查询可用。
- kittest 渲染会检查未命名输入控件；CI 中运行的组件测试覆盖按钮、命令面板、主题切换、搜索。
- 预览测试标记为 `#[ignore]`，手动渲染 PNG 用于视觉评审，避免无 GPU 的 CI 失败。

## 16. 性能与回归

- `Table`、`TreeState::show_virtual` 与 `virtual_list` 都按固定行高（row pitch）只布局可见窗口；`virtual_list` 直接由滚动偏移计算可见行范围，内容高度用空白补齐，避免大列表的逐行测量。
- 滚动条由 theme 统一设置：浮动宽度、handle 最小长度、透明度与 `scrollbar_thumb` / `scrollbar_thumb_hover` 色板。
- `tests/a11y_golden.rs` 把每个 Gallery 分区的 AccessKit 树（role / label / value / selected）与 `tests/a11y/golden/*.json` 对拍，默认在 CI 运行；`UPDATE_A11Y_GOLDEN=1` 更新。
- `tests/kit_diff.rs` 渲染固定分区并与 `tests/kit/*.png` 做像素对拍（容差 8/255，差异上限 0.2%）；需要 GPU，标记为 `#[ignore]`，用 `UPDATE_KIT_SNAPSHOTS=1` 更新基线。

## 17. 已知边界

- 代码 / Markdown 尚未实现字符级文本选择；PDF 已支持 glyph 级选区。
- 未做 Windows / Linux 中文 IME 真机矩阵，只保留设备测试入口。
- PDF 文本层尚未移植 `/ActualText` 替换、多栏 / 竖排 / 曲线文本的完整 flow 排序，以及 PdfCraft 的连字符/连字搜索细节；Word / Sheet / Slides 编辑尚未实现。
- 远程 Markdown 图片不加载；本地图片已支持。
- 抽屉未做焦点陷阱，键盘仍可 Tab 到遮罩后的控件。
- Mermaid 仅支持基础 flowchart；sequence / class / state 图仍回退为源码卡片。
- Web 演示只覆盖组件与主题，不包含文档 Surface、PDF、Office 与 tree-sitter。
- tree-sitter 是全量重解析 + 行级缓存，尚未使用增量 parse。