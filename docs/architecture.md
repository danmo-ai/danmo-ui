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
                        └──── danmo-ooxml ────┘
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
- `Typography`：caption 12 / nav 13 / body 14 / title 16 / display 20 / mono 13。
- `Spacing`、`Radius`、`Motion`。

`ThemePreset` 提供 5 套可持久化主题：Mac 深色、Mac 浅色、Nord、Tokyo Night、Minimal 浅色。色板参考 dq-ui 的 token 主题，但由 `danmo-ui-core` 独立维护；应用只需保存 preset 枚举，不依赖 CSS 变量。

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
- Sheet 的单元格、公式由将来的 GridCraft 适配器定义。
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

## 7. PDF Surface

- `hayro` 在 CPU 上把页面栅格化为 RGBA，同时通过自定义 `Device` 采集 glyph。
- 页面按需渲染并缓存为 egui 纹理，只渲染视口内页面。
- 支持连续滚动、缩放 / 适应宽度、缩略图、文本搜索命中导航、几何选区与复制。
- 文本层记录每个 glyph 的 `rect` / `quad` / 书写方向，选区按 quad 绘制，搜索在归一化文本上映射回 glyph 范围。
- 文本层参考并移植自 PdfCraft 的 `pdfcraft-render`（MIT OR Apache-2.0），见 `THIRD_PARTY_NOTICES.md`。
- `SavePolicy = ReadOnly`。

## 8. Office 只读 Surface

`danmo-ooxml` 提供 ZIP 包与 XML / 关系解析，三个 Surface 各自维护内容模型：

- **Word**：`word/document.xml` → 段落、标题、加粗 / 斜体、编号列表、表格。
- **Sheet**：sharedStrings / inlineStr / 数字 / 布尔 / 公式缓存值 → 虚拟网格，支持工作表切换与单元格选择。
- **Slides**：`ppt/slides/slideN.xml` 标题与正文提取 → 16:9 画布与缩略图。

三者均为 `SaveCopyOnly` 或 `ReadOnly`，不自动覆盖原文件；编辑能力不在本阶段。

## 9. 组件层

基础控件覆盖按钮、图标按钮、文本 / 数字输入、勾选 / 勾选组 / 单选组、开关、下拉、分段、页签（Tabs / PillTabs / SectionTabs）、滑块、RangeSlider、ColorPicker、DateTimeField、Toolbar、Card、Collapse、ActionCard、列表、树、虚拟化树、虚拟表格、虚拟列表、分栏、Stack、Row / Col 响应式栅格、Inspector、PrefForm / PrefPane、MenuButton、CommandPalette、Dialog、ToastHost、AppBar、Tooltip、Drawer、CountBadge、Skeleton、ToolCard 等。

应用外壳（AppBar / Tooltip / Drawer）、页签体系（Tabs / PillTabs / SectionTabs）与 ToolCard 已补齐。与 dq-ui 的剩余差距主要是 DatePicker、MessageBubble、RangeSlider / ColorPicker / DateTimeField 与 Inspector / Pref 组合件；这些按产品需求逐项补充。

## 10. 动效与种子色

`danmo-ui-core::motion` 提供弹簧预设：`SNAPPY`（180ms UI 过渡）、`SMOOTH`、`GENTLE`、`BOUNCY`，以及 `SpringSpec` / `SpringState` 半隐式 Euler 积分。组件用 `danmo_ui_egui::motion::spring` / `spring_bool` 读取，状态存在 `Context` 中；设置 `set_reduce_motion(ctx, true)` 或环境变量 `DANMO_REDUCE_MOTION=1` 时直接返回目标值，不请求重绘。`Drawer` 已支持 `.motion(motion::SNAPPY)`。

`Palette::with_seed(seed)` 在 OKLCH 空间派生 accent / hover / pressed / 半透明 tint / focus ring，并根据相对亮度选择 on-accent 文字色；中性面与语义色保持不变。

## 11. 应用外壳

`AppBar` 提供全宽标题栏：leading 插槽、标题 / 副标题、右侧动作区，底部发丝线；高度与内边距来自组件常量，颜色来自 theme。

`Tooltip` 挂在任意 `Response` 上，复用 egui 的悬停延迟与定位，文本、快捷键提示和最大宽度由设计系统控制。

`Drawer` 是覆盖式侧栏：scrim 遮罩、按 `Motion::normal` 滑入、Esc / 遮罩 / 关闭按钮三种收起方式。它从 `Context` 渲染，调用方在 update 循环里传入 `&mut bool`，内容与 Dialog 一样是任意 `Ui`。

三个组件都不感知会话、项目或 Agent，只消费 theme 与调用方状态。

导航页签分三档：`Tabs` 用于常规页签，`PillTabs` 用于紧凑的工作区切换（可带图标与计数），`SectionTabs` 用于页面内分区（全宽基线 + 强调色下划线）。`CountBadge` 以覆盖方式挂在内容右上角，数字超过上限显示 `99+`，为零时默认隐藏。

## 12. Web 演示

`examples/web-demo` 使用 `wasm32-unknown-unknown` + `eframe`（glow/WebGL2）提供浏览器预览。它只依赖 `danmo-ui-core` 与 `danmo-ui-egui`，因此不引入 PDF、Office、tree-sitter 和文件系统依赖。字体使用按需裁剪的 Noto Sans SC 子集（OFL），避免浏览器端依赖系统字体。

该演示不改变 Native 桌面形态：桌面仍使用 eframe + wgpu，正常启动不加载 Chromium。分区与主题可通过查询参数深链接（`?section=themes&theme=tokyo-night`），`ThemePreset::id()` / `from_id()` 提供稳定标识。

## 13. Shell 组件

- `ToolCard`：工具名（mono）、状态点、状态标签、摘要、折叠预览与展开体；展开状态按 `id_salt` 存入 egui memory，支持 awaiting 与 trailing link。

`MessageBubble` / `Composer`：角色气泡与多行输入（`Cmd/Ctrl + Enter` 提交），为工作流示例提供骨架。

`Row` / `ColSpan`：24 栏栅格，支持 `sm/md/lg/xl` 断点（768 / 992 / 1200 / 1920），按可用宽度解析 span 并自动换行。

`PrefPane`：带标题与说明的偏好分组容器；`inspector_empty` / `inspector_stack` 补齐 Inspector 的空态与紧凑分组。

`Inspector`：右栏标题、副标题、可折叠 section（状态存入 egui memory），并提供 `inspector_kv` / `inspector_list` / `inspector_callout` 组合件。
- `PrefForm`：两列表单，label / description / control，`PrefFormState::dirty` 聚合变更。
- `CommandPalette`：模糊评分、分类、快捷键展示、↑↓ / Enter / Esc、点击背景关闭；打开时自动聚焦搜索框。

## 14. 可访问性与测试

- 所有可交互自定义组件调用 `Response::widget_info` 或 `accessible_name`，保证屏幕阅读器与 kittest 查询可用。
- kittest 渲染会检查未命名输入控件；CI 中运行的组件测试覆盖按钮、命令面板、主题切换、搜索。
- 预览测试标记为 `#[ignore]`，手动渲染 PNG 用于视觉评审，避免无 GPU 的 CI 失败。

## 15. 性能与回归

- `Table`、`TreeState::show_virtual` 与 `virtual_list` 都按固定行高（row pitch）只布局可见窗口；`virtual_list` 直接由滚动偏移计算可见行范围，内容高度用空白补齐，避免大列表的逐行测量。
- 滚动条由 theme 统一设置：浮动宽度、handle 最小长度、透明度与 `scrollbar_thumb` / `scrollbar_thumb_hover` 色板。
- `tests/a11y_golden.rs` 把每个 Gallery 分区的 AccessKit 树（role / label / value / selected）与 `tests/a11y/golden/*.json` 对拍，默认在 CI 运行；`UPDATE_A11Y_GOLDEN=1` 更新。
- `tests/kit_diff.rs` 渲染固定分区并与 `tests/kit/*.png` 做像素对拍（容差 8/255，差异上限 0.2%）；需要 GPU，标记为 `#[ignore]`，用 `UPDATE_KIT_SNAPSHOTS=1` 更新基线。

## 16. 主工作流示例

`examples/workflow-shell` 只组装设计系统，不接触网络或产品状态：

- `AppBar` + 会话侧栏 + 中央 Agent Stream + 右侧 Inspector + 底部 `Composer`
- Stream 混合系统消息、用户 `MessageBubble`、助手 Markdown 与 `ToolCard`
- 发送后创建流式助手消息，`MarkdownView::streaming(true)` 逐帧追加并绘制光标
- `Composer` 支持多行输入、`Cmd/Ctrl + Enter` 提交、附件入口与提交按钮状态
- Inspector 使用 `inspector_section` / `inspector_kv` / `inspector_list` / `inspector_callout`

它验证了「UI 层只依赖 DTO 与回调」的边界：真实产品把示例中的假数据替换为 `danmo-work` 的控制面数据即可。

## 17. 已知边界

- 代码 / Markdown 尚未实现字符级文本选择；PDF 已支持 glyph 级选区。
- 未做 Windows / Linux 中文 IME 真机矩阵，只保留设备测试入口。
- PDF 文本层尚未移植 `/ActualText` 替换、多栏 / 竖排 / 曲线文本的完整 flow 排序，以及 PdfCraft 的连字符/连字搜索细节；Word / Sheet / Slides 编辑尚未实现。
- 远程 Markdown 图片不加载；本地图片已支持。
- 抽屉未做焦点陷阱，键盘仍可 Tab 到遮罩后的控件。
- Mermaid 仅支持基础 flowchart；sequence / class / state 图仍回退为源码卡片。
- Web 演示只覆盖组件与主题，不包含文档 Surface、PDF、Office 与 tree-sitter。
- tree-sitter 是全量重解析 + 行级缓存，尚未使用增量 parse。