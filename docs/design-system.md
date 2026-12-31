# Danmo UI 设计规范

> 本文件是 Danmo UI 的规范性设计文档。组件的颜色、字体、尺寸、间距、圆角、状态和表面层级以这里为准；代码与文档冲突时，先修代码或先改这里，不允许两边各说一套。

## 1. 范围

Danmo UI 是 Danmo 桌面产品的 **Native 设计系统与文档 Surface**：

- **本仓库负责**：通用设计令牌、通用控件、Shell 基础件（Inspector / Prefs / CommandPalette）、Markdown / Code / Diff / PDF / Word / Sheet / Slides 文档表面。
- **不在本仓库**：Composer、ToolCard、MessageBubble、会话时间线、模型选择、Terminal、审批 dock、产品 FileTree，以及任何带会话 / 项目 / Agent / 数据库语义的页面组合。这些属于 **danmo-work**。
- 基础组件不允许感知产品概念；产品页面只通过组合通用组件和文档 Surface 实现。

视觉方向对齐 **macOS 27 的结构与层级**，表面保持不透明；字号和控件高度沿用本项目最初的 Rust 参考实现。来源与取舍见 `docs/design-research.md`，许可与归属见 `THIRD_PARTY_NOTICES.md`。不直接对照 Web 版。

## 2. 设计原则

1. **内容优先**：界面用留白、层级和字重建立结构，不靠装饰、渐变和花哨动效。工作面保持稳定，chrome 不靠悬停才出现。
2. **一个表面系统**：所有浮层都来自同一套不透明 surface / ring / elevation，不在局部另画一套。
3. **状态克制**：悬停和按下用半透明 overlay；选中用 accent；危险用语义红；不用大面积高饱和底色。状态同时用文字或图标，不只靠颜色或动效。
4. **CJK 一等公民**：Inter 永远带 CJK fallback；中文和拉丁混排的字号、行高、截断规则一致。
5. **原生密度**：控件以 24 / 28 / 32 三个高度为主，默认 28；行高默认 20，紧凑行 16。
6. **可访问性内置**：所有交互控件有可访问名称、键盘焦点环和禁用态，不靠颜色作为唯一信息。
7. **布局跟可用空间走**：按面板和窗口的实际宽高排布；变窄时收纳次要信息，功能保持可达。构图规则以 3.7 节为准。
8. **命令可发现**：常用动作同时有可见入口和键盘路径；命令面板补全菜单，不替代菜单。交互规则以 3.8 节为准，动效规则以 3.6 节为准。

## 3. 基础令牌

### 3.1 颜色

颜色只从 `Palette` 读取，组件不得写裸色值。

| 角色 | 用途 |
| --- | --- |
| `bg_page` / `bg_group` / `bg_elevated` / `bg_field` / `bg_popover` | 内容画布、分组容器、外壳（侧栏/标题栏）、输入框、浮层。`bg_base` 与 `bg_group` 同值，供既有调用方使用 |
| `bg_toolbar_group` / `bg_segment` | 工具栏分组容器、分段控件滑块 |
| `label_primary/secondary/tertiary/quaternary/disabled/placeholder` | 三级可读文本、装饰色、禁用和占位 |
| `border` / `border_subtle` / `border_strong` / `border_hairline` | 描边；hairline / separator 用 subtle |
| `control_fill` / `control_fill_hover` / `control_fill_pressed` / `track_fill` | 按墨色叠加的中性填充，用于次按钮、选择器和轨道。`fill_secondary` 等旧角色保持不透明 |
| `surface_inset` / `surface_inset_hover` | 幽灵控件和行的悬停、按下 |
| `accent` / `accent_text` / `accent_fill` / `accent_tint` / `accent_border` | 图形强调、可读强调文字、实心填充、选中淡洗 |
| `selection_inactive` / `row_alternate` / `find_highlight` | 非强调选中、交替行、查找高亮 |
| `contrast` / `label_contrast` / `overlay_contrast_*` | 主按钮表面、其上文字与交互叠加 |
| `success/warning/danger` + `*_surface/*_border` | 语义状态 |
| `chart_series` | 8 色图表序列，用 `Palette::series(i)` 取 |
| `diff_add` / `diff_del` | 代码 diff 的增删色 |
| `avatars` / `avatar_fg` | 项目与账号标识 |
| `elevation_ring` / `elevation_lit` / `shadow` / `shadow_far` | 表面 ring、暗色顶光、近/远阴影 |

内置主题只有 `system-blue`（系统蓝），未知主题 id 回落到它。

| 角色 | 亮色 | 暗色 |
| --- | --- | --- |
| `bg_page` | `#FFFFFF` | `#1E1E1E` |
| `bg_group` | `#F7F7F7` | `#262626` |
| `bg_elevated` | `#F2F2F2` | `#282828` |
| `bg_field` | `#FFFFFF` | `#1A1A1A` |
| `bg_popover` | `#FFFFFF` | `#2E2E2E` |
| `accent` | `#0088FF` | `#0091FF` |
| `accent_text` | `#0063BE` | `#6CB3FF` |
| `accent_fill` / `contrast` | `#0073DA` | `#0075D1` |

规则：

- 所有表面不透明。
- 图形色取 HIG 系统色。需要承载文字的颜色保持色相，只在 OKLCH 中调明度（`color::ensure_contrast`）。
- 对比度由测试保证：`label_secondary` 在画布和分组容器上约 7:1；`label_primary` 到 `label_tertiary`、`accent_text` 和语义色在所有表面上不低于 4.5:1；实心按钮在悬停和按下后仍不低于 4.5:1；图表序列不低于 3:1。
- `label_quaternary` 只用于装饰和次要图形，不用于需要阅读的文字。
- 普通列表、树、表格的选中用 `accent_tint` 淡洗加主文字，不画选中竖条。
- 强调色只用于焦点、链接、当前选中、侧栏图标和每个区域最多一个主按钮。版本号、技术标签、普通能力说明走中性色。
- 查找命中用 `Palette::find_colors`：当前命中为实心黄，其余为淡黄。
- 禁用态按 50% 处理并去掉强调色；叠在填充上的文字先合成再淡化。
- 语义实心徽标前景用 `Palette::ink_on(fill)`。
- 宿主可调用 `follow_system_theme` 跟随系统亮暗；`install` 默认仍是暗色，`apply_theme` 会停止跟随。

### 3.2 排版

字体：Inter 440 / 530 / 600，CJK 系统字体 fallback。530 由 `Inter-530.ttf` 与 `MEDIUM_FAMILY` 提供。

| 角色 | 字号 / 行高 / 字重 | 用途 |
| --- | --- | --- |
| `TextRole::Caption` / `spec::UI_MICRO` | 11 / 16 / 530 | 元信息、keycap、分组标题、徽标 |
| `TextRole::Nav` / `spec::UI_MEDIUM` | 13 / 20 / 530 | 按钮、标签、选中项 |
| `TextRole::Body` / `spec::UI` | 13 / 20 / 440 | 正文、输入值、选择器值、菜单行 |
| `TextRole::Prose` / `spec::PROSE` | 14 / 22.4 / 440 | 长段落、Markdown |
| `spec::HEADING_MEDIUM` | 15 / 24 / 600 | 卡片和对话框标题 |
| `TextRole::Title` / `spec::HEADING_LARGE` | 17 / 24 / 600 | 页面/区块标题 |
| `TextRole::Display` | 20 / 28 / 600 | 大标题 |
| `TextRole::Mono` / `spec::MONO` | 14 / 21 / 440 | 代码、路径、数字 |
| `TextRole::MonoSmall` | 12 / 18 / 440 | 代码元信息 |

规则：

- 新组件优先用 `spec::*` 常量；旧组件通过 `TextRole` 对齐同一张表；11 pt 常规提示 / 描述文字统一用 `Theme::small_font()`，不在组件内直接构造 `FontId::proportional`。
- 强调靠 530 / 600 字重，不靠更大字号。
- 标签、按钮、菜单行禁止使用 14 pt 正文尺寸。
- 文档正文可用 14 / 22.4；UI 正文保持 13 / 20。
- CJK 字重：530 链使用系统的 500 字重（没有时用常规），600 链使用 600–700 字重，可来自同目录的独立文件或可变字体。
- `FontTweak` 把汉字的视觉中心对齐到拉丁大写字母，并让等宽字体的 x 高与 Inter 一致。暗色文字使用 gamma 0.7。

### 3.3 间距

基础刻度：2 / 4 / 8 / 12 / 16 / 24 / 32 / 48。

- 控件内部横向：按钮 9 / 11 / 15；输入 8；列表行 8；菜单行 10。
- 控件之间默认 8；紧密组 4；区块之间 16 / 24。
- 表单 label 与控件 8；控件与 hint/error 8；菜单行之间 0，表单选项行之间 8。

### 3.4 圆角

唯一来源是 `spec::radius`，`Theme.radius` 映射同一张表。

| 值 | 用途 |
| --- | --- |
| 4 | Badge、Keycap、Checkbox |
| 6 | 按钮、输入框、Select |
| 8 | 列表 / 树 / 菜单行、大号控件、Notice、Tooltip |
| 12 | Card、菜单、弹层、Toast |
| 16 | Dialog、Command palette |
| pill | 开关、滑块、搜索框、PillTabs、工具栏分组、可选的胶囊按钮 |

嵌套形状用 `spec::radius::concentric(outer, inset, min)`：内圆角 = 外圆角 − 内缩，且不小于最小值。

### 3.5 表面与 elevation

`Theme::elevation(level)` 给出近阴影、远阴影和 ring。组件通过 `paint::elevated_frame` 与 `paint::show_elevated` 使用。

| 级别 | 近阴影 | 远阴影 | 用途 |
| --- | --- | --- | --- |
| Raised | 0 1 2 | 0 1 4 | 滑块、Tooltip、StatusChip |
| Floating | 0 1 3 | 0 8 24 | 菜单、弹层、Toast |
| Modal | 0 2 6 | 0 16 48 | Dialog、Command palette、Drawer |

- 浮层一律用 `bg_popover`。
- 卡片和分组容器用 `bg_group` + `border_subtle`，不加阴影。
- 主工作区外壳用通栏：侧栏、标题栏、检查器、状态栏用 `bg_elevated`，内容 `bg_page`，列之间一条分隔线。不要给每列再套圆角卡片。
- 面板内工具栏和 Ribbon 不另铺底色，栏下用分隔线分开内容。
- 窗口失焦时，主按钮、侧栏图标、`AppBar` 标题和选中行转为非强调样式，内容区不变。焦点状态未知时按活动处理；嵌入子视图的宿主可用 `set_inactive_window_style(ctx, false)` 关闭。
- 实验性例外：`SidebarMaterial` 是可选的半透明侧栏材质，目前只在 `examples/native-demo` 和 `examples/web-demo` 中使用，默认表面仍不透明。它以 `bg_elevated` 为底色，限制透出的背景亮度，并按最不利的合成色重调文字色和侧栏图标，使三级可读文字不低于 4.5:1、图标和焦点环不低于 3:1；侧栏内的控件通过 `with_scoped_theme` 读取这套配色。开启“降低透明度”后回到不透明表面。

### 3.6 动效

本节是动效的唯一规范。改动效时可用 `.cursor/skills/motion-consistency/SKILL.md` 做检查，技能与本节冲突时以本节为准。

时长单一来源是 `Theme.motion`。缓动均为 cubic-out，widget 通过 `danmo_ui_egui::motion` 传入对应时长。新控件按角色选令牌，不手写毫秒。

| 角色 | 时长 | 用途 |
| --- | --- | --- |
| `hover` | 100ms | 悬停 overlay、Tooltip 出现 |
| `press` | 80ms | 按下 overlay |
| `fast` | 100ms | 焦点环、分割条激活。与 `hover` 同值，角色分开 |
| `overlay` | 140ms | 菜单、Select 淡入，以及 CommandPalette 进退场 |
| `control` | 160ms | 开关、勾选、单选，以及 Dialog 进退场 |
| `disclosure` | 180ms | Collapse、Toast 进退场 |
| `normal` / `slow` | 160ms / 240ms | 只留给 egui 内建 `animation_time` 和兼容别名。新控件不选用 |

弹簧：

- 指示器滑动和 Drawer 默认用 `core::motion::SNAPPY`。`Drawer::motion` 可覆盖。
- Progress / ProgressCircle 数值变化用 `motion::SMOOTH`。
- `GENTLE` 留给大表面，默认不用。`BOUNCY` 不用于产品控件。

规则：

- 悬停与按下 overlay 交叉淡入（按下覆盖悬停），不同时叠加。
- 只动 opacity、位移和颜色。不做弹跳。
- 退场不短于入场。同一浮层的 scrim 与面板用同一时长。
- 动画期间可被下一次操作打断，不强迫等动画结束才能继续。
- 折叠箭头、Select 下拉箭头、树/表格排序箭头随状态旋转；Tabs 下划线、PillTabs/SectionTabs 选中块、Segmented 滑块随选中项平滑滑动。
- Loader/Spinner 以 900ms 周期旋转 1/3 弧（20% 轨道、圆头端点），30fps 采样；Skeleton 以 2s 周期在 1.0→0.5→1.0 间呼吸，30fps 采样。
- 尊重 Reduce Motion：所有缓动、弹簧、旋转和脉冲立即落到目标态，且不再请求重绘；同时把 egui 内建 Area、弹层、滚动条和滚动定位的 `animation_time` 置零。显式浮层关闭 Area 自带 fade-in，避免与主题动效叠加。
- 动效不能作为状态的唯一载体。频繁操作只保留短反馈。

### 3.7 布局构图

本节是布局的唯一规范。颜色、字号、间距刻度、圆角和控件几何仍以本章其余各节和 `danmo_ui_core::spec` 为准。改布局时可用 `.cursor/skills/apple-hig-layout/SKILL.md` 做检查，技能与本节冲突时以本节为准。

判断用当前面板或内容区的可用宽度，不用窗口标题或设备名代替。

#### 层级与顺序

- 一屏分成三层：主内容（正文、列表、画布、文档）、控件层（工具栏、Ribbon、`AppBar`、侧栏开关）、补充层（检查器、批注、备注、次要统计）。
- 阅读顺序从上到下、从 leading 到 trailing。标题、当前对象和主操作靠上、靠 leading。返回、刷新等 leading chrome 固定在标题前；页面级动作放 trailing。
- 同一窗口里主操作只有一个视觉重心。次要动作放 trailing 工具条、菜单或折叠区。
- 同组对齐，下级用稳定缩进。不要用随机缩进做装饰。
- 相关项用留白、`Card`、`WorkspacePane` 或 `border_hairline` 成组。组内间距 4 / 8，组间 16 / 24。一组控件共用一个表面。
- 首屏只放当前任务所需内容；其余进 `Collapse`、菜单、抽屉或滚动分区。

#### 控件与内容

- 工具栏、Ribbon、`AppBar` 属于控件层，用独立表面和底部分隔线压在内容上方。内容区滚动，控件层保持可达。
- 全幅背景、文档页和图片画布可以铺到侧栏和工具栏底下，可点控件和关键文字留在不被遮挡的区域。
- 关键动作放在窗口上半部和中部。窗口底边只放可滚动内容和次要状态，不把唯一的确认动作只放在可能被移出屏幕的底边。
- 焦点环画在控件外侧。滚动容器为焦点环和滚动条留空。滚动条占位算进内容宽度。
- 贴着原生 WebView 的提示朝上弹出。
- 左右边距可以不相等。侧栏、抽屉、检查器打开后，内容区按剩余矩形排。

#### 宽度适配

| 可用宽度 | 布局 |
| --- | --- |
| `< 768` | 单列。侧栏改抽屉或折叠。次要统计可隐藏。搜索可收成图标再展开。文字动作保留同名图标按钮。Ribbon 把放不下的分组收进溢出菜单。 |
| `768–991` | 主列 + 可折叠辅列。栅格按 `sm` 换列。 |
| `992–1199` | 常规双栏或三栏。检查器可并排。 |
| `≥ 1200` | 宽布局。正文仍受阅读栏宽限制，不把一行拉满整窗。 |
| `≥ 1920` | 超宽。内容水平居中或限制最大宽度，避免控件和正文被甩到两端。 |

- 栅格断点沿用 768 / 992 / 1200 / 1920，代码常量在 `spec::layout`。
- 变窄时功能集合保持不变：可以减少同时看见的数量，把动作收进菜单或抽屉。保存、打开、提交这些能力还在。
- 变宽时露出结构：溢出菜单改回可见工具条，抽屉改回并排辅栏。
- 同一产品里窄宽度的降级顺序保持一致：先藏次要元信息，再把文字动作收成图标，再把辅栏改成抽屉。
- 标签加控件、并排按钮、属性行在空间不够时改为上下排列。
- 文字变长或换行时容器跟着长高。截断用省略号，并保留悬停看到全文的途径。不裁半个汉字。
- `SplitPane` 和并排辅栏保住两侧最小宽度。空间不够时收起或改抽屉，不把任一侧挤到最小宽度以下。
- 对话框宽度不超过窗口。
- 正文、Markdown、设置说明走 `Theme.spacing.reading_width`（默认 760）。超宽窗口里居中或 leading 对齐这条栏。
- Ribbon 在宽度不足时把末尾分组收进溢出菜单；其他工具栏可横滚并显示标准滚动条。
- 背景图按比例铺满，窗口比例变化时保持原图比例。
- 布局改动至少核对窄面板与宽窗口，再看中间档。查裁切、重叠、焦点环被切、末尾控件消失。

### 3.8 交互一致性

本节是交互的唯一规范。改浮层、焦点、键盘或命令入口时可用 `.cursor/skills/interaction-consistency/SKILL.md` 做检查，技能与本节冲突时以本节为准。

#### 焦点与浮层

- 浮层打开后焦点进入浮层。菜单和 Select 把焦点放到当前行或首个可用行；命令面板把焦点放到搜索框；Dialog 放到关闭按钮；Drawer 放到关闭按钮。
- Escape 关闭最上层浮层，并在完全离场后把焦点还给触发器或打开前的控件。
- 模态层（Dialog、Drawer、CommandPalette）拦截底层指针和 Tab。退场期间禁止重复交互。
- 同一时刻只开一个模态浮层。新的菜单或弹出层打开前，先关掉当前非模态浮层。
- 菜单、弹出层不叠出第二层弹出层。需要更多步骤时改用 Dialog 或面板。

#### 键盘

- 菜单、Select、命令面板：方向键移动高亮，Home / End 到首尾可用项，Enter 执行，Esc 关闭。
- Select 另支持 Space 打开和选择。菜单行在键盘焦点下用 Enter / Space 激活。
- 命令面板打开后焦点留在搜索框。方向键和 Home / End 只移动结果高亮，不把焦点移进行列表。
- Tab 顺序稳定。复合控件使用 roving focus。禁用项不进入激活，但菜单本身仍可打开，以便看到不可用命令。
- 快捷键用 `Keybinding` 的平台文本，不写死 `⌘`。菜单行和命令面板结果在右侧显示快捷键。

#### 反馈与命令

- 每个可执行命令至少有一个可见入口。命令面板用于检索和加速，不作为唯一入口。
- 命令名清楚，可带分类；不把表情符号写进命令名。
- 禁用保留布局尺寸，去掉点击、键盘激活和焦点，并向无障碍树公开 disabled。
- 加载中的按钮保持尺寸，不可重复激活。
- 危险操作需要明确的文字或确认，不只靠颜色。
- 状态、进度和差异同时给出文字或图标。次要过程放进 Collapse、菜单或侧栏，不占满主工作面。

## 4. 控件规范

### 4.1 尺寸与状态

| 尺寸 | 高度 | 横向内边距 | 圆角 |
| --- | --- | --- | --- |
| Small | 24 | 9 | 6 |
| Normal | 28 | 11 | 6 |
| Large | 32 | 15 | 8 |

- 悬停和按下在静止、悬停、按下三色之间交叉淡入。
- 禁用：50% 处理，保留布局尺寸，不产生点击、键盘激活或焦点；组件向无障碍树公开 disabled。加载按钮保持正常表面与稳定尺寸，但不可重复激活。
- 焦点：2px 同心环，默认在控件外 1px；行、页签和工具栏分组内的控件画在内侧。输入类用 1px 描边加 3px 柔和外晕。除输入类和弹层外，焦点环只在键盘聚焦时出现。

### 4.2 Button

- 变体：Primary、Secondary、Ghost、Danger、Link。
- 字体 13/530；图标 16；图标与文字 gap 6。
- Primary 用 `contrast` 实心加 `label_contrast`，悬停和按下加深；快捷键 chip 用同一文字色。
- Secondary 用 `control_fill`，无描边；选中时换 `accent_tint` 加 `accent_text`。
- Danger 用 `danger_surface` 加 `danger` 文字。
- Ghost 选中只改图标和文字颜色。
- 禁用的 Primary 和 Danger 显示为中性。
- 默认圆角矩形；`capsule(true)` 用于少数突出的动作。同一组按钮形状一致。

### 4.2.1 产品页动作规范（宿主）

宿主产品页（如 danmo-work Native）组合通用 Button / IconButton 时遵守以下规则；产品语义留在宿主，规范以本节为准。

- **层级**：每个可见区域最多一个 primary（表单提交、弹窗确认、空态首操作、Composer 发送）。页面/面板标题右侧的实用动作（返回、刷新、折叠、复制）用 ghost；行内/卡片动作用 ghost 或 neutral small；破坏性动作用 danger 或 danger 图标 + 确认。禁止用一排同权重 neutral 按钮承载空态主操作。
- **文字与图标**：纯图标只用于通用无歧义的 chrome 与行内动作（侧栏/面板开关、关闭、刷新、复制、更多、面板内下钻返回、行内编辑/删除），必须有 tooltip 与可访问名称，tooltip 写清对象与快捷键。页面级新建/导入/保存/提交/运行/停止/安装/删除等有后果或需要判断的动作必须带文字（可带图标）；弹窗、表单、空态、破坏性操作不得只有图标。
- **图标语义**：同一动作全站同一图标（如返回统一 `Icon::ChevronLeft`，禁止用 `‹` 等字符代替图标）；图标不得与通用语义冲突（如 Skills 不用 `Star`）。
- **尺寸按场景固定**：页面级 header 动作、表单、弹窗 footer、底栏所有动作、面板内主要文字动作用 28（Medium）；仅紧凑列表/面板/卡片行内动作与工具条图标用 24（Small）；Composer 附件/技能/专家/发送/停止主槽位用 32（Large）。同一操作栏内不得混用 24 与 28。
- **位置与顺序**：页面 header 固定「返回 → 刷新」且模块页与设置页一致；弹窗 footer 统一右对齐（取消在左、primary 在右；破坏性确认用 danger）；底栏左侧为快捷键 chip、右侧从右到左为 primary → 次要 → danger 分组；面板 header 左侧上下文、右侧图标工具条，主要文字动作固定最右。快捷键提示用 `Keybinding` 的平台相关文本，不写死 `⌘`。
- **文案与本地化**：所有按钮 label 必须经过宿主的 i18n 层，不得硬编码中文；术语统一：新建 X（持久对象）/ 添加 X（附属项或账号）/ 删除 X（持久数据）/ 移除（chip、附件、绑定）/ 刷新（页面级）/ 刷新 X（对象级）/ 停止（运行中任务）。打开弹窗或文件选择器的动作可用省略号。
- **Composer 与 Agent 模式**：运行中只在 Composer 主槽位提供一个发送/停止切换控件（空闲发送、运行中停止，图标 + tooltip），不在会话 header 重复停止按钮；可恢复态用 primary「继续运行」。
- **自绘控件**：任何自绘按钮式控件必须具备按钮同等的悬停、按下、焦点（2px 外环或清单明确豁免）、键盘激活、可访问名称与 tooltip；优先改用 Button / IconButton / ListRow。

### 4.3 输入类

- `TextInput`：28 / 32 高，13/440，`bg_field` + 1px 细描边；错误为 danger 色；清除按钮 20×20；`password(true)` 用于单行密钥掩码。`quiet(true)` 用 `control_fill` 且静止时无描边。`search(true)` 为胶囊搜索框，默认带搜索图标。内边距在 `spec::field`。
- `TextArea`：最小 80 高，13/440、8 内边距、圆角 8，随内容增高最多 12 行。
- `Field`：label 13/530；hint/error 11/440；label 与控件 8；控件与 hint/error 8。
- `InlineInput`：28 高，可选前缀块 + 分隔线，值 13/440。
- `Checkbox`：16×16、圆角 4；标签 13/440；描述 11/440。
- `Radio`：16 圆、选中 6px 圆点；标签 13/440。
- `Switch`：36×20 胶囊轨道，白色滑块，按下时拉宽 3px；标签 13/440；描述 11/440。没有可见标签时用 `accessible_name`。
- `Slider` / `RangeSlider`：4px 轨道，20×16 白色胶囊滑块，悬停和拖动时略放大。RangeSlider 两个滑块均支持方向键、step、边界与不交叉约束。
- 禁用的复选框、单选、开关和滑块不着色。几何在 `spec::choice`。
- 输入类禁止使用 14 pt。

### 4.4 Select / Menu

- Select 触发器：28 高 / 圆角 6，`control_fill`；值 13/440；chevron 20（ghost 为 16）。
- 菜单和选择器共用弹层（`spec::menu`）：圆角 12、内缩 4、行高 28、行圆角 8、行距 0、左右 10、gap 8。选择器弹层最多 192 高，右对齐。
- 悬停和键盘焦点共用一个 `accent_fill` 实心高亮，同一时刻只高亮一行。
- 行文字 13/440；快捷键和分组标题 11/530。菜单里有可勾选项时，所有行在左侧保留 16px 勾选列。
- 菜单图标只给关键动作、位置、设备和可视概念；同一组要么都有要么都没有。传入的图标照常显示，同组内对齐。
- Select 触发器箭头随展开旋转 180°；弹层用 `overlay` 140ms 淡入，关闭时立即消失。Select 触发器聚焦后 Enter / Space 打开；弹层内方向键移动行焦点并自动滚入视野、Home / End 跳到首尾、Enter / Space 选择；Escape 关闭并把焦点还给触发器。
- 菜单打开后焦点进入首个可用行，包括放在滚动区里的行。方向键移动行焦点，Home / End 跳到首尾可用行，Enter / Space 执行当前行，Escape 关闭并把焦点还给触发器。不可用行保持可见且不可聚焦。菜单弹层用 `overlay` 140ms 淡入，关闭时立即消失。

### 4.5 Tabs

- 高度 32；左右内边距 8；文字 13/440；选中 13/530。
- 下划线 1px（选中指示 2px，底部 2px 内缩 10）；图标 16；计数徽标 11/530。
- `Segmented` 用于取值：`control_fill` 轨道（圆角 8）加 `bg_segment` 浮起滑块（圆角 6）。`Segmented::quiet(true)` 仅为兼容保留。
- `PillTabs` 用于切换视图：胶囊轨道加中性填充的选中块。
- 下划线、PillTabs / SectionTabs 选中块与 Segmented 滑块使用 `motion::SNAPPY` 弹簧滑动；悬停块 100ms 淡入。
- 键盘：Tabs / PillTabs / SectionTabs 与 Segmented 采用 roving focus（只有当前选中项可 Tab 聚焦），方向键循环切换、Home / End 跳到首尾，并把焦点带到新选中项。

### 4.6 Dialog

- 预设宽度：Normal 480 / Large 680 / XLarge 880；圆角 16；内边距 16。
- 标题 15/600；正文 13/440；关闭按钮 24×24 圆形。
- 背景 scrim 与对话框用 `control` 160ms cubic-out 同步淡入淡出；退场期间禁止重复交互，完全离场后归还焦点；Escape 关闭；点击遮罩关闭由调用方声明。

### 4.7 Toast

- 右下角；默认 5s；堆叠最多 3 条；悬停暂停计时。
- 卡片：Floating 表面；圆角 12；内边距 12。
- 标题 13/530；描述 11/440 muted；动作按钮 small。
- 图标随语气（success / warning / danger / accent）；不要只靠颜色。
- 入场/退场用 `disclosure` 180ms cubic-out 淡入淡出，并带 6px 垂直 settle；堆叠位置随生命周期平滑变化。

### 4.8 Tooltip

- 11/440；内边距 4×8；圆角 8；Raised 表面；延迟 350ms。
- 快捷键提示用 `label_tertiary`；不显示长段落。出现后 100ms 淡入。
- 原生子视图（WebView）永远画在 egui 之上：贴在它上方的 chrome 用 `Tooltip::above()` / `IconButton::tooltip_above()`，让提示朝上弹出，否则会被页面盖住。

### 4.9 其他通用件

- **Badge**：16 高、圆角 4、内边距 5、11/530；中性底 `control_fill`。文字保持中性，语义色只用于色点或图标；无底的语义徽章透明。列表行内徽标复用同一画法。
- **Keycap**：最小 14×14、圆角 4、11/530 uppercase；多个键 gap 2。
- **Avatar**：16/20/28；人像圆形，项目 4/6 圆角；首字母 11/530；未读点 6。
- **Card**：标题 15/600，内边距 16。
- **DiffChanges**：`+N` success、`−N` danger，11/440，gap 8。
- **Image / Frame**：`ImageView` 聚焦后 `+/- =` 缩放、`0` 原始尺寸、`F` 适应、方向键平移；可访问角色为 Image 并描述操作。`FrameView` 复用纹理绘制连续帧，暴露 `Role::Image`「实时帧 N」。
- **Charts**：Bar / Line / Stacked 暴露 `Role::Image` 可访问摘要（类型、序列名、数据点数、最大值）；StackedBarChart 在图表下方渲染系列圆点 + 名称图例。颜色取自 `chart_series`，`categorical(true)` 按序取色；坐标轴用 11/440 `label_tertiary`。
- **Progress**：轨道 `track_fill`，默认填充 `accent`。
- **ProgressCircle**：track `track_fill`，progress `label_secondary`；默认 14 直径；进度值弹簧过渡。
- **TextShimmer**：13/530，透明度 0.45–1.0 平滑呼吸，30fps；Reduce Motion 固定为 0.85；流式结束立即停止。
- **Spinner / Loader**：900ms 一圈、1/3 弧、20% 轨道、圆头端点，30fps；Reduce Motion 停在起始姿态。
- **Skeleton**：2s 周期 1.0→0.5→1.0 呼吸，30fps；Reduce Motion 保持 1.0。
- **Collapse**：表头 30 高、左右 12、13/440、右侧 14px chevron；内容 12 内边距。
- **List / Tree / Table**：默认行 28（双行 44），圆角 8；文字 13/440；选中统一 `accent_tint` 淡洗加主文字。`ListRow::neutral_selected(true)` 用 `selection_inactive`；`source_selected(true)` 仅在需要实心选中的列表使用。表格交替行用 `row_alternate`。Tree / Table 行支持键盘：方向键移动行焦点并同步选中、Tree 的 Left / Right 折叠 / 展开、Enter / Space 激活；Table 可排序表头聚焦后 Enter / Space 切换排序方向，并通过 `selected` + `value` 暴露当前排序状态。
- **Scrollbar**：Native egui 静止 4、悬停 6（`bar_width` 同时是命中区）；悬停换为 `scrollbar_thumb_hover`，不画轨道背景。

### 4.10 外壳

- **AppBar**：52 高，`bg_elevated` 加底部 1px `border`；标题 13/600。左侧放返回或侧栏开关，右侧放动作。
- **ToolbarGroup**：把相关图标按钮放进一个不透明胶囊，必须有可访问名称。一条工具栏最多三组；文字按钮和唯一的主操作放在组外，主操作在最右。
- **侧栏**：通栏。行用 `ListRow::sidebar(true)`：图标为强调色，选中标题 600 字重。
- **PrefPane / PrefForm**：分组表单。标题在容器上方，行间用分隔线，开关靠右；窄于 360 时标签和控件上下排列。
- **Drawer**：默认用 `SNAPPY` 弹簧进出；`Drawer::motion` 可覆盖。Escape、遮罩和关闭按钮可收起。打开后焦点进入抽屉，关闭并完全离场后归还先前焦点。
- **CommandPalette**：Modal 表面，内部圆角与外框同心。打开后焦点在搜索框。方向键与 Home / End 移动结果高亮，Enter 执行当前命令，Escape 或点击遮罩关闭。指针停在结果行上时，键盘选择保持有效；只有指针移动时悬停才改高亮。结果行右侧显示平台快捷键和分类。进退场用 `overlay` 140ms；退场期间禁止重复交互，并放开模态锁定，让刚执行的命令可以立刻移走焦点。Escape 或遮罩关闭后，若焦点没有被别处接走，归还打开前的焦点。命令执行后不抢回焦点。

## 5. 文档 Surface

- Markdown：正文 14/22.4；标题使用 600 字重；代码块 Mono 14/21。行内代码和 `<mark>` 使用一整段圆角色块，中文与拉丁混排不拆成单字底。表格表头用 `surface_inset`，底色只铺在标题行内并停在行间 hairline 上，不用交替行底色块。窄侧面板可用 `compact(true)`：正文 13/20、标题降一级并收紧段前距；首个标题不额外增加上间距。图片失败 / 离线占位使用 `surface_inset` + `border_subtle` 卡片（图标随失败类型变化），远程图片失败提供 small「重试加载图片」按钮。
- Code / Diff：行高与 UI 一致（默认 21）；语法色只从 `SyntaxPalette`；diff 增删用 `diff_add/diff_del`。
- Image：默认适应窗口；支持 10%–800% 缩放、拖拽平移、双击切换适应/原始；聚焦后可用 `+/-/=` 缩放、`0` 原始尺寸、`F` 适应与方向键平移；元信息使用 Caption，stage 使用 `surface_inset`。
- PDF / Word / Sheet / Slides：只读优先；页面 chrome、缩放、工具栏沿用同一套控件尺寸与字体。
- Word / Sheet / Slides 编辑工具栏统一使用 `ribbon_bar` / `ribbon_group`：28px 操作行 + 2px 间距 + 16px 组名行，组名 11/530 tertiary；Frame 横向 8、纵向 4，组间 1px hairline + 左右各 6 间距。直接动作、开关和菜单触发器都是 28×28 或标准 28 高控件。
- Ribbon 保持 BetterOffice 的分组语义；不可用操作必须真正禁用，已启用的格式使用带底色的选中态。宽度不足时末尾分组收进 Ribbon 自带的溢出菜单。
- Office 顶部 Chrome 使用同一套响应式降级：面板窄于 768 时隐藏次要统计，搜索由图标展开，批注 / 备注 / 复制等文字动作保留同名图标按钮，避免控件互相覆盖。
- 文档表面不感知产品会话；编辑写回通过 host 的 `SavePolicy`。
- WebView：工具栏分三组——leading 导航、中间地址栏、trailing 页面工具。地址栏使用共享 TextInput，站点图标（HTTPS/HTTP/本地）在输入框内，提示朝上；⌘L 聚焦地址。导航/停止/查找/批注留在工具组，复制、外部打开、打印和缩放收进「浏览器操作」。窄面板仍保留这些入口，地址栏吃剩余宽度。加载时工具栏下沿画强调色进度线，刷新换成停止。空白页提供「输入网址」把焦点送回地址栏。注入脚本失败显示 Notice；`annotate.js` 的聚光灯 / 高亮过渡尊重 `prefers-reduced-motion`。
- 元素批注：选择模式在页面内画暗底 + 聚光灯 + 元素标签 + 顶部提示条，面板同时显示「点击页面中的元素」。选中后页面保持压暗并高亮，IPC 回传 selector/文本/位置。面板内的批注卡片（元素徽标 + 快捷意图 + 多行输入）可「保存批注」后继续选择，或「填入输入框」把当前批注连同已保存条目交给 host。批注列表（序号、备注、悬停即时页面高亮、删除）的主操作是「填入输入框」。提示词带上元素可见文本。这些都属于通用 chrome，不感知产品会话。

## 6. 可访问性与 CJK

- 所有控件有可访问名称；图标按钮必须有 label；危险/成功不能只靠颜色。
- 键盘：Tab 顺序稳定（复合控件使用 roving focus）；方向键 / Home / End / Enter / Space 语义符合 WAI-ARIA 与 3.8 节；Escape 关闭浮层并归还焦点；输入框、菜单行、Select 选项与 ImageView 有清晰焦点环。分段控件和页签在鼠标点选后不画焦点环，Tab 或方向键聚焦时再画。
- CJK：Inter 永远带 CJK fallback；中文不使用 `mono`；截断使用省略号，不硬切半个字。
- 焦点环不能被裁切；滚动容器要为焦点环留出空间。自绘控件只在键盘输入模态下画焦点环，菜单/弹层内的方向键行焦点始终可见。

## 7. 准入与边界

- 新组件先判断是否通用：带会话、项目、Agent、模型、数据库语义的，进 danmo-work。
- 通用组件不得依赖产品 crate；Shell 件放 `danmo-shell-egui`；文档 Surface 放各自的 `danmo-*` crate。
- 不新增第二套颜色/字号/圆角常量；需要新值时先加进 `spec` 或 `Theme`。
- 组件必须同时提供：默认态、悬停态、按下态、焦点态、禁用态；有选中语义的补选中态。
- 新页面或新面板的排布先按 3.7 节检查层级、分组和窄宽度降级。
- 新浮层、菜单和命令入口先按 3.8 节检查焦点、键盘和关闭路径。
- 新动效先按 3.6 节选角色，不手写毫秒，并覆盖 Reduce Motion。

## 8. 验证

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo check -p web-demo --target wasm32-unknown-unknown`
- 键盘与动效：`cargo test -p danmo-ui-egui --test keyboard`、`cargo test -p danmo-ui-egui --test dialog`、`cargo test -p danmo-ui-egui --test drawer`、`cargo test -p danmo-shell-egui --test command_palette`、`cargo test -p native-demo --test motion`。
- 视觉：`cargo test -p native-demo --test gallery_preview_extra -- --ignored --nocapture`，再看 `target/preview-*.png`。
- 视觉变更后更新 a11y golden 与 kit 快照（`kit_diff` 覆盖 10 深色 + 8 浅色分区）。

## 9. 归属

- 视觉方向：macOS 27 结构与层级，见 `docs/design-research.md`。字号与控件高度源自 Rust 参考实现（MIT；`office-preview` Apache-2.0）。交互和动效另吸收 Apple HIG Motion / Menus / Popovers，以及 Linear、Raycast、Figma、Zed 的可复用原则，见同一调研文档。
- 上游设计来源与完整声明见 `THIRD_PARTY_NOTICES.md`；本仓库不包含上游应用代码。
- Inter：SIL OFL 1.1。
- 完整声明见 `THIRD_PARTY_NOTICES.md`。