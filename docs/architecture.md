# 架构与实现说明

## 1. 依赖方向

```text
native-demo / web-demo
                │
                ▼
            danmo-ui (facade)
  ┌──────────┬────────────┬────────────┬────────────┬──────────┐
  ▼          ▼            ▼            ▼            ▼          ▼
shell-egui  markdown   code-view    image      webview    office
  │          │            │            │                     │
  │          └──────┬─────┴──────┬─────┘                     │
  │                 ▼            ▼                           │
  │         pdf / word / sheet / slides ◄──── betteroffice ─┘
  │                 │
  │                 ▼
  └───────► danmo-document-core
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
- `Typography`：caption 11 / nav 13 / body 13 / prose 14 / title 17 / display 20 / mono 14；Inter 440 / 530 / 600；11 pt 常规提示 / 描述文字用 `Theme::small_font()`。
- `Spacing`、`Radius`、`Motion`（`hover` / `press` / `fast` / `overlay` / `control` / `disclosure`，以及留给内建动画的 `normal` / `slow`）。
- `spec`：字号 / 字重、唯一的圆角刻度、控件几何与焦点环。
- `Elevation`：Raised / Floating / Modal 三级的双层阴影与 ring。

组件类型与尺寸以 [`design-system.md`](design-system.md) 和 `theme/spec.rs` 为准。视觉方向对齐 macOS 27 的结构与层级（见 [`design-research.md`](design-research.md)），字号与控件高度沿用最初的 Rust 参考实现（MIT，见 `THIRD_PARTY_NOTICES.md`），不直接对照 Web 版；本仓库不包含上游应用代码。

主题是数据：`danmo-ui-core/assets/theme.json` 提供系统蓝的 palette 与 light / dark token。默认主题是 `system-blue`（系统蓝），亮色与暗色各一套。token 可以是 `#rrggbbaa` 字面量，也可以引用 palette（`grey-1100`、`alpha-light-6`），首次读取时解析。

内置主题只有 `system-blue` / 「系统蓝」。`ThemeInfo::source_id` 与主题 id 相同。未知主题 id 回落到 `system-blue`。

`Theme::named(id, mode)` 把主题解析成 `Palette` 与圆角等度量；`all_themes()` / `theme_info(id)` 列出内置主题，`ThemeInfo::swatch(dark)` 给出五段预览色，供主题选择器使用。应用只需保存主题 id 与明暗模式，不依赖 CSS 变量。

`danmo_ui_egui::apply_theme(ctx, &theme)` 同时设置 egui 的 Dark/Light style 并写入 context，组件通过 `ThemeExt::danmo_theme()` 读取。`follow_system_theme` 可选地跟随系统亮暗；`window_active` 反映窗口是否处于活动状态。

字体安装：

- egui 默认字体不含中文；`fonts.rs` 加载系统 CJK 字体作为 Proportional / Monospace 的 fallback。
- 快捷键使用 ⌘ / ⇧ / ↑ 等符号，额外加载系统符号字体，避免缺字 panic。
- 不内嵌大型 CJK 字体，保持仓库体积；内置单色 Noto Emoji 子集作为各字体链的最后回退（egui 不能栅格化彩色 emoji 字体）。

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
- 表格渲染读取 pulldown-cmark 的列对齐信息，在固定列宽内按左 / 居中 / 右对齐排列表头与单元格，保留搜索命中与选区块几何。表头铺 `surface_inset`，底色限制在标题行内、不越过行间 hairline，不使用交替行底色。行内代码、标记和搜索高亮按 span 与行绘制连续色块，避免 CJK 字形盒把一段底色拆成单字方块。
- 脚注引用渲染为加粗脚注样式，脚注定义以 `[^label]` 前缀与 tertiary 文字色显示并保留内部段落；行内链接由 `layout_job` 记录字符区间（仅 http / https / mailto 可点击），渲染后按指针所在字符命中链接：悬停显示手型与 URL 提示，点击通过 `OpenUrl::new_tab` 打开，非安全协议不响应。数学公式开启 pulldown-cmark `ENABLE_MATH`，`math::to_unicode` 将常见 TeX 转为可读 Unicode（希腊字母 / 运算符 / 上下标 / 分数 / 根式 / 文本命令 / `\left` / `\right` / 矩阵换行，未知命令保留原文）；行内公式按正文 span 排版，块级公式在居中强调框内渲染并同样计入搜索命中与选区块。HTML 事件经轻量标签栈处理：`b / strong / i / em / u / ins / s / del / code / kbd / mark / a` 映射到 `SpanStyle` 并支持安全 @href` 链接校验，`br / img alt` 与常见实体解码生效；`script / style / noscript / iframe / object / svg / math` 跳过整段内容，未知标签忽略但保留文本；块级 HTML 在 `TagEnd::HtmlBlock` 刷新段落，不引入脚本执行或远程资源请求。
- 代码块提供语言标签与复制按钮，并复用 `danmo-code-view` 的共享高亮器（tree-sitter / 回退 tokenizer）按 `Theme.palette.syntax` 着色；未知 / `text` 语言保持基础文本色；搜索命中同样统计到全局匹配数并叠加高亮（当前匹配用强化背景并滚动定位），与语法着色按边界切分共存。
- 本地图片通过 `image` 解码并缓存为 egui 纹理；缺失 / 远程图片显示带说明的回退卡片。
- `MarkdownOptions::streaming` 会在渲染前补齐未闭合的代码 fence，并在末尾绘制光标；`selectable` 由独立的 `selection` 模型驱动：每个可选文本块记录渲染文本与 galley 几何，输入更新 `insertion_point` 与 `selection_state`（逻辑 `TextPosition { block, offset }` 的锚点 / 焦点），渲染自绘跨块选区高亮与折叠 IP 光标；支持跨块拖选、双击选词、三击选行、Shift 点击 / Shift+方向键扩展、⌘A 全选、⌘C / Event::Copy 复制与 Esc 清除，并提供 `selected_text` / `has_selection` / `selection_state` / `insertion_point` / `copy_selection` / `clear_selection` API；Workbench 工具条的复制 / 清除按钮可聚焦并由 Enter / Space 激活。
- `diff` / `patch` fence 按行着色（新增 / 删除 / hunk）；`mermaid` fence 解析 `flowchart LR|TD` / `graph` 的节点、`subgraph` 嵌套分组（带标题背景框）与 `-->` / `---` 边及标签（`-->|text|` / `-- text -->`）并自动布局，支持 `click <id> "url"` / `click <id> href "url"`（http / https / mailto）外链，节点以可聚焦 Link 角色暴露并支持鼠标 / Enter / Space 打开；支持 `classDef` / `:::class` / `class` / `style` 节点样式、`linkStyle default|index` 边样式（十六进制 / none 颜色、`stroke-width`、`stroke-dasharray` 虚线），非法或未知引用回退源码卡片；`sequenceDiagram` 支持 participant / actor、`->>` / `-->>` / `->` / `-->` 消息（含自调用）、`autonumber [start step]` 编号、`->>+` / `-->>-` 与 `activate` / `deactivate` 生命线激活条、Note 与 loop / alt / opt 等分组标签及 `click` 外链；`classDiagram` 支持类注解（`<<interface>>` 等显示在类名后）、类与成员列表、继承 / 实现 / 组合 / 聚合 / 关联 / 依赖关系与标签、`click` 外链及 `classDef` / `cssClass` / `style` 节点样式；`stateDiagram` / `stateDiagram-v2` 支持 `[*]` 起止伪状态、状态别名、带标签转移（含自转移）、`click` 外链及 `classDef` / `class` / `style` 节点样式；`erDiagram` 支持实体 / 属性块（含 PK / FK 标记）、实体关系（基数符号 `||` / `o|` / `}o` / `|{`、实线 / 虚线标识与关系标签）、`click` 外链及 `classDef` / `class` / `style` 实体样式；`pie` 支持标题、showData 选项与带百分比的图例；`gantt` 支持 title / dateFormat / section、done / active / crit / milestone 标记、`after` 依赖、时长（d / w / h / m / s）与显式结束日期；`mindmap` 支持缩进树、常见形状包装、`<br/>` 换行替换与 `::icon` / `:::class` 忽略；`timeline` 支持 title / section、多事件冒号分隔与续行、竖向脊柱与事件卡布局；`journey` 支持 section / 任务 / 1–5 评分点与角色图标；`quadrantChart` 支持标题、x/y 轴标签、四个象限标签与 `[x, y]` 数据点；`gitGraph` 支持 commit（id / tag / NORMAL / REVERSE / HIGHLIGHT）、branch / checkout / switch / merge 与多泳道连线；`sankey-beta` / `sankey` 支持 CSV 三元组、引号字段、正数值校验、分层节点列与宽度按流量缩放的贝塞尔流带；`block-beta` / `block` 支持 columns 网格、嵌套 block / end 容器、节点形状包装、`space` 占位、`:span` 跨列、`-->` / `---` 连线、`click` 外链与 `classDef` / `class` / `style` 节点样式；`requirementDiagram` 支持 requirement / functionalRequirement / interfaceRequirement / performanceRequirement / physicalRequirement / designConstraint / element 块与字段（id / text / risk / verifymethod / type），`A - label -> B` 关系按分层卡片布局并绘制带箭头的贝塞尔连线与关系标签，支持 `click` / `classDef` / `class` / `style`；`xychart-beta` / `xychart` 支持 title、x-axis 标签与轴标题、y-axis 标题与显式 / 自动数值范围、多条 bar 与 line 序列（可选引号名称）、刻度网格、图例、柱组与折线点渲染；`kanban` 支持缩进列 / 卡片（`id[Label]` 或无 id 的 `[Label]`，忽略 `@{...}` 元数据）、列头与横向列卡片布局，支持 `click` / `classDef` / `class` / `style` 与内联 `:::class`；`packet-beta` 支持 title、连续位区间 / 单 bit 字段与按位宽比例的换行字段卡片，支持对字段名使用 `click` / `classDef` / `class` / `style` 与内联 `:::class`；`architecture-beta` 支持 `group` / `service` / `junction` 与 `in group`、端口连线 `id:L -- R:id` / 默认左右端口 `-->`、分组容器与卡片 / 菱形节点布局，支持 `click` / `classDef` / `class` / `style`；`pie`（扇区标签 id）、`gantt`（任务 id）、`mindmap`（节点 id，支持 `:::class`）、`timeline`（周期 / 事件标签 id）、`journey`（分区 / 任务名 id）、`quadrantChart`（数据点名 id）、`gitGraph`（提交 id）与 `sankey-beta`（节点标签 id）同样支持 `click <id> "url"` / `href "url"` 外链与 `classDef` / `class` / `style` 节点样式（共享 `DiagramDirectives` 解析，带引号 id 支持空格，未知目标 / 重复点击 / 非法样式回退源码卡片）；其他语法回退为占位卡片并保留源码。
- 搜索对 ASCII 大小写不敏感、中文精确匹配；所有命中高亮，当前匹配使用强化背景，输入查询即定位到首个命中，`search_next` / `search_prev` 会滚动到所在块并切换当前高亮。
- 主题切换：Markdown、PDF、Word、Sheet 与 Slides 均在每帧读取 `danmo_ui_egui::theme(ctx)`，文档内容页保持纸张白底，外壳、工具栏、网格、选区与 Mermaid 图随设计主题重绘；每个表面与 Workbench 均有深色 / 浅色切换渲染回归测试；工具栏与状态文本统一走 `Theme` 字体角色，不写裸字号。
- 本地图片由 `image` 解码；远程图片通过 `MarkdownView::with_image_loader` 交给 Host，使用有界 LRU 纹理缓存（32 张 / 64 MiB，按 URL 复用而非按宽度分桶）和有界失败缓存（64 条）；加载失败或未配置加载器时显示占位卡片（按失败类型选择图标），远端失败提供「重试加载图片」按钮，Host 也可用 `clear_image_cache()` 主动失效缓存。

## 5. 代码视图

- `ropey` 保存文本缓冲，行级虚拟化只绘制可见行。
- 行号、选择区间、搜索高亮、复制快捷键均在手绘 canvas 中完成。
- 语法着色优先使用 tree-sitter（Rust / Go / TypeScript / Python / JSON）；无 grammar 时回退到单行 tokenizer。
- `Language` 从扩展名推断；未知语言退化为纯文本。
- 大文件不进行全量行布局，只对可见行创建 `LayoutJob`。
- 原地编辑：`CodeView` 提供 `begin_edit` / `cancel_edit` / `commit_edit` / `edit_buffer` / `edit_changed` API，编辑直接在当前离线画布内启用（`edit.rs` 处理编辑状态与输入），不切换到独立 `TextEdit`；保留行号栏、tree-sitter 语法着色、搜索高亮、自动换行与主题样式，自绘插入光标 / 选区与 IME 预编辑文本；支持字符 / Enter（按当前缩进与 `{` / `[` / `(` / Python·YAML `:` 自动增加一级缩进）/ Tab（多行选区批量缩进，单选区插入 4 空格）/ Shift+Tab 反缩进与 ⌘/ 行注释切换（Rust 等用 `//`，Python / Shell / TOML / YAML 用 `#`）、Alt+↑/↓ 上移 / 下移选中行、⌘D 向下复制选中行、⌘⇧K 删除选中行（均保持单步撤销并同步选区 / 光标）、⌘G 打开「跳转到行」条（1-based 行号输入 / 校验，滚动定位并选中预览行或把编辑光标放到行首）、`matching_brackets` 在光标处 / 前一位匹配 `() [] {}`（跨行嵌套扫描）并在画布以强调色高亮配对括号、输入 `()[]{}` 与引号 / 反引号自动成对居中定位且闭合符可跳过、Backspace 删除空配对，退格删除、方向键 / Home / End / 词首尾移动（含 Shift 扩展）、⌘A / ⌘C / ⌘X / ⌘V 与 ⌘Z / ⇧⌘Z 编辑历史；可访问角色为 `TextInput`（命名「源码编辑」并暴露当前文本值）；编辑期间 `source()` 保持原源码，`cancel_edit` 恢复原视图，`commit_edit` 写回并重新高亮，`set_source` 退出编辑态。

## 6. Diff

- `similar::TextDiff::from_lines` 生成操作序列。
- Replace 操作把删除行与插入行按序配对，供分栏视图对齐。
- 统一视图把 Replace 展开为「删除行 + 插入行」。
- 分栏视图左右两侧按最长行计算内容宽度，放在水平滚动区域，避免截断长行。
- 统计新增 / 删除行数；语法着色复用代码视图 tokenizer。

## 6.5 Code 与 Diff 交互

- Diff 的折叠是纯状态机：`gaps` 记录未修改段落的 (起点, 长度)，`folds` 记录 Folded{top,bottom} / Expanded；`visible()` 把折叠段渲染成"分隔条 + 上下文"，统一与分栏各有一份 gaps（Replace 配对让两者行号不同），折叠状态共享。
- 词级高亮只在 Replace 行对内部做二次 `TextDiff::from_words`，取首个到末个变更词的连续区间；两侧分别作为 `Overlays.emphasis` 传进 `line_job`。
- Code 搜索在 `set_search` 时物化全部命中，当前命中通过 `active_match` 索引，`next_match` / `prev_match` 负责滚动；渲染不再逐行重算。画布顶部查找条由 ⌘F / `open_search` 打开，输入即 `set_search`，显示 n/m 或「无匹配」并提供上一个 / 下一个（Enter / Shift+Enter / 按钮），Esc / 关闭按钮调用 `close_search` 清除高亮；`search_open` 供宿主同步状态；查找条提供「区分大小写」「全词匹配」切换（`search_case_sensitive` / `search_whole_word`），命中重算并同步作用于替换。编辑模式下查找条可展开「替换」控件，`replace_edit` 对当前命中或全部匹配做大小写不敏感替换，替换后刷新编辑缓冲 / 搜索命中 / 选区并作为单步撤销记录；非编辑模式禁用并提示先进入编辑。
- Code 的 `from_path` 捕获读取失败为 `LoadState::Failed`，二进制文件只给大小与空态，不把内容当文本渲染。

## 7. PDF Surface

- 页面旋转：`PdfView` 维护 0–3 档顺时针旋转，`rotate_cw` 清空纹理缓存；栅格化后按档位旋转 RGBA（奇偶档交换宽高），缩略图与页面尺寸按旋转后的纵横比计算；`rotate_norm` / `unrotate_norm` 统一转换 glyph quad、选区命中、链接批注与拖选坐标。
- 文档大纲：`PdfDocument::outline` 解析 catalog `/Outlines` 的嵌套 `First` / `Next` 书签链（带访问集合与深度 / 数量上限），通过共享 `destination_page` 解析 `/Dest`、`/A /GoTo /D` 的页对象引用 / 页索引 / 命名目标（catalog `/Dests` 与 `/Names /Dests` 名称树）为页码；工具栏「文档大纲」在侧栏打开大纲页签，缩略图 / 大纲可切换，条目按层级缩进并点击跳页。工具栏页码输入框接受 1..=总页数（Enter 或失焦）并调用 `scroll_to_page`，滚动后同步当前页；「复制全部文本」与 `PdfView::full_text` 把所有页面纯文本按页拼接，搜索框带可访问名称。

- `hayro` 在 CPU 上把页面栅格化为 RGBA，同时通过自定义 `Device` 采集 glyph。
- 页面按需渲染并缓存为 egui 纹理，只渲染视口内页面。
- 支持连续滚动、缩放 / 适应宽度 / 适合页面 / 原始大小、缩略图、文本搜索命中导航、几何选区与复制；页面 `/Annots` 中 `/Subtype /Link` 的外链（`/S /URI`）与内部跳转（`/Dest` 或 `/S /GoTo` 的 `/D` 页引用）按 `/Rect` 经页面初始变换映射到视图坐标，渲染为可聚焦 `Role::Link` 区域（URI 仅 http / https / mailto），悬停高亮并支持点击 / Enter / Space：外链在新标签页打开，内部目标解析为目标页对象并滚动跳页，且覆盖页面点击避免误清除选区；当前页按与视口重叠面积最大的页面判定。选区可跨页（`select_span` 与拖拽落到最近页面），双击按词选择（`select_word` / `word_range`）、Shift 点击保持锚点扩展（`extend_selection_to`），复制按页顺序以换行拼接。
- 文本层记录每个 glyph 的 `rect` / `quad` / 书写方向：`BDC` marked content 的 `/ActualText`（UTF-16BE / UTF-8 / Latin-1）会合并内部 glyph 边界并生成替换文本 glyph；按书写方向投影 glyph 边界分行（横排按基线、竖排按列、支持 RTL / 旋转 / 斜排与小角度弯曲文本并沿书写方向排序），行间距超阈值另起一行以保留并排栏；直线聚类片段若端点按局部书写方向延续（前向间隙小、横向偏移小、方向渐进旋转）会合并为单条 flow line，使大角度弧线 / 路径文字跨越 20° 聚类边界后仍沿路径顺序输出（闭环断一边保持无环）；行顺序使用保守 XY-cut（竖栏空隙优先、页眉 / 页脚等横向带拆分），选区按 quad 绘制，搜索在归一化文本上映射回 glyph 范围：折叠大小写、希腊 sigma、常见拉丁连字与软连字符，并连接行尾连字符断行；命中按全文档顺序逐个导航，当前命中使用强化背景并自动滚动到所在页。
- 文本层参考并移植自 PdfCraft 的 `pdfcraft-render`（MIT OR Apache-2.0），见 `THIRD_PARTY_NOTICES.md`。
- `SavePolicy = ReadOnly`。

## 8. Office Surface

三个 Office Surface 共用 [BetterOffice](https://github.com/openooxml/betteroffice)（Apache-2.0，纯 Rust 的 OOXML 引擎）作为底层：解析、样式继承、排版、公式计算与栅格化都由引擎完成，本仓库只做内容映射、交互与呈现。默认以只读预览呈现，用户编辑走引擎会话并由宿主通过 `save_bytes` 写回。引擎以原生 crate 运行，不引入 Chromium / OnlyOffice / Univer。

- **Word**：直接驱动 `docx-edit` / `docx-layout` / `docx-raster`：打开时**只排版一次**并保留整份文档的 display list，页数与每页尺寸直接从 `display_list.pages` 读到，不需要逐页试渲染；之后每页只做一次栅格化（不再重新排版），按可见区渲染并缓存为 egui 纹理。字体链由 `betteroffice-fonts` 的 Latin / Intl / CJK 打包字体解析，图片按 `word/_rels` 关系与 `scoped_image_key` 归集。文本模型（段落 / 标题 / 表格计数、全文复制）来自 facade 的 `paragraphs()` 与 `structure()`（关闭栅格特性，只做解析）；「批注与修订」侧栏按需创建 `EditSessionCore` 会话，通过 `list_comments` / `list_revisions` 读取 BetterOffice 解析后的批注正文与修订类型 / 作者 / 摘要，不手写 OOXML 解析。该管线移植自 BetterOffice 的 native viewer 与参考实现的 `crates/office-preview`（Apache-2.0）。
- **Sheet**：`betteroffice-xlsx` 以 `open_recalculated` 打开并重算公式，`export_structured` 返回稀疏单元格（A1、值、公式、引擎格式化后的显示文本），映射到虚拟网格；每次重载按单元格读取 `selection_formatting` 并缓存 `CellVisualStyle`（加粗 / 斜体 / 删除线 / 字号 / 文字色 / 填充 / 对齐），网格按缓存样式渲染（含垂直对齐与自动换行），功能区可修改字体（加粗 / 斜体 / 删除线）、字号、文字色、填充、水平 / 垂直对齐、自动换行、边框与扩展数字格式；公式栏显示公式，复制取格式化文本；「行列」组可插入 / 删除行列、冻结 / 取消冻结、设置或重置行高与列宽（`Op::SetRowHeight` / `Op::SetColWidth`）。选区是矩形（锚点 + 活动格，`SheetView::select_range` 可设置），`edit_cells` 一次写入多格（TSV 粘贴、清空选区），合并与行列操作走 `apply_ops` 的 `MergeCells` / `UnmergeCells` / `InsertRows` 等，均为一步撤销；「填充」菜单经 `Workbook::fill_selection` 调用引擎 `fill_range`，把选区首行向下或首列向右平铺并翻译相对公式（`$` 引用保持）；顶部「格式刷」菜单经 `Workbook::copy_format` / `apply_copied_format` 调用引擎 `capture_format` / `apply_format`，把源选区完整格式平铺应用到目标选区并可清除剪贴板；「清除选区格式」经 `clear_formatting` 在一次 `apply_ops` 中清除全部样式属性并将数字格式恢复自动，保留值 / 公式且可撤销；「排序」菜单经 `Workbook::sort_range` 按活动列重排选区行（升序 / 降序，数值 / 文本 / 布尔分组且空值置后），以一次 `apply_ops` 的 `SetCell` 搬移单元格值、公式与样式并用 `translate_formula` 翻译随行移动公式的相对引用，合并单元格 / 超链接 / 数组公式区域拒绝操作；「列宽」菜单的「自动调整列宽」经 `Workbook::autofit_columns` 按每列最长显示文本估算宽度（CJK 双宽、8–80 字符）并一次写入所有 `SetColWidth`；命名区域经 `Workbook::defined_names` 读取模型定义，`define_name` / `define_range_name` 以 `SetDefinedName` 定义工作簿或工作表作用域名称（选区引用生成 `$A$1:$B$2` 绝对范围并为特殊表名加引号），`delete_name` 经 `DeleteDefinedName` 移除并触发重算，「工作表」菜单的「命名区域…」编辑条支持输入名称、定义选区名称、列出与删除；自动筛选经 `Workbook::set_auto_filter` 写回 `SetAutoFilter`（`None` 取消），`reload` 从模型缓存 `Sheet::auto_filter`，网格在筛选首行对应列绘制下拉三角指示，「插入或删除行列」菜单可启用或取消。顶部「查找」/ ⌘F 打开查找条，`Workbook::search_text` 跨表大小写不敏感搜索并返回单元格地址，命中格以警告底色高亮，n/m 计数与上一个 / 下一个（Enter / Shift+Enter）切换工作表 / 选区并滚动定位；查找条同时提供「替换为」「替换当前 / 全部替换」，`replace_in_cell` / `replace_all` 只替换文本单元格（跳过公式单元格），按表分组批量 `edit_cells` 写回并支持撤销；`search_text_case` 与 `replace_in_cell_case` / `replace_all_case` 支持区分大小写，查找条提供「区分大小写」选中态切换并刷新命中。顶部「工作表」菜单支持新建 / 重命名 / 左移 / 右移 / 删除工作表（`add_sheet` / `rename_sheet` / `move_sheet` / `delete_sheet`，校验空名 / 重复 / 非法字符与至少保留一个表）；单元格超链接经 `Workbook::set_hyperlink` / `remove_hyperlink` 写回 `SetHyperlink` / `RemoveHyperlink`，`reload` 从导出读取 `SheetHyperlink` 缓存，网格以强调色下划线绘制并支持 ⌘ 点击打开（仅 http / https / mailto），「编辑」组「超链接」开关打开链接条（可选链接文字 / 链接地址 / 插入 / 移除）。条件格式经 `Workbook::add_conditional_format` 写入引擎 `AddConditionalFormat`（cellIs：大于 / 小于 / 大于等于 / 小于等于 / 等于 / 不等于 / 介于），`reload` 从模型读取规则缓存到 `SheetConditionalFormat`，`Sheet::cell_style` 按优先级把命中的填充 / 文字色 / 加粗叠加到基础样式，网格与冻结覆盖层统一按最终样式绘制；「条件格式」开关打开条件条（操作符菜单、条件值、颜色预设、应用 / 清除），`clear_conditional_formats` 一次移除整表规则并进入撤销历史；`remove_conditional_format` 按规则 id 经 `RemoveConditionalFormat` 移除单条规则并重新加载缓存，条件条列出当前 cellIs 规则（操作符 / 条件值 / 区域）与逐条删除按钮。
- **Slides**：`betteroffice-pptx` 的 `snapshot()` 提供幻灯片文本、演讲者备注与批注（`comments` 映射到幻灯片序号），`render_png` 逐页栅格化，缩略图与画布共用纹理缓存；底部备注面板可编辑当前页备注，保存走 `set_slide_notes`；工具栏「批注」打开右侧批注面板显示当前页批注（作者 / 正文 / 已解决状态），可经引擎 `set_comment_status` 标记已解决 / 重新打开、`remove_comment` 删除（主批注连同回复一起清理），或经 `reply_to_comment` 在当前主批注下写入带 `parent_id` 的回复（拒绝嵌套回复，面板按主批注归组并缩进显示，提供内联回复输入与取消）；新增批注或回复时若 deck 为 legacy 批注格式会自动切到 modern 以支持解决状态。

渲染按需：打开时付一次排版成本，滚动到可见页时每帧最多栅格化一页，纹理按 (页, 缩放) 缓存并限制在 32 张。

### 编辑

三个 Surface 都直接接引擎的编辑会话，UI 只做选区、输入与重渲染：

- **Word**：点击页面时按 display list 中 glyph run 的 `block_key`（`body:pN`，有 `w14:paraId` 时优先用它）定位段落，提交走 `replace_paragraph_text_at`，保存后用同一管线重新排版（页数可能变化，纹理缓存整体失效）；段落编辑器捕获光标选区，功能区字体操作在存在选区时经 `format_range` 按字符边界拆分 run 后应用加粗 / 斜体 / 下划线 / 删除线 / 字号 / 颜色，无选区时保持段落级格式；审阅面板可为选中段落写入批注（`add_comment` 在 DOCX 模型插入 comment range / reference 与批注正文，保存后重载），并通过 `set_comment_resolved` 切换 done / status、`delete_comment` 删除批注与直接回复并清理 comment range / reference 锚点、`edit_comment` 替换正文、`reply_to_comment` 写入带 `parent_id` 的回复批注；读取时通过 `seed_comment_metadata_json` 把模型中的作者 / 日期 / 状态 / 正文注入 BetterOffice 编辑会话后由 `list_comments` 解析；审阅面板的修订卡片提供接受 / 拒绝按钮，`resolve_revision` 在模型上解包或移除 tracked inline、按接受 / 拒绝恢复或保留 run / 段落属性更改后保存重排；历史由 `WordDocument` 保存最多 64 步快照（所有模型写回后经 `reload` 记录），功能区撤销 / 恢复按钮与 ⌘Z / ⇧⌘Z 调用 `undo` / `redo`；段落间距（`set_paragraph_spacing`）、行距（`set_paragraph_line_spacing`）、左缩进增减（`adjust_paragraph_indent`）、完整段落缩进（`paragraph_indent` / `set_paragraph_indent` 写回 left / right / firstLine 与 hanging 并清除字符缩进覆盖）以及分页控制（`set_paragraph_keep_with_next` / `set_paragraph_keep_lines_together` / `set_paragraph_widow_control` 写入 `keepNext` / `keepLines` / `widowControl`）、自定义制表位（`paragraph_tab_stops` / `set_paragraph_tab_stops` 写入 `tabs`，支持左 / 居中 / 右 / 小数点对齐与点线 / 虚线 / 下划线引导符，按位置排序并限制数量与范围）直接写回 `ParagraphFormatting` 后重新排版，功能区「段落」组提供行距 / 段间距 / 缩进菜单（含首行 / 悬挂 / 右缩进预设、清除与制表位预设 / 清除）与分页控制切换；顶部「标题大纲」菜单由 `WordDocument::headings()` 列出带级别标题，点击选中对应段落并滚动到所在页；功能区「插入」组提供超链接条，`insert_hyperlink_paragraph` 插入含 `w:hyperlink` 的新段落（`sanitize_href` 校验协议，保存时自动生成关系并重排）；「段落操作」菜单可套用项目符号 / 编号列表或取消列表，`set_paragraph_list` 复用已有编号定义或创建 9 级内置 bullet / decimal 定义（逐级符号 / `%1`–`%9` 与缩进），并在保存后回写 `word/numbering.xml`；`paragraph_list_level` / `set_paragraph_list_level` 读取 / 设置 0–8 级并与「增加 / 降低列表级别」菜单联动；「段落操作」菜单提供上移 / 下移正文段落（`move_paragraph` 交换相邻正文块）与段前分页（`set_paragraph_page_break_before` 写回 `page_break_before`）；「页面设置」菜单经 `page_setup` / `paper_size` / `set_page_orientation` / `set_page_size` / `set_page_margins` 在所有 section 上切换 A3 / A4 / A5 / Letter / Legal 纸张尺寸（保持当前方向）与四边边距（保存重排、可撤销）；搜索支持工具栏「替换」开关打开替换条（`replace_in_paragraph` / `replace_all` 按字符大小写不敏感替换，`replace_all` 遍历匹配段落一次保存重排并刷新搜索命中）；搜索基于段落文本模型进行大小写不敏感匹配，`page_of_paragraph_key` 反查段落所在页并滚动定位；段落级格式化经模型 `TextFormatting` 写回加粗 / 斜体 / 下划线 / 删除线 / 字号 / 文字颜色 / 对齐，⌘U 快捷切换下划线；「表格」菜单插入 2×2 / 3×3 / 4×4 空表格块并重新排版；「表格行列」菜单定位选中段落所在表格行列（`table_cell_of_paragraph`），通过模型 `insert_table_row` / `delete_table_row` / `insert_table_column` / `delete_table_column` 插入或删除行列并重新排版，另有「删除当前表格」经 `delete_table` 递归移除顶层 / 嵌套表格并支持撤销；单元格合并经 `merge_table_cells_right`（`gridSpan` + 拼接文本）、`merge_table_cells_down`（`vMerge restart / continue` + 下方文本并入顶部）与 `split_table_cell`（拆出空单元格 / 清除纵向合并链）写回模型，`table_dimensions` 按 `gridSpan` 求和计算列数。「表格样式」菜单经 `set_table_cell_shading` / `table_cell_fill` 写回单元格底纹与清除，`set_table_cell_vertical_align` 设置顶端 / 居中 / 底端对齐，`set_table_borders` 写入所有 / 外 / 无边框预设，`set_table_header_row` 标记 / 取消首行重复表头并同步 table look，均经模型保存重排并进入撤销历史。「表格布局」菜单经 `set_table_row_height` / `clear_table_row_height` 写入行高（`trHeight` / `hRule` 最小或固定，4–400 pt）、`set_table_row_cant_split` 写回 `cantSplit`、`set_table_cell_margin` 写入单元格 `tcMar` 四边统一内边距（0–72 pt）或清除，`set_table_cell_text_direction` 写入 / 清除单元格 `textDirection`（`tbRl` 顺时针 / `btLr` 逆时针），布局按 90° 旋转排版，`set_table_alignment` / `set_table_layout` 写入表级 `justification` 与 `layout`；`table_column_widths` / `table_width` 读取列宽与总宽，`set_table_column_width` / `adjust_table_column_width` / `distribute_table_columns` 写回 `column_widths`（`tblGrid`）、各单元格 `width`（`tcW`，按 `gridSpan` 汇总跨列宽度）与表级 `width`（`tblW`），「表格行列」菜单提供当前列加宽 / 缩窄 24 pt 与平均分布列宽；「段落操作」菜单的「从右到左排版 / 恢复从左到右」经 `set_paragraph_bidi` 写入 / 清除段落 `bidi` 与全部 run 的 `rtl`。功能区「插入」组的「图片」按钮在宿主通过 `WordView::with_image_picker` 提供字节时启用：`insert_image_paragraph` 按图片原始宽高比缩放到页面内（最大 420×520 px），构造含 `RunContent::Drawing` 的内联图片段落并编码为 data URL；引擎保存时为 `rId` 分配 `word/media/imageN` 与关系，重新打开后 `image_count` / 页面渲染均可读，且进入撤销历史。「页眉页脚」菜单打开编辑条，`set_header_text` / `set_footer_text` 在当前模型查找或创建 `hdr_ftr_type=default` 的 `HeaderFooter` 部件与文档关系（`headerN.xml` / `footerN.xml`），并把 `StoryReference` 写入各 section 属性后保存重排；`set_first_page_header_text` / `set_first_page_footer_text` 写入 `first` 类型部件并打开各 section 的 `titlePg`，`set_title_page` 切换首页不同；`header_text` / `footer_text` 与 `first_page_header_text` / `first_page_footer_text` 按最终 section 的 `header_references` / `footer_references` 关系 ID 解析对应部件文本，重建文档后保留默认与首页页眉页脚部件与页面渲染；`set_even_page_header_text` / `set_even_page_footer_text` 写入 `even` 类型部件并打开 `evenAndOddHeaders`，`even_page_header_text` / `even_page_footer_text` 按 `even` 引用解析，`set_even_odd_headers` 切换开关，「页眉页脚」菜单提供编辑与关闭。「水印」菜单经 `set_watermark_text` / `clear_watermark` 在默认页眉写入对角半透明 `Watermark::Text` 并随页眉保存；`WordEngine::open` 的 `region_request` 从 `header_entries` 收集 `headerWatermarks`（附带 `watermark_box`）传入布局，渲染时作为页面水印绘制。「分栏」菜单经 `set_section_columns` 写入各 section 的 `column_count`（1–4）、`equal_width` 并清除自定义列定义，保存重排后按等宽多栏流动；`section_column_spacing` / `set_section_column_spacing` 写入 `column_space`（0–288 pt），`section_column_separator` / `set_section_column_separator` 写入 `separator` 控制栏间竖线，菜单提供 18 / 36 / 54 pt 间距预设与分隔线切换。字体组「字体与字号」菜单经 `font_family` / `set_paragraph_font_family` 与 `character_spacing` / `set_paragraph_character_spacing` 为 run 写入字体族（ascii / hAnsi / eastAsia / cs）、字符间距与字号预设并支持选区级分流；「段落操作」另提供两端对齐 / 分散对齐，`set_table_cell_borders` 写入单元格四边 / 下边框预设；「高亮颜色」「上下标」菜单通过 `format_range` 的 `highlight`（run shading）、`baseline`（`vert_align`）、`caps`（`small_caps` / `all_caps`）与 `hidden` 作用于选区或整段，`paragraph_caps` / `set_paragraph_caps` 与 `paragraph_hidden` / `set_paragraph_hidden` 提供整段读写；「段落样式」菜单经 `paragraph_styles` 读取文档样式并动态追加文档自有段落样式；段落组「段落底纹」「段落边框」写入 `ParagraphFormatting` 的 `shading` / `borders`，均经模型保存重排并进入撤销历史。「页面边框」菜单经 `set_page_border` 写入 section `PageBorders`（细 / 粗单线框或清除），随保存重开保留并重新栅格化。「页码」菜单经 `set_footer_page_number` 在默认页脚生成居中段落与 `SimpleField` 域（`PAGE` / `NUMPAGES`），支持数字、`1 / N` 与中文「第 X 页 / 共 Y 页」三种样式；`footer_page_number` 读取域类型与样式，`clear_footer_page_number` 移除并清空页脚，布局按每页上下文解析域结果；`page_number_format` / `set_page_number_format`（decimal / lowerRoman / upperRoman / lowerLetter / upperLetter）与 `page_number_start` / `set_page_number_start`（1–32767 或清除）写回各 section 的 `pgNumType`，`section_vertical_alignment` / `set_section_vertical_alignment` 写回 `vAlign`（顶 / 居中 / 底 / 两端），「页码」与「页面设置」菜单提供对应预设。「段落操作」菜单的「插入脚注 / 插入尾注」经 `insert_footnote` / `insert_endnote` 在选中段落末尾追加 `FootnoteRef` / `EndnoteRef` run、按 id 递增写入 `footnotes` / `endnotes` 注模型并自动补齐部件关系与 separator / continuationSeparator 注（部件首次创建时同时写入标准分隔符）；`notes` 按类型读取注释文本，`set_note_text` 重建注内容并清除 verbatim 缓存，`delete_note` 同步移除正文中的引用 run 与注条目，均保存重排并进入撤销历史；注释编辑条列出当前类型注释并支持内联编辑 / 删除。
- **Sheet**：单元格编辑走 `edit_cell`（公式以 `=` 开头），引擎重算并返回变更；撤销 / 重做走 `undo` / `redo`，每次变更后重新导出稀疏单元格刷新缓存。几何（`cell_rect`）与行 / 列命中（二分查找）都来自引擎。
- **Slides**：画布点击走 `hit_test` 取形状，找到其 text story，提交走 `set_story_paragraphs`：`set_story_lines` 对幸存段落复用原 run 样式并用字符前后缀 diff 为编辑区间映射原样式，新增段落继承末段样式，保留各段项目符号与对齐；同时提供 `insert_paragraph_break` / `delete_paragraph_break` 按 UTF-16 偏移拆分段落 / 合并段落并刷新快照，随后重渲染该页。功能区（按 BetterOffice / Office 的分组样式）提供 `add_shape` / `add_text_box`（拖拽出矩形，EMU = px × 9525）、`remove_shape`、`format_text`（加粗 / 斜体 / 下划线 / 删除线 / 字号预设与增减 / 文字颜色 / 上标 - 下标）、`set_paragraph_alignment`、`set_shape_fill` / `set_shape_stroke`（边框颜色与 1 / 2 磅粗细，读取引擎当前描边）、`arrange_shape` / `arrange_shape_step`（置顶 / 置底与上移 / 下移一层）、`align_shape`（按幻灯片边界对齐选中形状）与 `set_slide_background`（主题色纯色背景 / 恢复默认）；形状「排列」菜单追加形状参数预设，`shape_geometry` / `shape_adjustments` 读取预设几何与调整值，`set_shape_adjustments` 经引擎 `set_shape_adjust` 应用圆角矩形（`adj`）/ 五角星（`adj`）/ 右箭头（`adj1` / `adj2`）/ 三角形（`adj`）/ 燕尾形（`adj`）预设；功能区「幻灯片」组提供「幻灯片设置」菜单（同一菜单列出 deck 版式与背景填充选项），`Presentation::slide_layouts` / `current_layout` 读取 deck 版式与当前版式路径，`set_slide_layout` 按占位符类型 / 索引匹配源形状与目标版式占位符（`Placeholder::matches`）并调用引擎切换版式后刷新快照与纹理；功能区「幻灯片」组提供新建 / 复制 / 删除幻灯片，复制图形保留填充、描边与文本框文字（`ShapeClip.text` / `paste_shape`），文字编辑器支持选区加粗 / 斜体 / 下划线 / 删除线 / 文字颜色；功能区「文本」组提供「项目符号」开关，`set_story_bullets` 保留段落对齐与 run 样式批量写入 `bullet`（识别引擎 none 状态）；功能区「表格」组提供「表格行列」菜单，经 `insert_table_row` / `delete_table_row` / `insert_table_column` / `delete_table_column` 在选中表格的当前单元格上方 / 下方或左侧 / 右侧插入行列或删除行列（保留至少一行一列），`table_cell_at` / `shape_at` 将命中 story 映射到单元格，双击单元格可直接编辑其文本，`insert_table_column_copy_width` 支持经 `TableColumnWidth::Copy` 按原列宽复制插入左右新列；顶部「搜索幻灯片」按钮打开搜索框，经 `Presentation::search_text` 遍历全部幻灯片形状文本（大小写不敏感），显示 n/m 计数并支持上一个 / 下一个命中，跳转时切换当前页并选中命中形状；搜索区的「替换」开关展开替换为输入与替换 / 全部替换按钮，`Presentation::replace_in_story` / `replace_all` 按 UTF-16 无关的字符大小写不敏感替换 run 文本并保留段落对齐、项目符号与 run 级样式，替换后刷新快照与搜索命中；历史走引擎的 `undo` / `redo`。

常用操作：快捷键在 Surface 内统一处理，输入框聚焦时让位给文本编辑（`egui_wants_keyboard_input`）。表格的 ⌘C / ⌘V 走系统剪贴板的文本（粘贴事件取第一行、按单元格输入解析），幻灯片复制的是引擎快照里的预设几何 + 矩形 + 解析后的填充色，粘贴即 `add_shape` 偏移 24px；删除、撤销、恢复、复制幻灯片都直接调引擎。

写回策略：三个 Surface 暴露 `save_bytes()`，自身从不写文件；`SavePolicy` 默认 `Editable`，宿主可把某个文档降为 `SaveCopyOnly` / `ReadOnly`，UI 与能力声明都按策略收敛。

## 9. 组件层

基础控件覆盖按钮、图标按钮、文本 / 数字输入、勾选 / 勾选组 / 单选组、开关、下拉、分段、页签（Tabs / PillTabs / SectionTabs）、滑块、RangeSlider、ColorPicker、DateTimeField、Toolbar、Card、Collapse、ActionCard、列表、树、虚拟化树、虚拟表格、虚拟列表、分栏、Stack、Row / Col 响应式栅格、StatusChip、Skeleton、ImageView / FrameView、图表（BarChart / LineChart / Sparkline / StackedBarChart）等。

应用外壳（AppBar / Tooltip / Drawer / Dialog / ToastHost / Menu）与页签体系已补齐。Agent 工作流原语与页面组合（MessageBubble / Composer / ToolCard）属于产品 UI，位于 `danmo-work/native`。StatusChip 与 FrameView 是通用共享原语（产品状态条与实时帧舞台）；具体产品语义留在 danmo-work。

## 10. 动效与强调色

`danmo-ui-core::theme::Motion` 是时长单一来源：`hover` 100ms、`press` 80ms、`fast` 100ms、`overlay` 140ms、`control` 160ms、`disclosure` 180ms。`normal` / `slow` 只留给 egui 内建动画和兼容别名。角色与控件归属见 [`design-system.md`](design-system.md) 第 3.6 节。`danmo-ui-core::motion` 提供临界阻尼弹簧预设：`SNAPPY`（指示器滑动、抽屉默认）、`SMOOTH`（进度）、`GENTLE`（大表面，默认不用），以及 `SpringSpec` / `SpringState` 半隐式 Euler 积分。`BOUNCY` 保留但不用于产品控件。

`danmo_ui_egui::motion` 提供 `ease_bool` / `hover` / `press` / `toggle` / `appear` / `forget` / `spring` / `spring_bool` / `pulse_dot`，状态存在 `Context` 中；设置 `set_reduce_motion(ctx, true)` 或环境变量 `DANMO_REDUCE_MOTION=1` 时所有缓动、弹簧、旋转和脉冲立即落到目标值且不请求重绘。动效只作用于 opacity、颜色与位移，不做弹跳；Loader / Skeleton / TextShimmer 以 30fps 采样。交互合同见设计规范第 3.8 节。

强调色直接取主题的 `text-text-accent`；pressed 在 OKLCH 空间下调亮度，`accent_text`、`accent_fill`、`accent_tint` 与 on-accent 文字来自主题 token，其余半透明派生色由 accent 生成；语义徽标用 `Palette::ink_on(fill)` 按相对亮度选前景，中性面与语义色全部来自主题 token。

## 11. 应用外壳

`AppBar` 提供全宽标题栏：leading 插槽、标题 / 副标题、右侧动作区，底部分隔线；高度与内边距来自组件常量，颜色来自 theme。`ToolbarGroup` 把相关图标按钮收进同一个容器。

`Tooltip` 挂在任意 `Response` 上，复用 egui 的悬停延迟与定位，文本、快捷键提示和最大宽度由设计系统控制。

`Drawer` 是覆盖式侧栏：scrim 遮罩、按 `Motion::normal` 滑入、Esc / 遮罩 / 关闭按钮三种收起方式。它从 `Context` 渲染，调用方在 update 循环里传入 `&mut bool`，内容与 Dialog 一样是任意 `Ui`；抽屉面板设为 egui 顶层 modal layer，阻止底层控件接收指针与 Tab 焦点，打开时聚焦关闭按钮并在完全收起后恢复先前焦点；`Dialog` / `confirm` 基于 egui Modal，同样在打开时聚焦关闭按钮、Tab 循环留在对话框内，并在关闭后恢复先前焦点。

三个组件都不感知会话、项目或 Agent，只消费 theme 与调用方状态。

导航页签分三档：`Tabs` 用于常规页签，`PillTabs` 用于紧凑的工作区切换（可带图标与计数），`SectionTabs` 用于页面内分区（全宽基线 + 强调色下划线）。`CountBadge` 以覆盖方式挂在内容右上角，数字超过上限显示 `99+`，为零时默认隐藏。

## 12. WebView（原生）

`danmo-webview` 用 wry 在窗口里嵌一个平台 WebView：

- egui 侧用 `egui::EmbeddedView` 占住矩形，矩形随布局进入 `PlatformOutput::embedded_views`；
- 宿主在 `eframe::App::output_hook` 里调用 `WebViewPanel::sync(window, ctx, output)`，首次用 `Frame::embedded_views()`（实现 `HasWindowHandle`）`build_as_child` 创建子视图，之后每帧 `set_bounds` / `set_visible`；
- 工具栏把导航放在 leading、地址栏放在中间、查找 / 批注 / 「浏览器操作」放在 trailing；地址栏、站点图标（HTTPS / HTTP / 本地）、后退 / 前进 / 刷新由组件自身处理，⌘L 聚焦地址，页面加载完成由 wry 的 page-load 回调写回地址栏与历史；加载中工具栏下沿显示进度线。egui 有弹层打开时自动隐藏 WebView，避免原生子视图压住菜单；地址规范化（缺协议补 `https://`、本地路径转 `file://`、拒绝 `javascript:` / `vbscript:`）有单测；注入脚本失败会显示 Notice，不再静默吞错；`zoom` / `set_zoom` 将页面缩放限制在 50%–300%，「浏览器操作」菜单提供放大 / 缩小 / 重置并在创建视图后同步 wry `zoom`，同一菜单提供「打印页面」，经 wry `print()` 打开平台打印对话框并提示结果；页面内查找支持「Aa」大小写敏感切换（切换后重新查询并刷新计数）；查找经 `find.js` 遍历正文文本节点（跳过 script / style / 表单控件）包 mark 高亮，`evaluate_script_with_callback` 回传当前 / 总命中数并唤醒重绘，支持 ⌘F / 工具栏打开、n/m 计数、上一个 / 下一个、Enter / Shift+Enter 与 Esc 关闭，关闭 / 空查询恢复原 DOM 文本节点；
- 浏览器策略：页面内导航拦截 `javascript:` / `vbscript:` 等危险协议并显示 Notice；`window.open` / `target=_blank` 新窗口请求仅将 http / https / mailto 交给系统浏览器新标签页，其余记录拦截提示；下载开始 / 完成 / 失败通过 `BrowserEvents` 显示主题化 Notice；错误状态以 EmptyState 失败页呈现，提供「重试加载」与「在系统浏览器中打开」，同时隐藏原生子视图；
- 贴在原生子视图上方的 chrome 用 `Tooltip::above()` / `IconButton::tooltip_above()` / `MenuButton::tooltip_above()`；
- 元素批注：注入 `annotate.js`（暗底聚光灯 + 元素标签 + 顶部提示条），选中后回传 selector / 文本 / 页面坐标；面板内提供批注卡片（元素徽标、快捷意图、多行输入）。「保存批注」后继续选择下一个元素；「填入输入框」保存当前批注并经 `take_send_request()` 把整理好的修改请求交给 host。批注列表可悬停回看、删除、继续选择，主操作同样是「填入输入框」。提示词包含选择器、标签、可见文本和备注。页面内过渡在 `prefers-reduced-motion` 下关闭；
- 该 crate 只在桌面目标构建；Linux 需要 webkit2gtk 开发包，wasm 演示不依赖它；
- `native-demo` 把 `WebViewPanel` 作为独立页面：侧栏 / 命令面板可打开，原生视图由 `App::output_hook` 同步；无窗口的 kittest 预览只画占位框与地址栏。

## 13. Web 演示

`examples/web-demo` 使用 `wasm32-unknown-unknown` + `eframe`（glow/WebGL2）提供浏览器预览。它的库部分提供与 `native-demo` 共用的半透明侧栏外壳和组件画廊，只依赖 `danmo-ui-core`、`danmo-ui-egui` 与 `danmo-shell-egui`，因此不引入 PDF、Office、tree-sitter 和文件系统依赖。字体使用按需裁剪的 Noto Sans SC 子集（OFL），避免浏览器端依赖系统字体。

该演示不改变 Native 桌面形态：桌面仍使用 eframe + wgpu，正常启动不加载 Chromium。分区、主题与明暗可通过查询参数深链接（`?section=tokens&theme=system-blue&mode=light`），主题 id 与 `all_themes()` 一致。

## 14. Shell 组件

Agent 工作流原语（MessageBubble、Composer、ToolCard）与页面组合（会话侧栏、Agent Stream）位于 `danmo-work/native`，不放进本仓库。

`Row` / `ColSpan`：24 栏栅格，支持 `sm/md/lg/xl` 断点（768 / 992 / 1200 / 1920），按可用宽度解析 span 并自动换行。

`PrefPane`：带标题与说明的偏好分组容器；`inspector_empty` / `inspector_stack` 补齐 Inspector 的空态与紧凑分组。

`Inspector`：右栏标题、副标题、可折叠 section（状态存入 egui memory），并提供 `inspector_kv` / `inspector_list` / `inspector_callout` 组合件。
- `PrefForm`：两列表单，label / description / control，`PrefFormState::dirty` 聚合变更。
- `CommandPalette`：模糊评分、分类、快捷键展示、↑↓ / Enter / Esc、点击背景关闭；打开时自动聚焦搜索框，基于 egui Modal 拦截底层 Tab / 指针，Esc 或执行命令后恢复先前焦点。

## 15. 可访问性与测试

- 所有可交互自定义组件调用 `Response::widget_info` 或 `accessible_name`，保证屏幕阅读器与 kittest 查询可用。
- 复合控件键盘：Tabs / PillTabs / SectionTabs 与 Segmented 使用 roving focus（只有选中项可 Tab 聚焦，方向键 / Home / End 切换并把焦点带到新项）；Select 触发器 Enter / Space 打开、方向键移动行焦点、Enter / Space 选择、Esc 关闭并把焦点还给触发器；ImageView 聚焦后支持 +/- 缩放、0 / F 切换原始 / 适应、方向键平移；SplitPane 分割条暴露 `Role::Splitter`，聚焦后方向键 ±24px、Shift+方向键 ±8px、Home / End 到最小 / 最大；Tree / Table 行方向键移动焦点并同步选中、Tree Left / Right 折叠展开、Enter / Space 激活，Table 排序表头暴露 selected + 升/降序值；所有 `Sense::click` 控件天然支持聚焦后 Enter / Space 激活。
- 图表通过 `Role::Image` 暴露可访问摘要（类型、序列名、数据点数、最大值）；StackedBarChart 同时渲染系列图例。
- kittest 测试覆盖按钮、命令面板、主题切换、搜索、键盘导航（`tests/keyboard.rs`）与 widget 级动效 / Reduce Motion（native-demo `tests/motion.rs`）；a11y golden 覆盖全部 10 个 Gallery 分区。
- 预览测试标记为 `#[ignore]`，手动渲染 PNG 用于视觉评审，避免无 GPU 的 CI 失败；`kit_diff` 快照覆盖全部 10 个分区以及浅色主题的 8 个分区。

## 16. 性能与回归

- `Table`、`TreeState::show_virtual` 与 `virtual_list` 都按固定行高（row pitch）只布局可见窗口；`virtual_list` 直接由滚动偏移计算可见行范围，内容高度用空白补齐，避免大列表的逐行测量。
- 滚动条由 theme 统一设置：浮动宽度、handle 最小长度、透明度与 `scrollbar_thumb` / `scrollbar_thumb_hover` 色板。
- `tests/a11y_golden.rs` 把每个 Gallery 分区的 AccessKit 树（role / label / value / selected）与 `tests/a11y/golden/*.json` 对拍，默认在 CI 运行；`UPDATE_A11Y_GOLDEN=1` 更新。
- `tests/kit_diff.rs` 渲染固定分区并与 `tests/kit/*.png` 做像素对拍（容差 8/255，差异上限 0.2%）；需要 GPU，标记为 `#[ignore]`，用 `UPDATE_KIT_SNAPSHOTS=1` 更新基线。

## 17. 已知边界

- Code 已支持字符级选择与行号栏整行选择；Markdown 提供独立选区模型（插入点光标、锚点 / 焦点状态）、跨块字符级选择、双击选词 / 三击选行、Shift 扩展、键盘全选 / 复制 / 清除与工具条键盘可达；PDF 已支持 glyph 级选区。
- 未做 Windows / Linux 中文 IME 真机矩阵，只保留设备测试入口。
- PDF 文本层已支持 `/ActualText` 替换、按书写方向投影分行（含竖排 / RTL / 旋转斜排）、大角度弧线 / 路径文字片段 flow 合并排序、多栏 / 页眉页脚 XY-cut 阅读顺序、连字 / 行尾连字符搜索归一化与跨页选区，仍待真实语料回归；Word / Sheet / Slides 已支持基础编辑（段落 / 单元格 / 形状与文字），Word 支持段落级字号 / 颜色 / 下划线 / 删除线、run 级选区格式、批注写入与批注 / 修订审阅侧栏（修订可逐条接受 / 拒绝），Word 表格插入与基础行列操作仍较有限，尚未支持更复杂的行列 / 形状操作。
- 远程 Markdown 图片不加载；本地图片已支持。
- Mermaid 支持基础 flowchart、sequenceDiagram、classDiagram、stateDiagram、erDiagram、pie、gantt、mindmap、timeline、journey、quadrantChart、gitGraph、sankey-beta、block-beta、requirementDiagram、xychart-beta、kanban、packet-beta 与 architecture-beta；未支持语法细节仍回退为源码卡片。
- Web 演示只覆盖组件与主题，不包含文档 Surface、PDF、Office 与 tree-sitter。
- tree-sitter 是全量重解析 + 行级缓存，尚未使用增量 parse。