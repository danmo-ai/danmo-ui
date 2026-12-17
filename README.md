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
- Shell 组件：Inspector（kv / list / callout / empty / stack 组合件）、PrefForm / PrefPane（脏状态跟踪）、CommandPalette（模态焦点陷阱与关闭后焦点恢复）、MenuButton / MenuItem / 右键 `context_menu`
- 应用外壳：AppBar、Tooltip（支持朝上弹出，避开原生 WebView 遮挡）、Drawer（遮罩、滑入动画、Esc / 遮罩 / 关闭按钮、模态焦点陷阱与关闭后焦点恢复）、Dialog / Confirm（模态焦点陷阱与焦点恢复）、ToastHost
- 反馈组件：Badge、CountBadge、StatusDot、StatusChip（可悬停的进程状态胶囊，支持 tone / pulse / meta / chevron）、Notice、Progress、Spinner、Skeleton
- 导航页签：Tabs、PillTabs（图标 / 计数）、SectionTabs（分区页签，全宽下划线）、Segmented
- 文档 Surface：
  - Image：`ImageView` 默认适应窗口，支持 10%–800% 缩放、拖拽平移、双击切换适应 / 原始；`FrameView` 复用单个纹理承载连续直播帧，解码出错时保留上一帧
  - Markdown：标题、正文、列表、引用、表格（按分隔行对齐标记左 / 居中 / 右对齐）、脚注引用与定义、数学公式（行内与块级 TeX 转 Unicode 渲染）、安全内联 / 块级 HTML（常用标签样式、实体解码，脚本 / 样式块丢弃）、行内链接（http / https / mailto 悬停提示并点击新标签页打开）、代码块、任务列表、TOC、搜索高亮与上 / 下一个跳转、源码模式、本地图片；流式渲染（自动闭合未完成 fence + 光标）、代码块语法高亮与搜索命中高亮、diff fence、mermaid 基础 flowchart（含 subgraph 嵌套分组与边标签）/ sequence（含 autonumber 与激活条）/ class（含类注解）/ state / ER / pie / gantt / mindmap / timeline / journey / quadrant / gitGraph / sankey / block 图自动布局、跨块字符级选择（独立选区模型公开 `selection_state` 锚点 / 焦点与 `insertion_point` 光标，自绘选区高亮与 IP 光标；双击选词、三击选行、Shift+方向键扩展、⌘A / ⌘C / Esc）与选区查询 / 复制 / 清除 API、Workbench 选区复制 / 清除工具条（键盘 Tab / Enter / Space 可达）、查找当前匹配高亮定位；远程图片由 Host 注入 `ImageLoader`（LRU 纹理缓存、离线 / 失败占位与重试）
  - Code：行级虚拟化（变高换行也走同一套偏移）、行号、tree-sitter 语法着色、字符级选择（跨行）与行号栏整行选择、自动换行开关、画布顶部查找条（⌘F 打开、匹配物化 + n/m 计数 + Enter / Shift+Enter 与上下按钮跳转、编辑模式下支持替换当前 / 全部替换、Esc 关闭清除）、复制、二进制与读取失败的空态
  - Diff：统一 / 分栏视图、行号、统计、tree-sitter 语法着色、`DiffView::from_patch` 审阅 git patch；未修改段落按 20 行折叠（点击展开、双击全部、表头一键展开 / 折叠），替换行做词级高亮，`]` / `[` 跳变更、`j` / `k` 移行、Esc 清除、⌘C 复制行；搜索与 Code 共用 n/m 跳转
  - PDF：纯 Rust 渲染（hayro）、连续滚动、页码输入跳转与复制全部文本、缩放 / 适合宽度 / 适合页面 / 原始大小、页面 90° 旋转（同步缩略图 / 选区 / 链接坐标）、缩略图与文档大纲（解析 `/Outlines` 嵌套书签及显式 / 命名目标页码，侧栏缩略图 / 大纲切换、点击跳页）、文本层搜索（逐命中导航与当前命中强化高亮）、单页 / 跨页几何选区（双击选词、Shift 点击扩展）、选区复制与命中高亮；页面链接批注渲染为可聚焦 Link 区域（悬停高亮、URI 仅 http / https / mailto 点击 / Enter / Space 新标签页打开，内部 `/Dest` / `GoTo` 跳转到目标页）；文本层支持 `/ActualText` 替换、竖排书写方向分行排序、大角度弧线 / 路径文字片段合并为单条 flow line 排序与多栏 / 页眉页脚阅读顺序，搜索归一化连字与行尾连字符
  - Word：BetterOffice 排版与分页栅格化，逐页滚动预览、缩放、文本统计与复制；点选段落即可编辑文字，工具栏可套用正文 / 标题 1-3、加粗 / 倾斜 / 下划线 / 删除线 / 字体与字号 / 文字颜色、在上方或下方插入段落、删除段落、插入 2×2 / 3×3 / 4×4 表格（写回模型后重新排版）；功能区「历史」与 ⌘Z / ⇧⌘Z 撤销 / 恢复最近编辑（最多 64 步文档快照）；「段落」组提供行距（单倍 / 1.15 / 1.5 / 双倍）、段间距（含与下段同页 / 段中不分页 / 孤行控制）、缩进增减与首行 / 悬挂 / 右缩进预设 / 清除、自定义制表位（左 / 点线 / 居中 / 右对齐预设与清除）以及段前分页；「段落操作」支持上移 / 下移正文段落、项目符号 / 编号列表（9 级嵌套、增加 / 降低列表级别）与取消列表，并可切换从右到左排版 / 恢复从左到右；「插入」组提供超链接条，可在选中段落后插入链接段落；「图片」按钮在宿主提供图片选择器时把图片按比例插入为内联图片段落（引擎保存时自动写入媒体与关系）；「段落操作」菜单可插入脚注 / 尾注并打开注释编辑条（列出已有注释，支持编辑与删除）；「页面」组「页面设置」菜单支持纵向 / 横向、窄 / 常规 / 宽边距与 A3 / A4 / A5 / Letter / Legal 纸张尺寸；「页眉页脚」菜单可编辑默认页眉 / 页脚、首页不同的页眉 / 页脚与奇偶页不同的偶数页页眉 / 页脚，并可关闭首页不同 / 奇偶页不同（引擎写入页眉页脚部件、section 引用、`titlePg` 与 `evenAndOddHeaders`）；「水印」菜单可写入 / 移除对角半透明文字水印；「分栏」菜单支持单栏 / 两栏 / 三栏 / 四栏等宽分栏、18 / 36 / 54 pt 栏间距预设与栏间分隔线切换；「段落样式」菜单在正文 / 标题 1–3 之外动态列出文档自有段落样式（如文档标题 / 副标题 / 引用）；字体组「字体与字号」含字体族、字符间距与字号预设，并新增「高亮颜色」「上下标」菜单（上下标菜单同时提供小型大写字母 / 全部大写 / 正常大小写与隐藏 / 显示文字）；段落组新增「段落底纹」「段落边框」菜单；「段落操作」支持两端对齐 / 分散对齐与从右到左；「表格样式」支持单元格所有 / 下 / 清除边框；「页面」组「页面边框」菜单支持细 / 粗 / 无边框；「页码」菜单可在页脚插入数字页码 / 页码与总页数 / 中文「第 X 页 / 共 Y 页」或移除，并可设置页码格式（阿拉伯数字 / 小写或大写罗马数字 / 小写或大写字母）与从第 1 页重新编号 / 清除起始页码；「页面设置」菜单支持页面顶端 / 垂直居中 / 底端 / 两端对齐；「表格样式」菜单支持单元格底纹、所有 / 外 / 无边框、单元格垂直对齐与重复表头行；「表格布局」菜单设置行高（24 / 36 pt、固定 36 pt、自动）、禁止 / 允许跨页断行、单元格内边距（窄 / 常规 / 宽 / 清除）、单元格文字方向（横排 / 顺逆时针竖排）与表格水平对齐 / 自动或固定布局；选中表格单元格段落时「表格行列」菜单支持插入 / 删除当前行列、删除当前表格、向右 / 向下合并单元格与拆分单元格、当前列加宽 / 缩窄 24 pt 与平均分布列宽；段落编辑器内选中文字后，字体 / 颜色菜单按 run 级选区拆分并应用格式（`WordDocument::format_range`）；顶部「批注与修订」可打开审阅侧栏，列出 BetterOffice 编辑会话解析的批注与待处理修订，可为选中段落输入内容、添加批注（写回 DOCX 模型），并可标记已解决 / 重新打开、编辑正文、回复或删除批注，并可对修订逐条执行接受 / 拒绝（`resolve_revision`）；工具栏提供文档内搜索与替换（命中计数、上 / 下一个命中跳转、选中段落并滚动到所在页；「替换」打开替换条支持替换当前 / 全部替换）与「标题大纲」菜单按级别列出标题并点击跳转
  - Sheet：BetterOffice 打开并重算公式，单元格几何（列宽 / 行高 / 合并）来自引擎；拖选区域、整行 / 整列选择，支持合并 / 取消合并、插入 / 删除行列、边框预设（全部 / 外框 / 内部 / 无）；行号与列标固定在滚动区域边缘，支持冻结行列；「行高 / 列宽」菜单设置预设尺寸、重置或「自动调整列宽」（`autofit_columns` 按最长显示文本估算）；区域复制 / 粘贴走 TSV，Delete 清空选区；「填充」菜单把选区首行向下 / 首列向右平铺并翻译相对公式；顶部「格式刷」菜单可复制选区完整格式并平铺应用到目标选区、清除格式剪贴板或清除选区格式；「排序」菜单按活动列升序 / 降序重排选区行（保留样式并翻译随行公式）；功能区支持数字格式（自动 / 文本 / 数字 / 百分比 / 科学 / 货币 / 日期 / 时间 / 小数位）与字体加粗 / 倾斜 / 删除线 / 字号 / 文字颜色 / 填充 / 水平 / 垂直对齐 / 自动换行 / 边框，网格按缓存样式绘制文字颜色 / 字号 / 斜体 / 删除线 / 填充与对齐；顶部「查找」/ ⌘F 打开跨工作表查找条（默认大小写不敏感，可切换「区分大小写」、n/m 计数、上一个 / 下一个跳转并高亮命中格，支持替换当前 / 全部替换文本单元格并跳过公式）；「工作表」菜单支持新建 / 重命名 / 左移 / 右移 / 删除工作表与「命名区域」编辑条（输入名称将选区定义为命名区域、列出已有名称并删除）；「插入或删除行列」菜单可启用 / 取消自动筛选，筛选首行单元格显示下拉指示；功能区「编辑」组「超链接」开关打开链接条（可选链接文字 / 链接地址 / 插入 / 移除），链接单元格以强调色下划线绘制并支持 ⌘ 点击打开；「条件格式」开关打开条件条（大于 / 小于 / 等于 / 介于等操作符、条件值、颜色预设、应用 / 清除规则），列出当前规则与区域并支持逐条删除，命中单元格按最高优先级规则渲染色与加粗；双击（或再次点击）单元格就地编辑，公式栏可编辑，撤销 / 重做，脏状态与 `save_bytes`
  - Slides：BetterOffice 解析与逐页栅格化，缩略图与阅读画布；功能区含选择 / 文本框 / 矩形 / 椭圆 / 圆角矩形 / 线条，拖拽即可画图形，另有加粗 / 斜体 / 下划线 / 删除线 / 字号预设与增减 / 文字颜色 / 上标 - 下标 / 对齐、撤销 / 重做与删除图形；选中形状后有 8 个手柄可拖动移动 / 缩放，方向键微移；功能区「幻灯片」组提供新建 / 复制 / 删除幻灯片与「幻灯片设置」菜单（列出 deck 内版式并自动匹配占位符切换，也可设置主题色纯色背景或恢复默认）；双击文本框编辑文字（编辑器内可对选中片段加粗 / 倾斜 / 下划线 / 删除线 / 文字颜色，未选中则作用于整段；多段文本编辑保留各段原 run 样式、项目符号与对齐）；功能区「文本」组提供「项目符号」开关；复制 / 粘贴图形会保留填充、描边与文本框文字；工具栏可插入图片（宿主通过 `with_image_picker` 提供字节）；「演讲者备注」打开底部备注面板并可经引擎 `set_slide_notes` 保存；「批注」打开右侧批注面板，列出当前页批注（作者 / 正文 / 已解决状态），并可将主批注标记已解决 / 重新打开 / 回复（内联输入回复，回复归组显示）/ 删除；「边框颜色 / 边框粗细」菜单支持无边框、主题 / 强调 / 危险色描边及 1 / 2 磅线宽；「对齐幻灯片」菜单将选中形状左 / 水平居中 / 右 / 顶 / 垂直居中 / 底对齐到页面（`align_shape`）；「排列」菜单支持置于顶层 / 底层与上移一层 / 下移一层，并附带当前形状的调整预设（圆角 / 五角星 / 箭头 / 三角形 / 燕尾）；拖动缩略图可调整顺序（`move_slide`）；功能区「表格」组「表格行列」菜单对选中的表格在当前单元格上方 / 下方插入行、左侧 / 右侧插入列、按原列宽复制插入左侧 / 右侧同宽列或删除行列（至少保留一行一列），双击表格单元格可直接编辑文字；顶部「搜索幻灯片」按钮打开搜索框跨页搜索形状文本（n/m 计数、上一个 / 下一个命中并选中形状），搜索区「替换」开关展开替换为输入与替换 / 全部替换（跨页保留段落对齐、项目符号与 run 样式）
  - 编辑入口：三个 Surface 都走 BetterOffice 的编辑会话（Yrs / change set），不经过 MCP 或 Agent；宿主决定何时写回
  - 工具栏：三个 Surface 共用 `danmo_ui_egui::ribbon` 分组功能区（图标按钮 + 居中的分组标题 + 组间分隔线，按钮行统一高度），分组取自 BetterOffice 原生工具栏（历史记录 / 幻灯片 / 工具 / 字体 / 文本格式 / 形状格式 / 数字格式 / 颜色 / 对齐 / 插入）；未接入的项按原生位置保留并禁用
  - 常用快捷键：三个 Surface 统一 ⌘Z / ⇧⌘Z（撤销 / 恢复，Word 走快照历史）、⌘C / ⌘V（复制 / 粘贴，表格为单元格文本，幻灯片为图形）、Delete 清除（表格清空单元格、幻灯片删除图形）；幻灯片另有 ⌘D 复制当前页、⌘B / ⌘I（文档加粗 / 倾斜）
  - Office 引擎：DOCX / XLSX / PPTX 的解析、布局、公式计算与栅格化统一交给 [BetterOffice](https://betteroffice.dev)（Apache-2.0，纯 Rust），UI 只负责交互与呈现
- 无头 Office 封装：`danmo-office` 提供统一打开 / 读取 / 保存、段落索引、单元格区域、幻灯片形状大纲、PDF 文本与搜索、按页 PNG 导出、CSV ↔ 工作簿转换，供宿主封装内置工具，见 [docs/office.md](docs/office.md)
- 数据保护门：`SavePolicy`（Editable / SaveCopyOnly / ReadOnly）与 Effective Capabilities
- 中文优先：Inter 440 / 530 / 600 + 系统 CJK 字体回退、符号字体回退、单色 Noto Emoji 子集、中文 IME 使用 egui 原生输入
- Markdown 图片：Host `ImageLoader` + 有界 LRU 纹理/失败缓存、按失败类型占位与重试；Mermaid 支持 flowchart（`subgraph` 嵌套分组、边标签、`click` 外链与 `classDef` / `style` / `linkStyle` 样式）、sequenceDiagram、classDiagram、stateDiagram、erDiagram、pie、gantt、mindmap、timeline、journey、quadrantChart、gitGraph、sankey-beta、block-beta、requirementDiagram、xychart-beta（柱状 / 折线坐标图）、kanban（看板列 / 卡片）、packet-beta（位区间报文字段）与 architecture-beta（分组架构 / 服务连线），除 xychart-beta 外其余图类型支持 `click <id> "url"` / `href "url"` 外链（仅 http / https / mailto，可聚焦 Link 角色 + Enter / Space 打开）与 `classDef` / `class` / `style` 节点样式（mindmap 另支持 `:::class`；非法样式 / 未知目标 / 重复点击回退源码卡片）；Markdown / PDF / Word / Sheet / Slides 表面（含 Mermaid 图、工具栏与选区）均随设计主题切换重绘
- 键盘与可访问性：可交互组件提供可访问名称；Tabs / PillTabs / SectionTabs / Segmented 方向键 + Home / End 漫游焦点，Select 键盘打开 / 选择 / Esc 归还焦点，SplitPane 分割条方向键 / Shift+方向键 / Home / End 调整，Tree / Table 键盘行导航与排序，ImageView 键盘缩放平移，图表提供可访问摘要；组件级 kittest 交互测试、键盘测试与 a11y golden
- 预览与视觉回归：kittest 渲染 PNG（手动执行）与 kit-diff 像素快照

当前 UI / Surface 层已收口。以下内容不在本仓库当前范围内或依赖外部条件：

- 受 BetterOffice 当前能力限制的 Office 操作（如 Sheet 行列隐藏 / 移动、实际筛选执行、图表创建与部分复杂形状操作）
- LSP、多光标编辑与完整源码双向编辑（CodeView 提供单缓冲区原文编辑与保存，含多行 Tab / Shift+Tab 缩进、Enter 自动缩进、⌘/ 行注释、Alt+↑/↓ 移动行、⌘D 复制行、⌘⇧K 删除行、⌘G 跳转到行、括号引号自动配对、配对括号高亮、查找区分大小写 / 全词匹配与撤销）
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
| `danmo-markdown` | Markdown 阅读 / 源码模式 / TOC / 搜索 / Mermaid 基础 flowchart + sequence + class + state + ER + pie + gantt + mindmap + timeline + journey + quadrant + gitGraph + sankey + block 图 |
| `danmo-code-view` | 虚拟化代码查看 / 原文编辑、tree-sitter 语法着色、统一 / 分栏 Diff |
| `danmo-pdf` | 纯 Rust PDF 渲染、缩略图、缩放、文本层搜索与几何选区 |
| `danmo-webview` | 嵌入式 wry 子 WebView（地址栏、站点图标、前进后退刷新、外部链接 / 下载策略、失败页重试与系统浏览器打开、元素批注），由 egui `EmbeddedView` 矩形驱动 |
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
- 工具栏「页面缩放」菜单支持放大 / 缩小 / 重置；页面内查找支持「Aa」区分大小写开关；「浏览器操作」菜单支持打印页面（`WebViewPanel::zoom` / `set_zoom`，50%–300%），经 wry `zoom` 同步到页面；「页面内查找」/ ⌘F 打开查找条，正文文本节点大小写不敏感高亮并显示 n/m 命中，支持上一个 / 下一个与关闭恢复 DOM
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
