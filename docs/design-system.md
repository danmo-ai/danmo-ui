# Danmo UI 设计规范

> 本文件是 Danmo UI 的规范性设计文档。组件的颜色、字体、尺寸、间距、圆角、状态和表面层级以这里为准；代码与文档冲突时，先修代码或先改这里，不允许两边各说一套。

## 1. 范围

Danmo UI 是 Danmo 桌面产品的 **Native 设计系统与文档 Surface**：

- **本仓库负责**：通用设计令牌、通用控件、Shell 基础件（Inspector / Prefs / CommandPalette）、Markdown / Code / Diff / PDF / Word / Sheet / Slides 文档表面。
- **不在本仓库**：Composer、ToolCard、MessageBubble、会话时间线、模型选择、Terminal、审批 dock、产品 FileTree，以及任何带会话 / 项目 / Agent / 数据库语义的页面组合。这些属于 **danmo-work**。
- 基础组件不允许感知产品概念；产品页面只通过组合通用组件和文档 Surface 实现。

视觉基准是**本项目的 Rust 参考实现**，不直接对照 Web 版；许可与归属见 `THIRD_PARTY_NOTICES.md`。

## 2. 设计原则

1. **内容优先**：界面用留白、层级和字重建立结构，不靠装饰、渐变和花哨动效。
2. **一个表面系统**：所有浮层都来自同一套 surface / ring / elevation，不在局部另画一套。
3. **状态克制**：悬停和按下用半透明 overlay；选中用 accent；危险用语义红；不用大面积高饱和底色。
4. **CJK 一等公民**：Inter 永远带 CJK fallback；中文和拉丁混排的字号、行高、截断规则一致。
5. **原生密度**：控件以 24 / 28 / 32 三个高度为主，默认 28；行高默认 20，紧凑行 16。
6. **可访问性内置**：所有交互控件有可访问名称、键盘焦点环和禁用态，不靠颜色作为唯一信息。
7. **布局跟可用空间走**：按面板和窗口的实际宽高排布；变窄时收纳次要信息，功能保持可达。构图规则以 3.7 节为准。

## 3. 基础令牌

### 3.1 颜色

颜色只从 `Palette` 读取，组件不得写裸色值。

| 角色 | 用途 |
| --- | --- |
| `bg_page` / `bg_base` / `bg_elevated` / `bg_overlay` | 内容画布、浮起控件面、铬层（侧栏/标题栏）、更上一层 |
| `label_primary/secondary/tertiary/quaternary/disabled` | 四级文本 + 禁用 |
| `border` / `border_subtle` / `border_strong` / `border_hairline` | 描边；hairline / separator 用 subtle 做栏间发丝线；strong 做输入和次按钮轮廓 |
| `surface_inset` / `surface_inset_hover` / `row_active` | overlay 悬停、按下；列表悬停仍可用 `row_active` |
| `accent` / `accent_text` / `accent_fill` / `accent_tint` / `accent_border` | 图形强调、表面上的可访问强调文字、实心选中、选中淡洗 |
| `contrast` / `label_contrast` / `contrast_chip` / `overlay_contrast_*` | 主按钮实心表面、其上文字与低透明度 chip |
| `success/warning/danger` + `*_surface/*_border` | 语义状态 |
| `diff_add` / `diff_del` | 代码 diff 的增删色 |
| `avatars` / `avatar_fg` | 项目与账号标识 |
| `elevation_ring` / `elevation_lit` / `shadow` / `shadow_far` | 表面 ring、暗色顶光、近/远阴影 |

规则：

- 内置主题只有 `system-blue`（系统蓝）的亮色与暗色。亮色画布 `#FFFFFF`、铬层 `#F5F5F7`、浮起面 `#FFFFFF`；暗色画布 `#1C1C1E`、铬层 `#2C2C2E`、浮起面 `#3A3A3C`。图形强调色亮 `#007AFF`、暗 `#0A84FF`；表面强调文字亮 `#0066D6`、暗 `#64AFFF`；实心主按钮/source selection 亮 `#0066D6`、暗 `#006ED6`，白字对比度不低于 4.5:1。未知主题 id 回落到 `system-blue`。
- 同一页只用一套角色：画布放文档和主内容，铬层放侧栏/标题栏/检查器，浮起面放输入、菜单、对话框。
- 悬停 overlay 用 `surface_inset`；按下用 `surface_inset_hover`。
- 列表、树的选中用 `accent_tint` 淡洗加主文字，不画选中竖条，不铺高饱和色块。
- 分段控件和 PillTabs 用内凹灰轨加浮起选中块：亮色轨 `bg_overlay`、块 `bg_base`；暗色轨 `bg_elevated`、块 `bg_overlay`。选中靠表面层级和主文字，不铺强调色淡洗。
- 强调色只用于焦点、链接、当前选中和每个区域最多一个主按钮。版本号、技术标签、普通能力说明走中性色。
- 禁用态优先整体 50% 透明度，而不是换一套灰色。
- 语义实心徽标（CountBadge 的 danger / warning / success）前景用 `Palette::ink_on(fill)` 按相对亮度选择，不用裸白色。

### 3.2 排版

字体：Inter 440 / 530 / 600，CJK 系统字体 fallback。530 由 `Inter-530.ttf` 与 `MEDIUM_FAMILY` 提供。

| 角色 | 字号 / 行高 / 字重 | 用途 |
| --- | --- | --- |
| `TextRole::Caption` / `spec::UI_MICRO` | 11 / 16 / 530 | 元信息、tooltip、keycap、分组标题、徽标 |
| `TextRole::Nav` / `spec::UI_MEDIUM` | 13 / 20 / 530 | 按钮、标签、选中项 |
| `TextRole::Body` / `spec::UI` | 13 / 20 / 440 | 正文、输入值、选择器值、菜单行 |
| `TextRole::Prose` / `spec::PROSE` | 14 / 22.4 / 440 | 长段落、Markdown |
| `TextRole::Title` / `spec::HEADING_LARGE` | 17 / 24 / 600 | 页面/区块标题 |
| `TextRole::Display` | 20 / 28 / 600 | 大标题 |
| `TextRole::Mono` / `spec::MONO` | 14 / 21 / 440 | 代码、路径、数字 |
| `TextRole::MonoSmall` | 12 / 18 / 440 | 代码元信息、次要快捷键 |

规则：

- 新组件优先用 `spec::*` 常量；旧组件通过 `TextRole` 对齐同一张表；11 pt 常规提示 / 描述文字统一用 `Theme::small_font()`，不在组件内直接构造 `FontId::proportional`。
- 强调靠 530 / 600 字重，不靠更大字号。
- 标签、按钮、菜单行禁止使用 14 pt 正文尺寸。
- 文档正文可用 14 / 22.4；UI 正文保持 13 / 20。

### 3.3 间距

基础刻度：2 / 4 / 8 / 12 / 16 / 24 / 32 / 48。

- 控件内部横向：按钮 9 / 11 / 15；输入 8；列表行 12 / 6。
- 控件之间默认 8；紧密组 4；区块之间 16 / 24。
- 表单 label 与控件 8；控件与 hint/error 8；选项行之间 2（菜单）或 8（表单）。

### 3.4 圆角

| 值 | 用途 |
| --- | --- |
| 2 | Badge / Keycap |
| 4 | 小按钮、菜单行、Checkbox、Avatar 小 |
| 6 | 按钮、输入框、Select、Menu 表面、Tabs、Notice |
| 8 | 紧凑面板、Skeleton、Select 弹层（4 inset + 4 row） |
| 10 | Card / 面板 |
| 12 | Dialog / Command palette |
| pill | 仅限圆形/胶囊语义（头像、开关被明确替代前的兼容） |

### 3.5 表面与 elevation

- 浮动表面（菜单/选择器）：`bg_base` + 1px `elevation_ring` + `shadow_far`（0 8 16）。
- 模态（Dialog）：`bg_base` + 12 圆角 + `shadow_far`（0 16 32）。
- 卡片/面板：`bg_base` 或 `bg_elevated` + `border`；只有浮起时才加 elevation。亮色卡片和画布同为白色时，靠边框把分组看清。
- 主工作区外壳用通栏：侧栏、标题栏、检查器、状态栏用 `bg_elevated`，内容 `bg_page`，列之间一条 `border_hairline`。不要给每列再套圆角卡片。输入框和菜单用 `bg_base`，避免和铬层同色。
- 文档工具栏和 Ribbon 不另铺底色，图标直接放在所在面板上；栏下用 `border_hairline` 分开内容。Ghost 选中只改图标和文字颜色，不铺 `accent_tint` 色块。
- 暗色模式在表面顶部画 0.5px `elevation_lit`，不额外加描边。

### 3.6 动效

- 时长单一来源是 `Theme.motion`：`hover` 100ms、`press` 80ms、`overlay` 140ms、`control` 160ms、`disclosure` 180ms；缓动均为 cubic-out，widget 通过 `danmo_ui_egui::motion` 传入对应时长。指示器滑动用 `core::motion::SNAPPY` 临界阻尼弹簧。
- 悬停与按下 overlay 交叉淡入（按下覆盖悬停），不同时叠加；只动 opacity、位移和颜色；不做弹跳。
- 折叠箭头、Select 下拉箭头、树/表格排序箭头随状态旋转；Tabs 下划线、PillTabs/SectionTabs 选中块、Segmented 滑块随选中项平滑滑动。
- Loader/Spinner 以 900ms 周期旋转 1/3 弧（20% 轨道、圆头端点），30fps 采样；Skeleton 以 2s 周期在 1.0→0.5→1.0 间呼吸，30fps 采样；Progress/ProgressCircle 数值变化用 `motion::SMOOTH` 过渡。
- 尊重 Reduce Motion：所有缓动、弹簧、旋转和脉冲立即落到目标态，且不再请求重绘；同时把 egui 内建 Area、弹层、滚动条和滚动定位的 `animation_time` 置零。显式浮层关闭 Area 自带 fade-in，避免与主题动效叠加。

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
| `< 768` | 单列。侧栏改抽屉或折叠。次要统计可隐藏。搜索可收成图标再展开。文字动作保留同名图标按钮。Ribbon 整条横滚，不裁掉末尾分组。 |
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
- 工具栏和 Ribbon 在宽度不足时横滚并显示标准滚动条，末尾分组仍然能到达。
- 背景图按比例铺满，窗口比例变化时保持原图比例。
- 布局改动至少核对窄面板与宽窗口，再看中间档。查裁切、重叠、焦点环被切、末尾控件消失。

## 4. 控件规范

### 4.1 尺寸与状态

| 尺寸 | 高度 | 横向内边距 | 圆角 |
| --- | --- | --- | --- |
| Small | 24 | 9 | 4 |
| Normal | 28 | 11 | 6 |
| Large | 32 | 15 | 6 |

- 悬停：overlay 4–6%；按下：overlay 8–10%；选中：accent tint 以 `control` 时长淡入淡出。悬停/按下按 3.6 节缓动交叉淡入。
- 禁用：整体 50% 透明，保留布局尺寸，不产生点击、键盘激活或焦点；组件向无障碍树公开 disabled。加载按钮保持正常表面与稳定尺寸，但不可重复激活。
- 焦点：按钮 2px 外环、offset 2.5；输入类 1px 内环；菜单行 2px 内环。分段控件和页签的焦点环只在键盘聚焦时出现，鼠标点选后只保留选中态。

### 4.2 Button

- 变体：contrast（主）、neutral（次）、ghost、ghost-muted、danger、link。
- 字体 13/530；图标 16；图标与文字 gap 6。
- 主按钮用 `contrast` 实心（默认主题为可访问系统蓝变体）加 `label_contrast`，暗色可保留 lit top 与对比阴影。快捷键 chip 使用同一 `label_contrast` 角色。
- 次按钮和 danger 用 `fill_secondary` + `border_strong`，不加重阴影。Ghost 选中只改图标和文字颜色。
- 蓝色只做主操作、焦点、链接和选中，不当装饰底。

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

- `TextInput`：28 / 32 高，13/440，`bg_base` + top light + `border_strong`；focus 1px `focus_ring`；错误 1px danger；清除按钮 20×20；`password(true)` 用于单行密钥掩码，不改变控件几何。搜索/筛选可用 `quiet(true)`：`surface_inset` + hairline、无常驻阴影，焦点反馈不变。
- `TextArea`：最小 80 高，13/440、行高 1.35、8 内边距，随内容增高最多 12 行。
- `Field`：label 13/530；hint/error 11/440；label 与控件 8；控件与 hint/error 8。
- `InlineInput`：28 高，可选前缀块 + 0.5 分隔线，值 13/440。
- `Checkbox`：16×16、圆角 4、0.5 ring；标签 13/440；描述 11/440。
- `Radio`：16 圆、0.5 ring、选中 6px 圆点；标签 13/440。
- `Switch`：24×16、圆角 4、12px 滑块；标签 13/530、行高 16；描述 11/440。轨道/滑块带 0.5px lit top 与滑块近阴影；悬停/按下时滑块向中间拉宽 1–2px、圆角 2→3，开关动画 160ms cubic-out。
- `Checkbox`/`Radio`：选中态 140ms 淡入（填充、边框、勾/圆点同步）；`Slider`/`RangeSlider` 滑块带近阴影，悬停/拖动时半径平滑增加，按下滑块强调色加深。RangeSlider 两个滑块均支持方向键、step、边界与不交叉约束。
- 输入类禁止使用 14 pt、禁止用 1px 实线代替 ring + elevation。

### 4.4 Select / Menu

- Select 触发器：28 高 / 圆角 6；值 13/440；chevron 20（ghost 为 16）。
- ghost 触发器：28 高 / 6 圆角 / 左 11 / 右 7 / gap 4 / 13/440。
- 选择器弹层：半径 8、4 inset、行 28 / 4 圆角 / 行距 2、左 12 / 右 6、最大 192、右对齐。
- Menu 表面：半径 6、2 inset、行 28 / 4 圆角 / 左 12 / 右 6 / gap 8；行文字 13/440；勾选列 16；分组和快捷键 11/530。
- 菜单项、选择项必须有可见的悬停/焦点高亮（100ms 淡入）；Select 触发器箭头随展开旋转 180°；弹层展开时 140ms 淡入。Select 触发器聚焦后 Enter / Space 打开；弹层内方向键移动行焦点（2px 焦点环 + 自动滚入视野）、Home / End 跳到首尾、Enter / Space 选择；Escape 关闭并把焦点还给触发器。

### 4.5 Tabs

- 高度 32；左右内边距 8；文字 13/440；选中 13/530。
- 下划线 1px（选中指示 2px，底部 2px 内缩 10）；图标 16；计数徽标 11/530。
- 下划线、PillTabs / SectionTabs 选中块与 Segmented 滑块使用 `motion::SNAPPY` 弹簧滑动；悬停块 100ms 淡入。Segmented 与 PillTabs 使用 inset track、浮起 thumb 与 hairline，不叠加表单式 elevation，也不铺 `accent_tint`。`Segmented::quiet(true)` 与默认选中画法相同。
- 键盘：Tabs / PillTabs / SectionTabs 与 Segmented 采用 roving focus（只有当前选中项可 Tab 聚焦），方向键循环切换、Home / End 跳到首尾，并把焦点带到新选中项。
- PillTabs 使用同一类型与高度，不单独发明字号。

### 4.6 Dialog

- 预设宽度：Normal 480 / Large 680 / XLarge 880；圆角 12；内边距 16。
- 标题 15/530；正文 13/440；关闭按钮 20×20 / 圆角 4。
- 背景 scrim 与对话框 160ms cubic-out 同步淡入淡出；退场期间禁止重复交互，完全离场后归还焦点；Escape 关闭；点击遮罩关闭由调用方声明。

### 4.7 Toast

- 右下角；默认 5s；堆叠最多 3 条；悬停暂停计时。
- 卡片：`bg_base` + ring + floating shadow；圆角 6；内边距 12。
- 标题 13/530；描述 11/440 muted；动作按钮 small。
- 图标随语气（success / warning / danger / accent）；不要只靠颜色。
- 入场/退场 180ms cubic-out 淡入淡出，并带 6px 垂直 settle；堆叠位置随生命周期平滑变化；悬停暂停计时。

### 4.8 Tooltip

- 11/530；行高 16；内边距 4×6；圆角 6；floating 表面；延迟 350ms。
- 快捷键提示用 11/530 tertiary；不显示长段落。出现后 100ms 淡入。
- 原生子视图（WebView）永远画在 egui 之上：贴在它上方的 chrome 用 `Tooltip::above()` / `IconButton::tooltip_above()`，让提示朝上弹出，否则会被页面盖住。

### 4.9 其他通用件

- **Badge**：16 高、圆角 2、内边距 4、11/530；默认中性表面 `bg_elevated`。文字保持中性，语义色只用于色点或图标；无边框语义徽章透明底，不铺整块彩底。只有失败、警告、完成这类真正状态才上语义色。
- **Keycap**：最小 14×14、圆角 2、11/530 uppercase；多个键 gap 2。
- **Avatar**：16/20/28；人像圆形，项目 4/6 圆角；首字母 11/530；未读点 6。
- **DiffChanges**：`+N` success、`−N` danger，11/440，gap 8。
- **Image / Frame**：`ImageView` 聚焦后 `+/- =` 缩放、`0` 原始尺寸、`F` 适应、方向键平移；可访问角色为 Image 并描述操作。`FrameView` 复用纹理绘制连续帧，暴露 `Role::Image`「实时帧 N」。
- **Charts**：Bar / Line / Stacked 暴露 `Role::Image` 可访问摘要（类型、序列名、数据点数、最大值）；StackedBarChart 在图表下方渲染系列圆点 + 名称图例。
- **ProgressCircle**：track `fill_quaternary`，progress `label_secondary`；默认 14 直径；进度值弹簧过渡。
- **TextShimmer**：13/530，透明度 0.45–1.0 平滑呼吸，30fps；Reduce Motion 固定为 0.85；流式结束立即停止。
- **Spinner / Loader**：900ms 一圈、1/3 弧、20% 轨道、圆头端点，30fps；Reduce Motion 停在起始姿态。
- **Skeleton**：2s 周期 1.0→0.5→1.0 呼吸，30fps；Reduce Motion 保持 1.0。
- **Collapse**：表头 30 高、左右 12、13/440、右侧 14px chevron；内容 12 内边距。
- **List / Tree / Table**：默认行 28（紧凑 24）；文字 13/440；选中统一 `accent_tint` 淡洗加主文字，不画重边框和选中竖条。`ListRow::neutral_selected(true)` 使用中性 `row_active` 淡洗，不铺 accent；普通列表/树选中仍使用 `accent_tint`。彩色只表达运行/等待状态。Tree / Table 行支持键盘：方向键移动行焦点并同步选中、Tree 的 Left / Right 折叠 / 展开、Enter / Space 激活，聚焦行画 2px 内焦点环；Table 可排序表头聚焦后 Enter / Space 切换排序方向，并通过 `selected` + `value` 暴露当前排序状态。
- **Scrollbar**：4px thumb / 8px gutter；Native egui 静止 4、悬停 6（`bar_width` 同时是命中区）；悬停只换 thumb 色为 `scrollbar_thumb_hover`，不画轨道背景。

## 5. 文档 Surface

- Markdown：正文 14/22.4；标题使用 600 字重；代码块 Mono 14/21。窄侧面板可用 `compact(true)`：正文 13/20、标题降一级并收紧段前距；首个标题不额外增加上间距。图片失败 / 离线占位使用 `surface_inset` + `border_subtle` 卡片（图标随失败类型变化），远程图片失败提供 small「重试加载图片」按钮。
- Code / Diff：行高与 UI 一致（默认 21）；语法色只从 `SyntaxPalette`；diff 增删用 `diff_add/diff_del`。
- Image：默认适应窗口；支持 10%–800% 缩放、拖拽平移、双击切换适应/原始；聚焦后可用 `+/-/=` 缩放、`0` 原始尺寸、`F` 适应与方向键平移；元信息使用 Caption，stage 使用 `surface_inset`。
- PDF / Word / Sheet / Slides：只读优先；页面 chrome、缩放、工具栏沿用同一套控件尺寸与字体。
- Word / Sheet / Slides 编辑工具栏统一使用 `ribbon_bar` / `ribbon_group`：28px 操作行 + 2px 间距 + 16px 组名行，组名 11/530 tertiary；Frame 横向 8、纵向 4，组间 1px hairline + 左右各 6 间距。直接动作、开关和菜单触发器都是 28×28 或标准 28 高控件。
- Ribbon 保持 BetterOffice 的分组语义；不可用操作必须真正禁用，已打开的编辑面板或已启用的格式使用选中态。宽度不足时整条 Ribbon 横向滚动并显示标准浮动滚动条，不裁掉末尾分组，也不另造一套溢出菜单。
- Office 顶部 Chrome 使用同一套响应式降级：面板窄于 768 时隐藏次要统计，搜索由图标展开，批注 / 备注 / 复制等文字动作保留同名图标按钮，避免控件互相覆盖。
- 文档表面不感知产品会话；编辑写回通过 host 的 `SavePolicy`。
- WebView：地址栏使用共享 TextInput，站点图标（HTTPS/HTTP/本地）在输入框内，提示朝上；导航/停止/复制/外部打开属于通用 chrome。注入脚本失败显示 Notice；`annotate.js` 的聚光灯 / 高亮过渡尊重 `prefers-reduced-motion`。
- 元素批注：选择模式在页面内画暗底 + 聚光灯 + 元素标签 + 顶部提示条；选中后页面保持压暗并高亮，IPC 回传 selector/文本/位置。面板内的批注卡片（元素徽标 + 快捷意图 + 多行输入 + 快捷键）与批注列表（序号、备注、悬停即时页面高亮、删除）属于通用 chrome；「填入输入框」交回 host，不感知产品会话。

## 6. 可访问性与 CJK

- 所有控件有可访问名称；图标按钮必须有 label；危险/成功不能只靠颜色。
- 键盘：Tab 顺序稳定（复合控件使用 roving focus）；方向键 / Home / End / Enter / Space 语义符合 WAI-ARIA；Escape 关闭浮层并归还焦点；输入框、菜单行、Select 选项与 ImageView 有清晰焦点环。分段控件和页签在鼠标点选后不画焦点环，Tab 或方向键聚焦时再画。
- CJK：Inter 永远带 CJK fallback；中文不使用 `mono`；截断使用省略号，不硬切半个字。
- 焦点环不能被裁切；滚动容器要为焦点环留出空间。自绘控件只在键盘输入模态下画焦点环，菜单/弹层内的方向键行焦点始终可见。

## 7. 准入与边界

- 新组件先判断是否通用：带会话、项目、Agent、模型、数据库语义的，进 danmo-work。
- 通用组件不得依赖产品 crate；Shell 件放 `danmo-shell-egui`；文档 Surface 放各自的 `danmo-*` crate。
- 不新增第二套颜色/字号/圆角常量；需要新值时先加进 `spec` 或 `Theme`。
- 组件必须同时提供：默认态、悬停态、按下态、焦点态、禁用态；有选中语义的补选中态。
- 新页面或新面板的排布先按 3.7 节检查层级、分组和窄宽度降级。

## 8. 验证

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo check -p web-demo --target wasm32-unknown-unknown`
- 键盘与动效：`cargo test -p danmo-ui-egui --test keyboard`、`cargo test -p component-gallery --test motion`。
- 视觉：`cargo test -p component-gallery --test preview_extra -- --ignored --nocapture`，再看 `target/preview-*.png`。
- 视觉变更后更新 a11y golden 与 kit 快照（`kit_diff` 覆盖 10 深色 + 8 浅色分区）。

## 9. 归属

- 视觉基准：Rust 参考实现（MIT；`office-preview` Apache-2.0）。
- 上游设计来源与完整声明见 `THIRD_PARTY_NOTICES.md`；本仓库不包含上游应用代码。
- Inter：SIL OFL 1.1。
- 完整声明见 `THIRD_PARTY_NOTICES.md`。