# Changelog

## Unreleased

- 新增 `danmo-office` 无头封装层：Word / Sheet / Slides / PDF 统一打开、info、纯文本、保存与按页 PNG 渲染导出；结构化读取（段落索引表、单元格区域、幻灯片形状大纲、PDF 文本与搜索）；CSV 读写、工作表整表 / 区域导出 CSV（表格理解走 CSV，不做渲染）、CSV / 行数据新建工作簿（公式重算、类型推断）；编辑复用 surface 引擎方法并 re-export 格式类型。PDF 只读、表格无无头渲染、Word / Slides 暂无从零创建，均如实拒绝
- Word 新增 `paragraph_entries`（段落索引 + 样式 + 标题级别）；Slides 新增 `shape_summaries`（形状 id / geometry / rect / story）；Sheet 新增 `used_cell_addresses` 与 `set_number_format_range`

- 设计规范：新增 `docs/design-system.md`，以 Rust 参考实现为唯一视觉基准，统一颜色、排版、间距、圆角、surface / elevation、动效、焦点、CJK 与组件准入规则
- 字体：新增 `Inter-530.ttf` 与 `MEDIUM_FAMILY`，排版统一为 Inter 440 / 530 / 600；`Caption` 11/16/530、`Nav` 13/20/530、`Body` 13/20/440、`Prose` 14/22.4/440、`Title` 17/24/600、`Mono` 14/21/440
- 组件：Button / Select / Field / TextInput / TextArea / InlineInput / Checkbox / Radio / Switch / Menu / ContextMenu / Dialog / Tooltip / Toast / Tabs / Badge / Keycap / Avatar / DiffChanges / ProgressCircle / TextShimmer 按 rune 规范重写或校正
- 选择器与菜单：Select 弹层圆角 8、4 inset、行 28 / 间距 2；Menu 表面圆角 6、行 28 / 4 圆角 / 左 12 右 6、勾选/radio/分组；新增右键 `context_menu`
- Dialog：480 / 680 / 880 预设、圆角 12、16 内边距、15/530 标题；Toast：右下角 5s、最多 3 条、标题/描述/动作、悬停暂停
- Tabs / PillTabs / SectionTabs 统一 32 高与 13/440 + 选中 13/530；List / Table 行高 28；Loader 900ms / 20% 轨道
- 滚动条：Native 改为 4px 静止 / 6px 悬停、8px gutter、24px 最小长度；danmo-work native 同步去掉 6/6 覆盖
- 边界：移除 `Composer`、`ToolCard`、`ComposerResult` / `ToolStatus` 等 Agent 工作流原语及测试、画廊示例与导出；这些归 `danmo-work`
- 文档：更新 README、architecture、roadmap、AGENTS、THIRD_PARTY_NOTICES 与 a11y golden / kit 快照

## 0.17.0 — 2026-12-10

- 主题系统替换为 桌面端 的 JSON token 主题：内置 `theme.json`（默认主题）与 47 套 `themes.json` 主题，token 支持 palette 引用（`grey-1100`、`alpha-light-6`）与 `#rrggbbaa`，`Theme::named(id, mode)` 解析为 `Palette` 与圆角度量
- 内置主题按实际配色更名：id 与显示名改为配色描述（如 `oc-2` → `graphite-blue` / 「石墨蓝」，`nord` → `fog-teal` / 「雾灰青」），选择器不再出现产品或编辑器品牌名；上游 id 保留为 `ThemeInfo::source_id`
- 移除 `ThemePreset`、5 套手写 palette 与 `with_seed`；新增 `all_themes`、`theme_info`、`ThemeInfo::swatch`（五段预览）与 `Theme::token`；示例命令、选择器与 URL 深链接改用主题 id + `mode`
- 版本对齐：workspace 升到 0.17.0；CI 工具链改 1.100.1，Linux 安装 webkit2gtk / gtk / soup 开发包
- Sheet：矩形选区（拖选、Shift 由锚点扩展）、合并 / 取消合并、插入 / 删除行列（`apply_ops`），区域复制 / TSV 粘贴 / Delete 清空（`edit_cells`，一步撤销）
- Sheet 工具栏反映选区状态：加粗 / 斜体 / 对齐 / 数字格式从 `selection_formatting` 读取，不再用本地布尔
- Sheet 冻结窗格：`SetFreezePane` 菜单（冻结到当前单元格 / 取消冻结），冻结行列在滚动时固定绘制并带分隔线
- Slides run 级文字格式：编辑器内按选区调用 `format_text`（UTF-16 偏移），未选中时作用于整段；文字未改动时提交不再重写段落，避免丢失 run 样式
- Sheet：行号 / 列标改为 sticky 表头（滚动时固定在视口边缘，不随内容滚走）
- Slides：缩略图拖拽排序（`move_slide`），可撤销；单测验证顺序交换
- Sheet：边框预设（所有 / 外边框 / 内部 / 无边框，`BorderPatch`）走 `patch_range_style`；隐藏行列（0 宽高）不再绘制表头与文字
- Word 段落级编辑：`set_paragraph_style`（正文 / 标题 1-3）、`insert_paragraph`（前后）、`delete_paragraph`（至少保留一段），写回模型后保存并重新排版；新增持久化单测
- Workbench 新增「BetterOffice（WebView）」Surface：文档树 / 命令面板可打开嵌入式网页，`output_hook` 驱动 `WebViewPanel::sync`；新增 `preview_webview` 截图
- Slides 插入图片：`Presentation::add_picture` + `SlidesView::with_image_picker`（宿主提供字节与 MIME），按 40% 画布等比缩放居中；Workbench 用示例 PNG 接入
- 功能区排版：分组标题居中、按钮行统一 28px 高度、分隔线只在分组之间（不再有尾部分隔线）、短标题避免换行；Word 标题栏改为「可编辑」
- 新增 `danmo-webview`：基于 wry 的嵌入式子 WebView，用 egui 0.38 的 `EmbeddedView` 占位、宿主的 `output_hook` 同步 `set_bounds` / `set_visible`；自带地址栏、后退 / 前进 / 刷新与 `normalize_address`
- 新增 `examples/webview-demo`：原生 eframe 窗口内嵌 wry WebView 的最小示例（`cargo run -p webview-demo`）
- WebView 交互：wry page-load 回调同步地址栏与历史；egui 弹层打开时自动隐藏子视图（`sync(window, ctx, output)`）；地址栏回车 / 「打开」跳转
- 平台说明：WebView 仅原生构建；Linux 需要系统 webkit2gtk 开发包，wasm 演示不受影响

## 0.16.0 — 2026-12-09

- Diff 折叠：统一 / 分栏视图把未修改段落收进分隔条（20 行一步、点击向上/向下展开、双击全部、`set_all_folded`），表头提供「展开全部 / 折叠未修改行」切换，复用 eframe 视口虚拟化
- Diff 词级高亮：Replace 行对用 `TextDiff::from_words` 取首个到末个变更词的连续区间，超过 1000 UTF-16 单元则放弃；统一/分栏两侧分别着色
- Diff 交互：`]` / `[` 跳下一处/上一处变更，`j` / `k` 移行，Esc 清除选择，⌘C 复制选中行；行可点选/拖选
- Code 搜索：匹配在 `set_search` 时物化（line, start, end），提供 `active_match` / `next_match` / `prev_match` / `clear_search`，当前命中反色显示；Workbench 搜索框显示 n/m 并支持 Enter / Shift+Enter / Esc
- Code 打开失败与二进制：`from_path` 不再抛 `io::Result`，改为持有 `LoadState`；二进制文件（NUL 或大量控制字节）显示大小与「不支持文本预览」
- `line_job` 改用 `Overlays`（搜索 / 当前命中 / 词级强调），diff 与 code 共用一套着色
- Diff 搜索：`set_search` 按模式物化命中（统一取行文本、分栏分别取左右），`active_match` / `next_match` / `prev_match`，命中所在折叠段会自动展开；Workbench 的搜索框与 n/m 跳转覆盖 Diff
- Code 字符级选择：点击 / 拖拽按 galley 光标定位到字符，跨行选择按字符区间高亮，⌘C 复制选中片段（`text_selection()`）
- Code 行号栏选择：在行号区点击 / 拖拽选整行（与字符选择互斥），Shift + 点击扩展
- Code 自动换行：`wrap(true)` / `set_wrap`，按视口宽度测量每行高度并做变高虚拟化；Workbench 代码视图增加「自动换行」开关
- Slides 形状变换：选中后显示 8 个手柄，拖动移动 / 缩放（`move_shape` / `resize_shape`，EMU 换算），方向键微移 1px（Shift 10px）

## 0.15.0 — 2026-12-09

- Office 引擎替换：Word / Sheet / Slides 的解析、布局、公式计算与栅格化改由 [BetterOffice](https://betteroffice.dev)（Apache-2.0，纯 Rust）承担；删除自研 `danmo-ooxml` 解析层
- Word：分页栅格化预览（BetterOffice 排版），逐页滚动、缩放、页数 / 段落 / 表格统计、全文复制
- Word 分页：改为直接驱动 `docx-edit` / `docx-layout` / `docx-raster`，打开时只排版一次并保留 display list，页数 / 页尺寸直接可得，逐页栅格化不再重排版（移植自 BetterOffice native viewer 与参考实现的 `office-preview`，Apache-2.0）
- Sheet：`open_recalculated` 重算公式，`export_structured` 的稀疏单元格与格式化文本喂给虚拟网格，公式栏与复制沿用引擎显示文本
- Slides：`snapshot()` 提取文本，`render_png` 栅格化缩略图与画布
- 工具链：Rust 1.100.1（`betteroffice-xlsx-render` 需要 1.100 稳定的整数位运算 API）；`rust-version` 同步为 1.100
- 示例资产：`sample.pptx` 的占位符补齐 `a:xfrm` 几何，幻灯片渲染不再是零尺寸文本
- 文档：README / architecture / roadmap / THIRD_PARTY_NOTICES 更新引擎归属与依赖方向
- 引用参考实现 `office-preview` 的 xlsx / pptx 做法：Sheet 改用引擎几何（`cell_rect`、内容尺寸、合并）与二分命中，Slides 用 `hit_test` 定位形状
- 编辑（原生引擎，非 MCP / Agent）：Word 段落就地编辑（`replace_paragraph_text_at` + 重排版）、Sheet 单元格与公式栏编辑（`edit_cell`、撤销 / 重做、脏状态、`save_bytes`）、Slides 形状文字编辑（`set_story_paragraphs`）
- `SavePolicy` 默认对 Word / Sheet / Slides 改为 `Editable`，能力声明同步；写回仍由宿主显式调用 `save_bytes`
- Workbench：文档列表与状态徽标改为「本地编辑」，Sheet 增加撤销 / 重做与公式栏
- Slides 工具栏改为分组功能区（插入 / 文字 / 编辑，分组标题 + 图标按钮），插入支持文本框、矩形、椭圆、圆角矩形、线条（拖拽绘制），文字支持加粗 / 斜体 / 下划线 / 对齐
- `danmo-ui-core` 新增图标：Pointer、TextBox、Square、Circle、RoundedSquare、DiagonalLine、Undo、Redo、Bold、Italic、Underline、AlignLeft / Center / Right
- Sheet 的撤销 / 重做 / 复制改为图标按钮，与功能区样式一致
- 三个 Surface 统一为 BetterOffice 原生分组功能区：`danmo_ui_egui::ribbon`（`ribbon_group` / `ribbon_toggle` / `ribbon_action`、`MenuButton::icon_only`）
- Sheet 功能区：历史记录、数字格式（自动 / 数字 / 百分比 / 货币 / 日期）、字体（加粗 / 斜体，`patch_range_style`）、填充颜色、对齐（`horizontal_alignment`）、复制
- Word 功能区：历史记录、字体（加粗 / 倾斜，模型写回后重排版）、文本格式（左 / 中 / 右对齐）、插入（图片 / 表格按原生位置禁用）
- 常用编辑操作与快捷键：⌘Z / ⇧⌘Z、⌘C / ⌘V、Delete、⌘D（复制幻灯片）、⌘B / ⌘I（文档）；表格支持清空单元格与剪贴板文本读写，幻灯片支持复制 / 粘贴图形（形状菜单内）与复制幻灯片
- Slides 功能区补全：新建 / 删除幻灯片、形状图集（矩形 / 圆角矩形 / 椭圆 / 三角形 / 菱形 / 五角星 / 右箭头 / 燕尾形）、字号增减、填充与边框颜色、排列（置于顶层 / 底层）

## 0.14.0 — 2026-12-08

- 边界收紧：`MessageBubble`、`Composer`、`ToolCard` 从 danmo-ui 移至 `danmo-work/native`（Agent 工作流原语，不属于跨产品共享组件）
- Gallery 移除「工作流」分区与 ToolCard 演示，a11y golden / kit-diff 基线和 Web 演示同步清理
- danmo-ui 保持纯共享层；产品页面组合只存在于 danmo-work

## 0.13.0 — 2026-12-08

- 调整仓库边界：`examples/workflow-shell` 移至 `danmo-work/native`，danmo-ui 只保留跨产品共享的组件与通用示例
- 保留 `MessageBubble` / `Composer` / `ToolCard` 作为可复用原语；产品页面组合不再放在本仓库
- README / architecture / roadmap 同步说明 danmo-work 与 danmo-ui 的职责边界

## 0.12.0 — 2026-12-08

- 新增 `Row` / `ColSpan` 响应式 24 栏栅格（sm 768 / md 992 / lg 1200 / xl 1920 断点，自动换行）
- 新增 `PrefPane` 偏好分组容器，以及 `inspector_empty` / `inspector_stack`
- Gallery 布局页与应用外壳页、Web 演示同步展示栅格与 PrefPane
- 新增交互测试覆盖栅格列与 PrefPane 渲染

## 0.11.0 — 2026-12-08

- Markdown Mermaid：解析 `flowchart LR|TD` / `graph` 的节点与 `-->` 边，自动布局节点与箭头；不支持的语法回退为源码卡片
- Markdown find：当前命中强调、`search_next` / `search_prev` 滚动到命中，Workbench 工具栏增加上/下一个按钮
- 远程图片：新增 `ImageLoader`（Host 注入），加载成功缓存纹理、失败缓存并显示说明；本地图片行为不变
- Workbench 示例展示 Mermaid + Diff fence，新增远程图片测试
- 测试：118 passed

## 0.10.0 — 2026-12-08

- 新增 `MessageBubble`（用户 / 助手 / 系统角色）与 `Composer`（多行输入、Cmd/Ctrl+Enter、提交态）
- 新增 Inspector 组合件：`inspector_kv`、`inspector_list`、`inspector_callout`
- 新增 `examples/workflow-shell`：会话侧栏、Agent Stream、ToolCard、流式 Markdown、Composer、Inspector 的主工作流示例
- 发送消息后逐帧流式追加助手回复，演示流式渲染与自动滚动
- 交互测试覆盖发送 / 流式结束、检查器切换、命令面板与可访问名称

## 0.9.0 — 2026-12-08

- Markdown：`streaming` 渲染（自动闭合未完成 fence、末尾光标）、跨标签选择、diff / patch 行着色 fence、mermaid 占位卡片与源码
- 新增 `Table`（固定行高虚拟化、表头、斑马纹、行选中）
- `TreeState::show_virtual`：按可见窗口渲染大型树
- `virtual_list` 改为 row_pitch 偏移计算，避免逐行测量
- 滚动条样式系统：浮动宽度、handle 长度 / 透明度、token 色板
- 新增 `RangeSlider`、`ColorPicker`、`DateTimeField`（日历弹层与校验）
- 新增 a11y golden（11 个分区）与 kit-diff 像素对拍（4 个基线）
- Gallery / Web 演示同步新增控件、表格与虚拟树

## 0.8.0 — 2026-12-08

- 新增 `ToolCard`（danmo-shell-egui）：工具名、状态点 / 标签、摘要、折叠预览、awaiting、trailing link 与展开体；展开状态按 id 记忆
- 新增 `Skeleton` 加载占位（脉冲；Reduce Motion 时静止）
- 新增 `motion` 弹簧预设 `SNAPPY` / `SMOOTH` / `GENTLE` / `BOUNCY` 与 `SpringSpec` / `SpringState`；`Drawer` 支持 `.motion(...)`，支持 `set_reduce_motion` / `DANMO_REDUCE_MOTION`
- 新增 OKLCH `Palette::with_seed` / `Theme::with_seed`，从种子色派生 accent 家族与 on-accent 文字色
- Gallery 新增「工作流」分区；Web 演示同步展示 ToolCard、Skeleton 与弹簧抽屉
- 测试覆盖 ToolCard 展开 / 收起、弹簧收敛与 Reduce Motion、OKLCH 往返与种子色派生

## 0.7.0 — 2026-12-08

- 新增 `PillTabs`（紧凑药丸页签，支持图标 / 计数）与 `SectionTabs`（全宽分区页签）
- 新增 `CountBadge`：数字角标，超过上限显示 `99+`，为零默认隐藏
- 新增 `Stack` 布局原语（行 / 列、gap、换行），收敛页面里的 `item_spacing`
- Gallery「导航」「数据展示」「应用外壳」与 Web 演示同步展示新组件
- 交互测试覆盖 PillTabs / SectionTabs 选择与 CountBadge 上限 / 零值行为

## 0.6.0 — 2026-12-08

- 新增应用外壳组件：`AppBar`（标题 / 副标题 / leading / actions）、`Tooltip`（主题化文本与快捷键提示）、`Drawer`（scrim、滑入动画、Esc / 遮罩 / 关闭按钮）
- Gallery 新增「应用外壳」分区；Web 演示新增 `chrome` 分区与 `?drawer=left|right` 深链接
- 交互测试覆盖 Tooltip 悬停、抽屉打开与 Esc / 关闭按钮收起

## 0.5.0 — 2026-12-08

- 新增 `examples/web-demo`：wasm32 + eframe glow 的浏览器组件演示
- 内置 Noto Sans SC 按需字体子集（OFL），解决浏览器端 CJK 字体
- 增加 wasm 编译检查与 Trunk 配置
- Web 演示支持 5 套主题与主要组件，不包含 PDF / Office / tree-sitter
- `ThemePreset` 增加稳定 `id()` / `from_id()`，Web 演示支持 `?section=…&theme=…` 深链接
- `ToastHost` 最多同时显示 4 条，并合并短时间内的重复提示

## 0.4.0 — 2026-12-08

- 参考 dq-ui 增加 5 套主题预设：Mac 深色、Mac 浅色、Nord、Tokyo Night、Minimal 浅色
- 新增 Slider、InputNumber、RadioGroup、CheckboxGroup、Collapse、MenuButton/MenuItem、ActionCard、ToastHost
- Gallery 增加主题预设卡片、主题切换、数值 / 单选 / 复选、折叠面板、菜单、ActionCard 展示
- Workbench 顶部主题菜单与命令面板主题切换
- 修复命令面板打开后搜索框自动聚焦

## 0.3.0 — 2026-12-08

- PDF 文本层改为 hayro Device 采集 glyph（rect / quad / 方向），移除 `pdf-extract`
- 支持 PDF 几何选区、选区复制、搜索命中高亮与 Cmd+C
- 文本层参考并移植自 PdfCraft `pdfcraft-render`（MIT OR Apache-2.0），新增第三方声明
- 新增 PDF 选区 / 搜索预览与文本层测试

## 0.2.0 — 2026-12-08

- 新增 `danmo-pdf`：hayro 纯 Rust 渲染、连续滚动、缩放 / 适应宽度、缩略图、页级搜索与复制
- 新增 `danmo-ooxml`、`danmo-word`、`danmo-sheet`、`danmo-slides` 只读 Surface
- Markdown 支持本地图片解码与纹理缓存
- 代码与 Diff 接入 tree-sitter（Rust / Go / TypeScript / Python / JSON），保留单行 tokenizer 回退
- Workbench 接入 PDF / Word / Sheet / Slides 示例与能力 / 策略检查器
- 新增文档示例资产与 PDF / Office 视觉预览

## 0.1.0 — 2026-12-07

首个 UI 层切片。

- 设计令牌与深色 / 浅色主题，系统 CJK 与符号字体回退
- egui 基础组件、布局、虚拟列表、树、可拖拽分栏
- Inspector、PrefForm、CommandPalette
- Markdown（TOC / 搜索 / 源码模式 / 代码块 / 表格）
- 代码视图（虚拟化、行号、语法着色、行选择、搜索）
- 统一 / 分栏 Diff 与变更统计
- 文档宿主协议、能力声明与 `SavePolicy` 数据保护门
- 组件画廊与文档 Workbench 示例
- kittest 可访问性、交互测试与 PNG 预览
