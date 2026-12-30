# Changelog

## Unreleased

- Markdown 表格表头底色限制在标题行内，不再越过行间 hairline 铺到下一行
- 示例应用合并为 `native-demo` 和 `web-demo`：两者共用半透明侧栏外壳与组件画廊，原 `component-gallery`、`document-workbench`、`webview-demo` 的内容并入 `native-demo`；修复命令面板「打开：legacy.usheet.json」打开错误页面的问题
- 新增实验性半透明侧栏：macOS 使用系统侧栏材质，Windows 11 使用 Mica，其他环境用内置壁纸模拟；`SidebarMaterial` 限制透出的亮度并重调材质上的文字色，`with_scoped_theme` 让局部界面使用这套配色。默认主题不变
- 修复命令面板与菜单键盘：命令执行后保留它设置的焦点；指针静止时方向键仍可改选结果；滚动区内的菜单行也能在打开时聚焦并用 Home / End 跳转。规范改为菜单和 Select 只淡入、关闭时立即消失
- 刷新设计规范、调研和检查技能：交互与动效分别收口到 `docs/design-system.md` 第 3.8 / 3.6 节；Drawer 默认 `SNAPPY`，CommandPalette 补齐进退场与 Home / End，菜单补齐打开焦点、Home / End 和关闭后焦点归还
- 按 macOS 27 的结构与层级重做主题和组件样式：中性表面阶梯与现行系统色，三级文字和交互态对比度回归；统一圆角刻度、同心圆角、三级 elevation 和焦点环；新增窗口失焦样式、`follow_system_theme`、`ToolbarGroup`、`ListRow::sidebar`、`TextInput::search`、胶囊按钮和 `Switch::accessible_name`；菜单与选择器共用弹层；设置页改为分组表单；补齐 CJK 字重；查找高亮改用 `find_highlight`；修复 `color::over` 对预乘颜色的重复相乘。调研见 `docs/design-research.md`
- 内置主题收口为系统蓝亮色 / 暗色：移除其余 47 套编辑器配色主题，`theme.json` 直接提供系统蓝 token，删除 `themes.json`。未知主题 id 仍回落到 `system-blue`。选择器、命令面板与深链接只保留系统蓝
- macOS 系统蓝亮色 / 暗色深化：拆分图形强调、文字强调与实心选中色并加入 WCAG 对比度回归；统一按钮、输入、选择器、列表、树、表格和滑块的禁用 / 悬停 / 按下 / 键盘焦点 / 加载状态，修复禁用菜单和列表行仍触发、Drawer 退场可重复点击；RangeSlider 补齐键盘与按压动效，Reduce Motion 同步覆盖 egui 内建浮层和滚动动画；新增双模式交互状态预览

- 默认主题改为系统蓝亮色 / 暗色两套：画布、铬层、浮起面分层；选中统一淡洗；徽章默认中性，语义色用文字加色点；主按钮用系统蓝实心。其余内置主题仍可切换
- 新增「系统蓝」主题：亮色白底配 `#f2f2f7` 侧栏，深色 `#1c1c1e` 内容配 `#2c2c2e` 侧栏；正文用系统标签灰，默认按钮和强调色用系统蓝。列表行可选用实心强调色选中
- 主工作区表面：外壳改通栏，侧栏与内容用不同底色；文档工具栏去掉色块底，Ghost 选中不再铺蓝色块
- 布局规范收口：把宽度分档、窄窗口收纳顺序、分栏最小宽度和安全边距写入 `docs/design-system.md` 第 3.7 节；布局技能改为按该节检查，不再另写一套规则
- 布局核查修复：窄面板按 768 收起辅栏或改抽屉；对话框宽度不超过窗口；Markdown 与工作台正文走 `reading_width`；工作台标签条按剩余宽度伸缩；Word / Slides 窄 chrome、PDF 搜索与缩略图、Word 批注栏随面板宽度降级
- 布局设计技能：从 Apple HIG Layout 蒸馏桌面构图规则，写入 `.cursor/skills/apple-hig-layout/SKILL.md`，并在设计规范与 `AGENTS.md` 中指向该技能；令牌与控件度量仍以现有设计规范为准
- UI / Office 视觉与交互精修：统一 Word / Sheet / Slides Ribbon 的分组尺寸、可读组名、语义图标、禁用 / 选中态与横向滚动，窄窗口不再裁掉末尾操作；画廊改用对齐的响应式卡片栅格并补齐主题预览键盘操作，工作台搜索复用共享 TextInput、检查器能力状态改为紧凑换行布局；按钮选中态、Dialog 退场与 Toast 堆叠过渡统一遵循 Reduce Motion，并新增交互回归测试与深色 / 浅色 / 窄窗口预览
- 收口：完成 UI / Surface 层高价值能力清点与文档收口；剩余事项均为 BetterOffice 引擎后续能力或 PDF / IME / WebView 真实环境回归，不再作为继续扩展 UI 功能的前置条件
- Sheet 区分大小写查找替换：新增 `Workbook::search_text_case`、`replace_in_cell_case`、`replace_all_case` 与 `SheetView::search_case_sensitive` / `set_search_case_sensitive`，查找条新增「区分大小写」开关（选中态高亮），切换后刷新命中并定位，当前 / 全部替换同步按大小写设置执行；新增模型与视图单测及功能区 kittest
- Word 动态段落样式与文字效果：新增 `WordStyleInfo` 与 `paragraph_styles` 读取文档样式定义，「段落样式」菜单在正文 / 标题 1–3 之外动态列出文档自有样式（Title / Subtitle / Quote 等本地化标签）；新增 `WordCaps` 与 `paragraph_caps` / `set_paragraph_caps`（小型大写 / 全部大写 / 正常）、`paragraph_hidden` / `set_paragraph_hidden` 及 `WordRunFormat` 的 `caps` / `hidden` 选区级写入，「上下标」菜单新增大小写与隐藏文字切换；新增保存重开 / 选区格式 / 渲染单测与功能区 kittest
- Sheet 条件格式单条删除：新增 `Workbook::remove_conditional_format`（按规则 id 经引擎 `RemoveConditionalFormat` 移除并重新加载缓存），条件格式条列出现有 cellIs 规则（操作符、条件值、区域）并为每条提供「删除条件格式：N」按钮，单条删除保持其余规则与撤销历史；新增单条删除 / 规则不存在 / 样式恢复单测与功能区 kittest
- Slides 文本编辑保真与段落拆分：`set_story_lines` 按段落复用原 run 样式并以字符前后缀 diff 映射中间编辑字符的样式，新增段落继承末段样式，保留各段项目符号与对齐；新增 `insert_paragraph_break` / `delete_paragraph_break`（UTF-16 偏移拆分段落 / 合并段落后刷新快照）；新增多段样式 / 项目符号 / 段落拆分合并单测
- Slides 表格复制列宽插入：新增 `Presentation::insert_table_column_copy_width`，支持左右两侧按原列宽复制插入列并保留空单元格；「表格行列」菜单新增「左侧 / 右侧插入同宽列」；新增模型与功能区 kittest
- Word 奇偶页不同页眉页脚：新增 `even_odd_headers` / `set_even_odd_headers`、`even_page_header_text` / `set_even_page_header_text` 与 `even_page_footer_text` / `set_even_page_footer_text`，按 section 的 `even` 引用解析 / 写入部件并同步 `evenAndOddHeaders`，保存重开保留；「页眉页脚」菜单新增编辑偶数页页眉 / 页脚与关闭奇偶页不同；新增多页渲染 / 保存重开单测与功能区 kittest
- Word 页码格式 / 起始页码与页面垂直对齐：新增 `WordPageNumberFormat`（十进制 / 小写罗马 / 大写罗马 / 小写字母 / 大写字母）与 `page_number_format` / `set_page_number_format`、`page_number_start` / `set_page_number_start`（1–32767，写回 section `pgNumType`）以及 `WordSectionVerticalAlignment`（顶 / 居中 / 底 / 两端）与 `section_vertical_alignment` / `set_section_vertical_alignment`（写回 `vAlign`）；「页码」菜单新增格式预设与从第 1 页开始 / 清除起始页码，「页面设置」菜单新增页面垂直对齐预设；新增保存重开 / 范围校验单测与功能区 kittest
- Word 分栏间距与分隔线：新增 `section_column_spacing` / `set_section_column_spacing` 与 `section_column_separator` / `set_section_column_separator`，写回 section `column_space` / `separator` 并清除不等宽自定义列定义，保存重排；「分栏」菜单新增栏间距 18 / 36 / 54 pt 预设与栏间分隔线显示 / 隐藏切换；新增保存重开 / 范围校验单测与功能区 kittest
- Word 段落制表位：新增 `WordTabAlignment` / `WordTabLeader` / `WordTabStop` 与 `paragraph_tab_stops` / `set_paragraph_tab_stops`，按点读写段落自定义制表位（左 / 居中 / 右 / 小数点对齐与点线 / 虚线 / 下划线引导符），写回 `tabs` 并排序、限制最多 32 个与位置 0–720 pt；「缩进」菜单新增 72 / 144（点线）/ 216（居中）/ 288（右对齐）pt 预设与清除制表位；新增保存重开 / 非法参数单测与功能区 kittest
- Word 表格列宽：新增 `table_column_widths` / `table_width` / `set_table_column_width` / `adjust_table_column_width` / `distribute_table_columns`，写回 `tblGrid` 列宽、各单元格 `tcW`（按 `gridSpan` 合并跨列宽度）与表级 `tblW`，支持按点设置、按选中单元格所在网格列增减 24 pt 与按当前总宽平均分配；「表格行列」菜单新增当前列加宽 / 缩窄与平均分布列宽；新增保存重开 / 边界校验单测与功能区 kittest
- Sheet 命名区域：`DefinedNameInfo` 与 `Workbook::defined_names` / `define_name` / `delete_name` / `define_range_name`，把选区定义为带工作表引用的命名公式（自动为特殊表名加引号）并支持工作簿 / 工作表作用域与公式重算；「工作表」菜单新增「命名区域…」编辑条（名称输入、定义选区名称、列出已有名称与删除）；新增公式重算 / 保存重开 / 校验单测与功能区 kittest
- Sheet 自动筛选：`Workbook::set_auto_filter` / `auto_filter` 写回 `SetAutoFilter` 并缓存到 `Sheet::auto_filter`，保存重开保留，网格在筛选首行单元格绘制下拉指示三角；「插入或删除行列」菜单新增「启用 / 取消自动筛选」；新增保存重开 / 撤销 / 越界单测与功能区 kittest
- Word 脚注与尾注：新增 `WordNoteKind` / `WordNote` 与 `notes`、`insert_footnote` / `insert_endnote`、`set_note_text` / `delete_note`，在段落末尾插入 `FootnoteRef` / `EndnoteRef` 引用运行并创建 `footnotes.xml` / `endnotes.xml` 部件、关系与标准分隔符注，编辑 / 删除同步清理引用并保存重排；「段落操作」菜单新增「插入脚注 / 插入尾注」与注释编辑条（输入 / 应用 / 关闭、现有注释列表、编辑与删除按钮）；新增保存重开 / 渲染 / 删除单测与功能区 kittest
- Word 段落缩进与分页控制：新增 `WordParagraphIndent`（左 / 右 / 首行，负首行为悬挂）与 `paragraph_indent` / `set_paragraph_indent`，以及 `paragraph_keep_with_next` / `set_paragraph_keep_with_next`、`paragraph_keep_lines_together` / `set_paragraph_keep_lines_together`、`paragraph_widow_control` / `set_paragraph_widow_control`，写回 `ParagraphFormatting` 的缩进与 `keepNext` / `keepLines` / `widowControl` 并保存重排；「缩进」菜单新增首行 / 悬挂 / 右缩进预设与清除缩进，「段间距」菜单新增与下段同页 / 段中不分页 / 孤行控制切换；新增模型保存重开 / 范围校验单测与功能区 kittest
- Slides 批注回复：`SlideComment` 新增 `parent_id`，新增 `Presentation::reply_to_comment`（校验作者 / 正文非空、legacy 批注格式自动升级 modern、拒绝嵌套回复）写回引擎并按主题归组展示；批注面板主批注新增「回复批注」按钮、内联回复输入与「发送回复 / 取消回复」，回复按父批注排序并带「回复」标记与缩进，删除主批注同步清理回复；新增引擎往返 / 非法嵌套单测与面板交互 kittest
- Word 首页不同页眉页脚：新增 `title_page` / `set_title_page`、`first_page_header_text` / `set_first_page_header_text` 与 `first_page_footer_text` / `set_first_page_footer_text`，按 section 的 `headerReference` / `footerReference` 解析 `first` 部件并同步 `titlePg`，保存重开保留默认与首页页眉页脚；「页眉页脚」菜单新增编辑首页页眉 / 编辑首页页脚 / 关闭首页不同；新增模型保存重开与功能区 kittest
- Word 表格对齐与布局：新增 `WordTableAlignment`（左 / 居中 / 右）与 `WordTableLayout`（自动 / 固定）及 `table_alignment` / `set_table_alignment`、`table_layout` / `set_table_layout`，写回表级 justification / layout 并保存重排；「表格布局」菜单新增表格左 / 居中 / 右对齐与自动 / 固定布局预设（精简行高与边距菜单项以保持可点击）；新增模型往返 / 非法表格与功能区 kittest
- Word 纸张尺寸：新增 `WordPaperSize`（A3 / A4 / A5 / Letter / Legal）与 `paper_size` / `set_page_size`，按当前纵向 / 横向切换各 section 页面宽高，保存重排并支持撤销；「页面设置」菜单新增纸张尺寸预设；新增模型方向保持 / 重开测试与功能区 kittest
- Word 多级列表：内置 bullet / decimal 编号定义扩展为 9 级（序号 %1–%9 / 交替项目符号与逐级缩进），新增 `paragraph_list_level` / `set_paragraph_list_level`（0–8 校验、切换列表类型保留当前级别），「段落操作」菜单新增「增加列表级别 / 降低列表级别」；保存重开保留；新增多级往返 / 非法级别测试与功能区 kittest
- Mermaid 架构图：新增 `architecture-beta` / `architecture` 解析与渲染（`group` / `service` / `junction` 与 `in group` 成员、端口连线 `id:L -- R:id` / `-->` 默认左右端口、分组容器与卡片 / 菱形节点布局及贝塞尔箭头），接入共享 `DiagramDirectives` 的 `click` / `classDef` / `class` / `style`（服务 / 分组可聚焦外链与悬停高亮）；未知分组 / 重复 id / 非法端口 / 未知外链样式目标回退源码卡片；新增解析单测与渲染 / 点击外链 kittest
- Word 文字与表格补充：新增 `WordRunFormat::character_spacing`（点值转 twips）与 `paragraph_character_spacing` / `set_paragraph_character_spacing`，以及 `WordCellBorder`（所有 / 下边框 / 无）与 `table_cell_borders` / `set_table_cell_borders`、`paragraph_alignment` 读取与菜单「两端对齐 / 分散对齐」；「字体与字号」菜单新增紧缩 / 加宽 0.5–2 pt / 清除字符间距，「表格样式」菜单新增单元格所有 / 下 / 清除边框；保存重开保留；新增模型往返 / 校验与功能区 kittest
- CodeView 查找选项：新增 `search_case_sensitive` / `set_search_case_sensitive` 与 `search_whole_word` / `set_search_whole_word`，查找条新增「区分大小写」「全词匹配」切换，命中重算并同步替换当前 / 全部替换；新增选项过滤与替换 kittest
- Word 字体选择：新增 `WordRunFormat::font_family`（`Some(Some(name))` 设置 / `Some(None)` 清除）、`paragraph_font_family` / `set_paragraph_font_family`，为 run 写入 ascii / hAnsi / eastAsia / cs 字体族并支持选区级 `format_range` 分流与 64 字符校验；字体组「字号」菜单合并为「字体与字号」（默认字体 / Calibri / Arial / Times New Roman / 微软雅黑 / 宋体 / 等宽 + 10–24 pt 字号），保存重开保留；新增模型往返 / 校验与功能区 kittest
- Mermaid 报文图：新增 `packet-beta` / `packet` 解析与渲染（title、连续位区间 `start-end: "Label"`、单 bit 字段、按位宽比例自动换行字段卡片与位范围 / 标签显示），接入共享 `DiagramDirectives` 的 `click` / `classDef` / `class` / `style` 与 `:::class` 内联样式（带引号字段名 id 可聚焦外链 / 悬停高亮）；不连续 / 越界 / 倒置区间、未知样式或外链目标回退源码卡片；新增解析单测与渲染 / 点击外链 kittest
- Word 段落从右到左排版：新增 `paragraph_bidi` / `set_paragraph_bidi`，写入 / 清除段落 `bidi` 与全部 run 的 `rtl` 方向，布局支持 RTL 基方向并保存重开保留；「段落操作」菜单新增「从右到左排版」「恢复从左到右」；新增模型保存重开 / run 方向与功能区 kittest
- Word 表格单元格文字方向：新增 `WordCellTextDirection`（横排 / 顺时针 / 逆时针）与 `table_cell_text_direction` / `set_table_cell_text_direction`，写回单元格 `textDirection`（`tbRl` / `btLr` 或清除），布局按 90° / -90° 旋转排版并保存重开保留；「表格布局」菜单新增「单元格横排文字」「单元格竖排（顺时针）」「单元格竖排（逆时针）」；新增模型像素变化 / 保存重开 / 错误校验与功能区 kittest
- CodeView 括号匹配高亮：新增 `matching_brackets`，在光标处或前一位识别 `()` / `[]` / `{}` 并跨行 / 嵌套括号向前或向后匹配，编辑 / 预览画布用强调色下边框高亮命中的两个括号；支持光标后优先与未匹配回退；新增跨行 / 嵌套 / 未匹配解析与 kittest
- CodeView 跳转到行：新增 `goto_open` / `open_goto` / `close_goto` / `go_to_line` / `edit_caret` 与 ⌘G 顶部跳转条（行号输入、跳转 / 关闭按钮、Enter / Esc、无效行号范围校验提示），跳转后滚动定位并选中预览行或在编辑模式把光标放到行首；新增编辑 / 预览模式跳转与范围校验 kittest
- Sheet 清除格式：新增 `Workbook::clear_formatting` 与 `SheetView::clear_selection_format`，经一次 `apply_ops` 的 `PatchRangeStyle`（clear 全部样式属性）与 `SetRangeNumberFormat`（恢复自动数字格式）一步清除选区格式并支持撤销，单元格值与公式保留；顶部「格式刷」菜单新增「清除选区格式」；新增模型保存重开 / 撤销与 kittest
- Word 批注编辑与回复：新增 `edit_comment`（替换批注正文并保存重载）与 `reply_to_comment`（以 `parent_id` 关联回复批注，保存重开保留）；`WordComment` 增加 `parent_id` 并在审阅侧栏显示回复标识；批注卡片新增「编辑批注」与「回复批注」流程（内联输入框、保存 / 取消、发送 / 取消）以及每卡「标记已解决 / 重新打开」「编辑」「回复」「删除」紧凑图标按钮；新增模型保存重开 / 错误校验与侧栏编辑 / 回复 kittest
- Word 批注解决与删除：新增 `set_comment_resolved` / `delete_comment`，按 review id 更新批注 done / status 并删除批注、直接回复与其 comment range / reference 锚点（清理空 reference run），保存重开后批注状态 / 列表保留；审阅侧栏批注卡片新增「标记已解决 / 重新打开」与「删除批注」图标按钮并刷新审阅数据；新增模型保存重开 / 最后一条删除与侧栏交互 kittest
- Mermaid 看板图：新增 `kanban` 解析与渲染（缩进列 / 卡片、`id[Label]` 与无 id `[Label]` 卡片、`@{ ... }` 任务元数据忽略、列头分隔与横向列卡片布局），接入共享 `DiagramDirectives` 的 `click` / `classDef` / `class` / `style` 与 `:::class` 内联样式（可聚焦外链 / 悬停高亮）；括号不闭合、未知样式 / 外链目标与超限回退源码卡片；新增解析单测与渲染 / 点击外链 kittest
- Sheet 格式刷：新增 `Workbook::copy_format` / `apply_copied_format` / `clear_copied_format` / `has_copied_format`，经引擎 `capture_format` / `apply_format` 捕获选区完整单元格格式（字体 / 字号 / 颜色 / 填充 / 对齐 / 换行 / 边框 / 数字格式等）并平铺应用到目标选区（单步撤销、保存重开保留）；新增 `SheetView::copy_selection_format` / `apply_copied_format_to_selection` / `clear_copied_format` / `has_copied_format` 与顶部「格式刷」菜单（复制选区格式 / 应用到选区 / 清除格式剪贴板，无剪贴板时禁用粘贴与清除）；新增模型与顶部菜单 kittest
- CodeView 行编辑与自动配对：新增行操作 `Alt+↑/↓` 上移 / 下移当前行或选中行、`⌘D` 复制选中行到下方、`⌘⇧K` 删除选中行（均保持单步撤销并同步选区 / 光标）；输入 `( [ {` 与引号 / 反引号自动补全成对并在中间定位光标，输入匹配闭括号 / 引号跳过闭合符，Backspace 删除空配对；新增行操作与配对 kittest
- Word 表格行与单元格布局：新增 `WordRowHeightRule`（最小 / 固定）与 `table_row_height` / `set_table_row_height` / `clear_table_row_height`、`table_row_cant_split` / `set_table_row_cant_split`、`table_cell_margin` / `set_table_cell_margin`（统一四边内边距，0–72 pt 校验），写回行 `trHeight / hRule / cantSplit` 与单元格 `tcMar` 并保存重排、支持撤销；功能区新增「表格布局」菜单（行高 24 / 36 / 54 pt、固定行高 36 pt、自动行高、禁止 / 允许跨页断行、无 / 窄 / 常规 / 宽边距与清除边距）；新增保存重开 / 像素变化 / 非法范围拒绝与功能区 kittest
- Slides 形状参数调整：新增 `Presentation::shape_geometry` / `shape_adjustments` / `set_shape_adjustments`（走引擎 `set_shape_adjust`，读回预设几何与调整值并保存重开保留）；功能区「排列」菜单追加当前形状的调整预设：圆角矩形（直角 / 小圆角 / 中圆角 / 大圆角 / 胶囊）、五角星（尖锐 / 标准 / 圆润 / 饱满）、右箭头（粗细 / 箭头长度）、三角形（左偏 / 等腰 / 右偏）与燕尾形（浅 / 标准 / 深），无可调参数的形状显示禁用提示；新增模型往返 / 像素变化 / 非法参数拒绝与功能区 kittest
- Slides 幻灯片版式切换：新增 `SlideLayoutInfo`、`Presentation::slide_layouts` / `current_layout` / `set_slide_layout`，列出 deck 全部版式并按占位符类型 / 索引自动匹配现有占位符映射到目标版式占位符，经引擎 `set_slide_layout` 切换后刷新快照与渲染；功能区「幻灯片」组新增「幻灯片设置」菜单（版式切换与背景设置合并），切换后重建纹理并支持撤销；新增 `layouts.pptx` 双版式夹具、模型渲染差异 / 保存重开 / 非法版式拒绝与功能区 kittest
- Word 自动页码页脚：新增 `WordPageNumber`（数字 / 页码与总页数 / 中文「第 X 页 / 共 Y 页」）、`footer_page_number` / `set_footer_page_number` / `clear_footer_page_number`，在默认页脚构建居中段落并写入 `PAGE` / `NUMPAGES` `SimpleField` 域（保存重开保留，布局按当前页解析页码并随页面变化）；功能区「页面」组新增「页码」菜单（数字页码 / 页码与总页数 / 中文格式 / 移除页码）；新增模型保存重开 / 多页页脚像素差异与功能区 kittest
- Mermaid 折线 / 柱状坐标图：新增 `xychart-beta`（兼容 `xychart`）解析与渲染，支持 `title`、`x-axis [labels]`（可带轴标题）、`y-axis "title" min --> max`（缺省自动计算范围）、多条 `bar` 与 `line` 数值序列（可选引号图例名）、数值 / 负数 / 自动刻度网格、柱组与折线点、图例与坐标轴标签；未知语法 / 非法数值 / 超长标签 / 重复轴定义回退源码卡片；新增解析单测与渲染 kittest
- Sheet 区域排序：新增 `SortOrder`（升序 / 降序）与 `Workbook::sort_range`（按指定关键列重排选区行，数值 / 文本 / 布尔分组比较且空值始终置后），通过 `Op::SetCell` 单次 `apply_ops` 搬移数值、公式与单元格样式，并用 `translate_formula` 翻译随行移动公式的相对引用；合并单元格、超链接与数组公式区域安全拒绝；新增 `SheetView::sort_selection` 与功能区「排序」菜单（升序排列 / 降序排列），支持撤销；新增模型往返 / 公式翻译 / 样式保留 / 拒绝保护单测与功能区 kittest
- Mermaid 需求图：新增 `requirementDiagram` 解析与渲染（`requirement` / `functionalRequirement` / `interfaceRequirement` / `performanceRequirement` / `physicalRequirement` / `designConstraint` / `element`，`id` / `text` / `risk` / `verifymethod` / `type` 等字段，`A - label -> B` 关系与分层卡片布局 / 贝塞尔箭头 / 关系标签），接入共享 `DiagramDirectives` 的 `click` / `classDef` / `class` / `style` 与可聚焦外链；未知节点、重复键、未闭合块、非法字段与样式回退源码卡片；新增解析单测与渲染 / 点击外链 kittest
- Slides 表格结构编辑：新增 `Presentation::table_dimensions` / `table_cell_story` / `table_cell_of_story` / `table_cell_at`，以及 `insert_table_row` / `delete_table_row` / `insert_table_column` / `delete_table_column`（走引擎 `TableInsertPosition` / `TableEdit`，保留至少一行一列并刷新快照）；`shape_at` 改为返回实际命中的单元格 story，表格单元格可双击原地编辑；功能区「表格」组新增「表格行列」菜单（上方 / 下方插入行、删除行、左侧 / 右侧插入列、删除列）并跟踪选中单元格；新增 `table.pptx` 夹具、模型往返与功能区 kittest
- CodeView 智能编辑：Tab 对多行选区批量缩进、Shift+Tab 取消缩进，Enter 按当前缩进与 `{` / `[` / `(`（Python / YAML 另含 `:`）自动增加一级缩进，⌘/ 切换选中行或当前行的语言行注释（Rust / Go / TS / JS 为 `//`，Python / Shell / TOML / YAML 为 `#`）；所有操作保持单步撤销并同步选区；新增 kittest
- Word 页面边框：新增 `WordPageBorder`（细 / 粗 / 无边框）与 `WordDocument::set_page_border`，写入各 section 的 `PageBorders`（四边 single、allPages、offsetFrom=page、zOrder=front），保存重开保留并实际渲染；功能区「页面」组新增「页面边框」菜单；新增模型像素变化 / 保存重开与功能区 kittest
- Word 文本与段落装饰：新增 `WordRunFormat` 的 `highlight` / `baseline` 字段与 `WordBaseline`（上标 / 下标 / 正常），支持 `format_range` 选区级高亮与上下标；新增 `set_paragraph_highlight` / `paragraph_highlight`、`set_paragraph_baseline` / `paragraph_baseline`、`set_paragraph_shading` / `paragraph_shading` 与 `set_paragraph_borders`（方框 / 下边框 / 无边框）；功能区字体组新增「高亮颜色」「上下标」菜单，段落组新增「段落底纹」「段落边框」菜单；保存重开保留并支持撤销；新增模型与功能区 kittest
- Word 分栏：新增 `WordDocument::section_columns` 与 `set_section_columns`（1–4 栏，统一写入各 section 的 `column_count` / `equal_width` / `separator` 并清除自定义列定义），保存重排后保留且支持撤销；功能区「页面」组新增「分栏」菜单（单栏 / 两栏 / 三栏 / 四栏）；新增模型渲染变化 / 保存重开与功能区 kittest
- CodeView 编辑替换：新增 `CodeView::replace_edit`（当前命中 / 全部匹配，大小写不敏感、保持单步撤销并刷新高亮与选区）与查找条「替换」开关、替换为输入、替换当前 / 全部替换按钮（非编辑模式提示先进入编辑）；新增替换当前 / 全部替换 kittest
- Markdown 安全 HTML：行内与块级 HTML 不再直接丢弃或以源码显示，新增标签处理：`b / strong / i / em / u / ins / s / del / code / kbd / mark / a` 映射到对应文本样式与安全链接（仅 http / https / mailto），支持 `br / img alt`、常见实体解码（`amp / lt / gt / quot / nbsp`）；`script / style / iframe / object / svg` 等标签内容跳过不渲染，未知标签保留子文本；新增渲染与脚本过滤 kittest
- Word 文字水印：新增 `watermark_text` / `set_watermark_text` / `clear_watermark`，在默认页眉中写入 / 更新 / 清除对角半透明文字水印（`Watermark::Text`），保存重开保留；修复 `WordEngine` 区域布局请求未携带 `headerWatermarks` 导致页眉水印不渲染的问题；功能区「页面」组新增「水印」菜单（草稿 / 机密 / 内部资料 / 移除水印）；新增模型保存重开 / 渲染变化与功能区 kittest
- Word 页眉页脚：新增 `header_text` / `footer_text` 与 `set_header_text` / `set_footer_text`，在模型中创建 / 更新默认页眉页脚部件、关系（`headerN.xml` / `footerN.xml` 与唯一 `rId`）并写入各 section 的 `header_references` / `footer_references`，保存重开保留且渲染页眉页脚；功能区「页面」组新增「页眉页脚」菜单（编辑页眉 / 编辑页脚）与编辑条（TextInput + 应用 + 状态），更新后清理页面纹理并支持撤销；新增模型保存重开与功能区 kittest
- CodeView 内置查找条：新增 `search_open` / `open_search` / `close_search` 与画布顶部查找条，支持 ⌘F 打开、输入即物化命中、n/m 计数 / 无匹配、上一个 / 下一个、Enter / Shift+Enter 与 Esc 关闭并清除高亮；查找条聚焦时让位给输入框，编辑模式下保持源码搜索与刷新；新增快捷键与导航 kittest
- PDF 页码跳转与全文复制：工具栏页码改为可输入框（`页码`，Enter 或失焦跳到 1..=总页数并同步滚动 / 当前页），新增「复制全部文本」按钮与 `PdfView::full_text` 按页拼接纯文本；搜索框补充可访问名称；新增合成多页 PDF 跳页与全文拼接 kittest
- Word 图片插入：新增 `WordImageSource`、`WordImageCount` / `WordDocument::image_count` 与 `insert_image_paragraph`，解码图片计算等比尺寸后构造 `RunContent::Drawing` 内联图片段落（data URL、alt、EMU 尺寸与 `noChangeAspect`），保存时自动写入 `word/media` 与关系并支持重新打开 / 渲染 / 撤销；功能区「插入」组「图片」按钮在宿主提供 `with_image_picker` 时启用并插入到选中段落后；`danmo-work` 文件面板为 Word（以及 Slides）接入系统文件选择器提供图片字节；新增模型保存重开与功能区 kittest
- Word 表格样式：新增 `WordTableBorders` / `WordCellVerticalAlign`、`set_table_cell_shading` / `table_cell_fill` / `set_table_cell_vertical_align` / `set_table_borders` / `set_table_header_row`，模型写回单元格底纹、垂直对齐、表格边框预设与重复表头行（保存重开保留并支持撤销）；功能区「表格样式」菜单提供浅强调 / 浅灰 / 清除底纹、所有 / 外 / 无边框、单元格顶端 / 垂直居中 / 底端对齐与重复 / 取消表头；新增模型保存重开与功能区 kittest
- Sheet 条件格式：新增 `ConditionalOperator`、`SheetConditionalFormat` 与 `Workbook::add_conditional_format` / `clear_conditional_formats` / `conditional_rule_count`，经引擎 `AddConditionalFormat` 写入 cellIs 规则（大于 / 小于 / 大于等于 / 小于等于 / 等于 / 不等于 / 介于，校验条件值数量、颜色与样式），重载时从模型缓存规则并由 `Sheet::cell_style` 叠加最高优先级命中样式（填充 / 文字色 / 加粗），保存重开保留；功能区「条件格式」开关打开条件条（操作符菜单、条件值、颜色预设、应用 / 清除）；新增模型往返与条件条 kittest
- Markdown 数学公式：开启 pulldown-cmark `ENABLE_MATH`，新增 `math` 模块把常见 TeX 转换为可读 Unicode（希腊字母 / 运算符 / 上下标 / 分数 / 根式 / 文本命令 / `\left` / `\right` / 矩阵换行），行内公式随正文排版，块级公式以居中强调框渲染并复用搜索命中与选区块记录；新增转换单测与行内 / 块级渲染 kittest
- Sheet 超链接与工作表管理：新增 `SheetHyperlink` 与 `Workbook::set_hyperlink` / `remove_hyperlink` / `hyperlink_at`（仅允许 http / https / mailto，经引擎 `SetHyperlink` / `RemoveHyperlink` 写回并支持保存重开），网格为链接单元格绘制强调色下划线并支持 ⌘ 点击新标签页打开；功能区「编辑」组新增「超链接」开关与链接条（可选链接文字 / 链接地址 / 插入 / 移除）；顶部「工作表」菜单支持新建 / 重命名 / 左移 / 右移 / 删除工作表（`add_sheet` / `rename_sheet` / `move_sheet` / `delete_sheet`，名称与字符校验，只读模式隐藏）；新增模型往返与菜单 kittest
- Slides 跨页替换：新增 `Presentation::replace_in_story` / `replace_all` 与 `SlidesView::replace_text`，大小写不敏感替换形状文本并保留段落对齐、项目符号与 run 级样式，写回后刷新快照与搜索命中；工具栏搜索区新增「替换」开关、替换为输入与替换 / 全部替换按钮（替换作用于选中形状或当前命中，全部替换跨页生效）；新增模型保存重开单测与工具栏 kittest
- Word 页面设置：新增 `WordPageSetup`、`WordDocument::page_setup` / `set_page_orientation` / `set_page_margins`，在所有 section 上交换页面尺寸切换纵向 / 横向并写入四边页边距（twips 校验与可用区域检查，保存重排并支持撤销）；功能区新增「页面」组「页面设置」菜单（纵向 / 横向、窄 / 常规 / 宽边距）；新增模型保存重开与功能区 kittest
- Word 超链接段落：新增 `WordDocument::insert_hyperlink_paragraph`，在选中段落下方 / 上方插入含单个 `w:hyperlink` 的段落（`sanitize_href` 仅允许 http / https / mailto / tel / ftp，拒绝脚本协议；保存时自动生成关系并重排）；功能区「插入」组新增「超链接」开关与超链接条（链接文字 / 链接地址 / 插入链接 / 状态提示）；新增模型保存重开与功能区 kittest
- Mermaid classDiagram 注解：解析类块中的 `<<interface>>` 等注解并显示在类名后（`Name «interface»`），保留成员 / 关系解析；新增解析单测与 Markdown 渲染 kittest
- Word 项目符号与编号列表：新增 `WordListKind` / `WordDocument::set_paragraph_list` / `paragraph_list_kind`，按需在模型中创建并复用内置 bullet / decimal 编号定义（写入 `numbering.xml`，修复引擎对已存在 numbering 部件跳过更新的问题）；「段落操作」菜单新增项目符号列表 / 编号列表 / 取消列表；新增列表往返、保存重开与功能区 kittest
- Word 段落移动与段前分页：新增 `WordDocument::move_paragraph`（交换相邻正文块，非正文段落 / 边界返回错误）与 `set_paragraph_page_break_before`（写回 `page_break_before` 并重排）；「段落操作」菜单新增上移 / 下移段落与段前分页 / 取消段前分页；新增模型移动、保存重开与渲染单测
- WebView 打印页面：新增 `WebViewPanel::print_page`，浏览器操作菜单新增「打印页面」（无视图时禁用，调用平台 `print()` 并给出已打开 / 失败的提示）；新增无视图提示单测
- PDF 页面旋转视图：`PdfView` 新增 `rotation` / `set_rotation` / `rotate_cw` 与工具栏「旋转页面」按钮（90° 步进）；页面栅格化、缩略图、适配宽度 / 页面 / 原始纵横比、glyph 选区 / 搜索高亮、链接批注与点击 / 拖选坐标均按顺时针四向变换同步旋转，纹理缓存键加入旋转档位；新增坐标往返 / 像素旋转 / 工具栏重绘单测
- Markdown 脚注渲染：不再跳过 `FootnoteDefinition`，渲染脚注引用为加粗脚注样式、脚注定义以 `[^label]` 前缀与 tertiary 文字色显示并保留多段落结构；新增脚注引用与定义可见 kittest
- WebView 查找区分大小写：查找条新增「Aa」开关，`find.js` 的 `intervals` / `query` 支持大小写敏感匹配，切换后重新执行查询并刷新命中计数；新增 Node 用例与 kittest
- Office 只读模式可切换：`WordView` / `SheetView` / `SlidesView` 新增 `set_read_only` / `is_read_only` / `mark_clean`，`read_only()` 复用同一逻辑；关闭只读后恢复编辑能力并自动显示功能区工具栏 / 公式栏，保存成功后由宿主清除脏标记
- Markdown 行内链接点击：`layout_job` 记录链接字符区间（仅允许 http / https / mailto），`label_linked` 悬停显示手型 / URL 提示并在点击时通过 `OpenUrl::new_tab` 打开，脚本等非安全协议不响应；保留选区 / 搜索高亮与表格内链接；新增安全链接点击与 `javascript:` 拦截 kittest
- Slides 项目符号切换：新增 `Presentation::set_story_bullets`，保留段落对齐与 run 级样式批量写入 `bullet` 并刷新快照；`StoryFace` 增加 `bullets`（识别引擎 `{"type":"none"}` 关闭状态），功能区「文本」组新增「项目符号」开关；新增保留 run 样式与关闭状态单测
- Word 表格合并与拆分：新增 `merge_table_cells_right` / `merge_table_cells_down` / `split_table_cell`，横向合并设置 `gridSpan` 并拼接右邻单元格文本，纵向合并写入 `vMerge restart / continue` 并合并下方文本（空续格），拆分为水平拆出空单元格 / 清除纵向合并链；`table_dimensions` 按 `gridSpan` 计算列数；「表格行列」菜单新增向右合并 / 向下合并 / 拆分单元格；新增模型合并拆分往返、保存重开与渲染单测
- Markdown 表格列对齐：按 pulldown-cmark 的 `Table` 对齐信息将每列表头 / 单元格在固定列宽内左 / 居中对齐 / 右对齐，保留搜索命中与选区块几何；表格渲染不再忽略 `alignments`；新增左 / 右 / 居中渲染差异 kittest
- Sheet 单元格替换：查找条新增「替换为」输入与「替换当前 / 全部替换」按钮，`Workbook::replace_in_cell` / `replace_all` 大小写不敏感替换文本单元格（跳过公式单元格，跨表分组一次写回并进入撤销历史），替换后刷新命中计数并显示已替换 / 未找到状态；新增模型与查找条 kittest
- Word 删除表格：新增 `WordDocument::delete_table` 递归定位并删除顶层 / 嵌套表格（保留正文其他块、可撤销、保存重排）；「表格行列」菜单新增「删除当前表格」；新增模型撤销单测与功能区 kittest
- Mermaid 时序图激活与自动编号：支持 `autonumber` / `autonumber <start> <step>` / `autonumber off` 消息编号（绘制在消息标签前），以及 `A->>+B` / `B-->>-A` 与 `activate X` / `deactivate X` 生命线激活条（支持嵌套平移、自动闭合）；新增解析单测与 Markdown 渲染 kittest
- Word 标题大纲导航：新增 `WordDocument::headings()` 返回全部非空标题段落（级别 / 文本 / 索引），顶部新增「标题大纲」下拉菜单按级别缩进列出标题，点击跳转选中段落并滚动到所在页；新增模型单测与菜单 kittest
- Sheet 自动列宽：新增 `Workbook::autofit_columns` 按选中列的最长显示文本估算列宽（CJK 按双宽、8–80 字符范围、单次 `SetColWidth` 批次可撤销），「列宽」菜单新增「自动调整列宽」；新增模型与功能区 kittest
- WebView 页面内查找：新增 `find.js` 与 `WebViewPanel` 查找状态（`open_find` / `close_find` / `find_open` / `find_query` / `find_position`），工具栏「页面内查找」或 ⌘F 打开查找条（输入查询、无匹配 / n/m 计数、上一个 / 下一个、Enter / Shift+Enter、Esc 关闭）；注入脚本遍历正文文本节点（跳过 script / style / 表单控件），大小写不敏感包 mark 高亮并跳过上限 500 命中，当前命中滚动到视口，关闭 / 空查询恢复原文本节点；`evaluate_script_with_callback` 回传命中结果并用 repaint 唤醒 UI；新增 find.js Node DOM 测试、结果解析单测与查找条 kittest
- Slides 文本框复制保留文字：`ShapeClip` 增加 `text_box` / `text`，`Presentation::paste_shape` 统一处理粘贴偏移、填充 / 描边复制与文本框文字写入（`add_text_box`）；排列菜单粘贴图形改走该 API；新增文本框复制粘贴单测
- PDF 适合页面：`PdfFit` 新增 `Page`，按视口宽高与页面纵横比缩放整页，工具栏分段控件提供 宽度 / 页面 / 原始；新增单元测试
- Mermaid flowchart 子图与边标签：支持 `subgraph [id] [Title]` / `subgraph Title` 嵌套（最多 4 层 / 20 个、未闭合回退源码卡片），节点归属最内层及外层子图并渲染带标题的分组背景框；支持 `A -->|ok| B`、`A ---|ok| B`、`A -- text --> B` 与 `A -- text --- B` 边标签胶囊（主题底色 / 描边 / 小字号），解析失败回退源码卡片；保持 `click` / 样式与 linkStyle 兼容；新增解析单测与 Markdown 渲染 kittest
- Sheet 单元格查找：新增 `Workbook::search_text`（跨工作表大小写不敏感搜索，返回 `sheet / row / col` 地址）与 `SheetView` 查找状态（`set_search` / `search_hits` / `search_index` / `next_search_hit` / `prev_search_hit` / `open_search`），顶部新增「查找」按钮与查找条（⌘F 打开、输入即跳转、n/m 计数、上一个 / 下一个、Enter / Shift+Enter、Esc 关闭）；命中单元格以警告色底纹高亮并切换工作表 / 选区滚动定位；新增跨表搜索与查找条 kittest
- Word 文档替换：新增 `WordDocument::replace_in_paragraph` 与 `replace_all`，按字符大小写不敏感匹配替换（保留其他段落与排版，整体一次保存重排，支持撤销）；工具栏新增「替换」开关，替换条提供替换为输入、替换当前 / 全部替换与结果状态（已替换 N 处 / 未找到匹配），替换后刷新搜索命中与页面；新增模型往返 / 撤销单测与替换条 kittest
- Slides 文本搜索：新增 `Presentation::search_text` 与 `SlidesView` 搜索状态（`set_search` / `search_hits` / `search_index` / `next_search_hit` / `prev_search_hit`），工具栏「搜索幻灯片」按钮打开搜索框，大小写不敏感遍历全部幻灯片形状文本，n/m 计数与上一个 / 下一个命中，跳转时切换当前页并选中命中形状；新增单测与工具栏 kittest
- Sheet 选区填充与范围选择：新增 `FillDirection` 与 `Workbook::fill_selection`，经引擎 `fill_range` 把选区首行向下 / 首列向右平铺填充并翻译相对公式（`$` 引用保持、一次撤销）；功能区「编辑」组新增「填充」菜单（向下填充 / 向右填充，按选区尺寸启用）；`SheetView::select_range` 公开矩形选区设置；新增公式平移单测与功能区填充 kittest
- Word 段落间距 / 行距 / 缩进：新增 `set_paragraph_spacing`（段前 / 段后，按磅换算 twips 并关闭自动间距）、`set_paragraph_line_spacing`（0.5–5 倍，`lineRule=auto`）与 `adjust_paragraph_indent`（左缩进增减，清除字符缩进并限制非负）；功能区「段落」组新增行距 / 段间距 / 缩进菜单；新增模型写回重开与渲染单测
- Slides 幻灯片复制与样式复制：功能区「幻灯片」组新增「复制幻灯片」按钮；图形复制 / 粘贴保留描边颜色与磅值（`ShapeClip.stroke`）；文字编辑条新增删除线与文字颜色操作；新增复制按钮 kittest 与形状描边复制单测
- PDF 文档大纲：新增 `PdfOutlineItem` 与 `PdfDocument::outline`，解析 catalog `/Outlines` 的嵌套书签（First / Next 链与循环保护）并把 `/Dest`、`/A /GoTo` 显式页引用、页索引与命名目标（`/Dests` 字典或 `/Names /Dests` 名称树）解析为页码；工具栏新增「文档大纲」按钮，侧栏可在缩略图 / 大纲间切换，列表按层级缩进并以可点击条目跳转到目标页，新增嵌套解析与点击跳页 kittest
- Word 撤销 / 恢复：`WordDocument` 保存最多 64 步文档快照历史（`undo` / `redo` / `can_undo` / `can_redo`），所有模型写回后自动记录；Word 功能区「历史」组按钮接入真实可用状态并支持 ⌘Z / ⇧⌘Z，撤销 / 恢复后清理旧排版纹理与编辑态并保留选区边界；新增模型与功能区 / 快捷键 kittest
- Slides 文字格式与层级微调：功能区新增删除线、字号预设菜单（10–72 pt）、文字颜色（主要 / 强调 / 危险 / 白）与文字位置（正常 / 上标 / 下标，经 `TextStylePatch` 写回）；「排列」菜单新增上移一层 / 下移一层，并新增 `Presentation::arrange_shape_step` 调用引擎 `bring_shape_forward` / `send_shape_backward`；新增引擎写回与层级顺序单测
- CodeView 原地编辑：新增 `is_editing` / `begin_edit` / `cancel_edit` / `commit_edit` / `edit_buffer` / `edit_buffer_mut` / `edit_changed` API，点击编辑后直接在当前 CodeView 画布内编辑（不再打开独立 `TextEdit`），保留行号栏、tree-sitter 语法着色、搜索高亮、自动换行与主题样式；自绘闪烁无关的插入光标与选区，支持字符输入、Enter / Tab、退格 / 删除、方向键 / Home / End / 词首尾移动与 Shift 选区、⌘A / ⌘C / ⌘X / ⌘V、⌘Z / ⇧⌘Z（64 步编辑历史）及 IME 预编辑显示与提交；可访问角色 `TextInput` 命名「源码编辑」并暴露文本值；`set_source` / `cancel_edit` 恢复原源码，提交后刷新高亮；`danmo-work` 文件面板点击编辑图标进入原文编辑（Markdown 自动切到源码视图），显示「编辑中」标记与保存 / 取消操作（⌘S / Esc），保存经 Host 写回文件并刷新预览；新增单元与 kittest 用例
- PDF 内部链接与当前页判定：`PdfLinkTarget` 增加页面目标，解析 `/Dest` 数组与 `/S /GoTo` 动作中的页对象引用 / 页索引并映射目标页；页面内链渲染为可聚焦 Link（「跳转到第 N 页」），点击 / Enter / Space 滚动跳页并清空选区；当前页改为按与视口最大重叠面积判定，修复滚动后仍停留在上一页的问题；新增内链提取与跳页 kittest 用例
- PDF 外链批注：新增 `PdfLink` 与 `PdfDocument::page_links`，解析 `/Annots` 中 `/Subtype /Link` / `/S /URI` 批注，经页面初始变换换算到页面视图坐标并仅暴露 http / https / mailto（忽略脚本协议）；页面渲染为可聚焦 `Role::Link` 区域，悬停高亮并支持点击 / Enter / Space 新标签页打开，覆盖页面点击避免误清选区；新增合成 PDF 提取与点击 kittest 用例
- Word 表格行列操作：新增 `WordDocument::table_dimensions`、`table_cell_of_paragraph` 与 `insert_table_row` / `delete_table_row` / `insert_table_column` / `delete_table_column`，在 DOCX 模型上按行列插入空单元格 / 行并保证至少一行一列；功能区新增「表格行列」菜单，对选中段落所在的表格行列插入或删除并重新排版；新增模型与表格菜单 kittest 用例
- Slides 形状对齐：新增 `ShapeAlignment` 与 `Presentation::align_shape`，按幻灯片宽高将形状对齐到左 / 水平居中 / 右 / 顶部 / 垂直居中 / 底部；功能区「形状」组新增「对齐幻灯片」菜单并刷新纹理；新增位置单测
- Sheet 垂直对齐与文本换行：`CellVisualStyle` 缓存 `valign` / `wrap`，网格按顶端 / 居中 / 底端定位文字并在换行模式下按单元格宽度折行；功能区「对齐」组新增「垂直对齐」（顶端 / 垂直居中 / 底端）与「文本换行」（自动换行 / 溢出显示）菜单并写回选区；新增样式单测
- WebView 页面缩放：`WebViewPanel` 新增 `zoom` / `set_zoom`（50%–300% 范围保护，创建视图后同步 wry `zoom`）；工具栏新增「页面缩放」菜单（放大 / 缩小 / 重置缩放）并新增范围与菜单 kittest 单测
- Sheet 行高列宽：新增 `Workbook::set_row_height` / `set_column_width`（引擎 `Op::SetRowHeight` / `Op::SetColWidth`，校验范围并支持 `None` 重置）；功能区「行列」组新增「行高」「列宽」菜单对选区行列应用预设值或重置并重载几何；新增行列尺寸单测
- PDF 大角度弧线 / 路径文字 flow 排序：直线聚类后的片段按端点字形局部书写方向、前向间隙、横向偏移与方向变化判定连接，合并为单条 flow line（闭环断边保持无环）；文本输出空格判定改用前一字形局部方向，大角度弧线文字按路径顺序输出并保持搜索命中；新增弧线 flow / 搜索单测
- Word 修订接受 / 拒绝：新增 `WordDocument::resolve_revision(revision_id, accept)`，在 DOCX 模型上解包 / 移除 tracked inline、按接受 / 拒绝处理 run / 段落属性更改与段落标记修订，保存后重新排版；审阅侧栏修订卡片提供「接受 / 拒绝」按钮；新增模型往返与面板 kittest 用例
- Word run 级选区格式与批注写入：新增 `WordRunFormat`、`WordDocument::format_range` 与 `format_at`，按字符边界拆分 run 并应用加粗 / 斜体 / 下划线 / 删除线 / 字号 / 颜色；段落编辑器捕获选区，功能区字体 / 颜色菜单在选区存在时作用于选区；新增 `WordDocument::add_comment`，审阅面板可为选中段落输入并写入批注（DOCX 模型 comment range / reference + 正文），`review::load` 从模型把批注作者 / 日期 / 状态 / 正文注入 BetterOffice 编辑会话后再解析；新增模型格式 / 批注单测与选区格式化 / 批注写入 kittest 用例
- 修复 Markdown 多表格渲染的 egui Grid ID 冲突：每个表格按文档顺序分配稳定的 `table_index`，不再共用标题计数 `heading_index` 导致同一文档第二个表格出现 `First/Second use of Grid ID` 错误；`set_search` 对未变化的查询保持已计算的命中数与当前命中状态，避免宿主每帧同步查询时计数被清零
- Mermaid 全图类型外链与样式：新增共享 `DiagramDirectives` 解析 `click` / `href`（http / https / mailto，支持带引号 id）、`classDef`、`class` 与 `style`（含带引号目标）并对未知目标 / 重复点击 / 非法样式回退源码卡片；pie 扇区标签、gantt 任务 id、mindmap 节点 id（含 `:::class`）、timeline 周期 / 事件、journey 分区 / 任务名、quadrantChart 数据点、gitGraph 提交 id 与 sankey-beta 节点均支持外链（可聚焦 Link 角色、悬停高亮、点击 / Enter / Space 打开新标签页）与节点样式渲染；补充各模块解析单测与跨图类型点击 / 样式集成测试
- Markdown 独立选区模型：移除对 egui 私有标签选区状态的镜像，新增 `selection.rs` 模型为每个可选文本块记录文本与 galley 几何，公开 `MarkdownSelection` / `TextPosition`、`MarkdownView::selection_state` 与 `insertion_point`；自绘跨块选区高亮与折叠 IP 光标，支持跨块拖选、双击选词、三击选行、Shift 点击 / Shift+方向键扩展、跨块上下行 / Home / End / 词移动、⌘A 全选、⌘C / Event::Copy 复制与 Esc 清除；Workbench 选区复制 / 清除工具条支持键盘聚焦并可用 Enter / Space 激活；新增独立选区状态、键盘全选 / 复制 / 清除与工具条键盘可达 kittest 用例
- 动效与质感：`Theme.motion` 扩展为 hover / press / overlay / control / disclosure 语义时长并作为唯一来源，widget 统一经 `danmo_ui_egui::motion` 传入；Button / 输入 / 开关 / 勾选 / 单选 / 滑块 / 菜单 / 页签 / 分段 / 列表 / 树 / 表格 / 折叠 / 弹层 / 通知 / 图像日期控件补缓动与纵深；Reduce Motion 覆盖全部过渡与 30fps 采样 Loader / Skeleton / TextShimmer
- 键盘与可访问性：Tabs / PillTabs / SectionTabs / Segmented 采用 roving focus（方向键 / Home / End）；Select 键盘打开 / 方向键选行 / Enter / Space 选择 / Esc 关闭并归还焦点；ImageView 支持 +/-/0/F 与方向键平移；Bar / Line / StackedBarChart 暴露可访问摘要，StackedBarChart 增加图例
- 质量与维护：拆分 `input.rs`（1315 行）为 `input/` 模块、拆分 `tabs.rs` 为 `tabs/` 模块；统一 `paint::dim` / `Theme::small_font` / `Palette::contrast_chip` / `Palette::ink_on`，修正 `core::with_alpha` 预乘 alpha 与 Button 聚焦时每帧重绘；移除组件内裸色值与直接 `FontId::proportional` 构造
- Word 文档内搜索：`WordDocument::search_paragraphs` 大小写不敏感匹配段落文本，`page_of_paragraph` / `WordEngine::page_of_paragraph_key` 反查段落所在页；工具栏搜索框显示命中数并提供上 / 下一个命中，跳转时选中段落并滚动到页面；新增模型与界面搜索测试
- Word 表格插入：新增 `WordDocument::insert_table`（结构化构造 `Table`/`TableRow`/`TableCell` 模型后保存重排），功能区「表格」菜单启用 2×2 / 3×3 / 4×4 插入；新增表格计数与渲染单测
- Word 段落级字体格式：新增 `set_paragraph_font_size` / `set_paragraph_color` / `set_paragraph_underline` / `set_paragraph_strike`（经模型 `TextFormatting` 写回并重新排版）；功能区新增下划线 / 删除线 / 字号 / 文字颜色菜单与 ⌘U 快捷切换；扩展模型格式化单测
- Slides 形状描边：新增 `Presentation::shape_stroke`（读取快照 outline 颜色与磅值）；功能区「边框颜色」菜单支持无边框 / 主题描边 / 强调色 / 危险色，「边框粗细」支持 1 / 2 磅并沿用当前描边色；新增描边往返单测
- Slides 幻灯片背景：新增 `Presentation::set_slide_background`（引擎 `set_slide_background`，支持纯色与清除）；功能区「幻灯片背景」菜单提供默认 / 强调色 / 浅强调 / 深色主题色并刷新纹理；新增背景往返单测
- Sheet 单元格样式：`Sheet::cell_style` 缓存 `CellVisualStyle`（加粗 / 斜体 / 删除线 / 字号 / 文字色 / 填充 / 对齐），网格按主题与缓存样式绘制文字颜色 / 字号 / 斜体 / 删除线 / 填充 / 对齐；功能区扩展数字格式（文本 / 科学 / 时间 / 增减小数位）并新增字号 / 文字颜色菜单；新增样式缓存单测与网格渲染差异测试
- Slides 批注操作：新增 `Presentation::set_comment_resolved`（引擎 `set_comment_status`）与 `remove_comment`；批注卡片提供「标记已解决 / 重新打开」与「删除批注」按钮并随主题渲染；新增批注时自动将 legacy 批注格式升级为 modern 以支持解决状态；补充引擎单测与面板交互 kittest 用例
- Slides 批注面板：新增 `SlideComment` 模型与 `Presentation::comments` / `add_slide_comment`（批量快照映射）；工具栏「批注」切换右侧只读面板展示当前页批注作者 / 正文 / 已解决状态与空态；新增引擎写入单测与面板 kittest 用例
- Slides 演讲者备注：`Slide` 暴露 `notes`，`Presentation::set_slide_notes` 走引擎保存；工具栏「演讲者备注」切换底部备注编辑面板（切页自动同步、未保存标记、只读禁用、关闭按钮）；新增引擎往返单测与 kittest 用例
- Word 审阅侧栏：新增 `danmo-word::review` 模块，按需经 BetterOffice `EditSessionCore` 读取批注（正文 JSON 提取、作者、日期、已解决状态）与待处理修订（类型标签 / 作者 / 摘要）；顶部「批注与修订」按钮切换只读审阅侧栏，缺少内容时显示空态；新增 JSON 解析单测与侧栏 kittest 用例
- SplitPane 键盘调整：分割条改为可聚焦 `Role::Splitter`，方向键 ±24px、Shift+方向键 ±8px、Home / End 跳到最小 / 最大并保持最小尺寸约束；新增键盘调整 kittest 用例
- CommandPalette 焦点管理：打开时记录先前焦点并聚焦搜索框（Modal 拦截底层 Tab / 指针），Esc / 执行命令关闭时恢复先前焦点；新增焦点循环与恢复 kittest 用例
- Dialog 焦点管理：打开时聚焦关闭按钮，egui Modal 拦截底层指针与 Tab 焦点，关闭后恢复先前焦点；新增 Dialog Tab 循环与焦点恢复 kittest 用例
- Drawer 焦点陷阱：面板设为 egui 顶层 modal layer，底层控件不再接收指针 / Tab 焦点；打开时聚焦关闭按钮，完全收起后恢复先前焦点；新增 Tab 循环与焦点恢复 kittest 用例
- WebView 策略与失败页：导航 / 新窗口 / 下载策略回调接入 wry（危险协议拦截、http / https / mailto 外部新标签页打开、下载开始 / 完成 / 失败主题化 Notice）；错误状态改为 EmptyState 失败页并提供「重试加载」与「在系统浏览器中打开」，同时隐藏原生子视图；新增策略、事件 drain 与失败页 kittest 用例
- WebView：注入脚本失败显示 Notice 而非静默忽略；`annotate.js` 增加 Node 测试（选择器 / 描述 / fade / 拾取 / 取消 / 高亮）并接入 `cargo test`
- Markdown 代码块搜索：fenced code 内搜索命中计入全局匹配数并叠加普通 / 当前匹配背景，按语法 token 与命中边界切分段落，保持语法着色并支持当前匹配滚动；新增单测与渲染回归测试
- Markdown 代码块语法高亮：新增 `danmo-code-view::highlight_lines` 共享高亮入口，Markdown fenced code 按语言使用 tree-sitter / 回退 tokenizer 并以 `Theme.palette.syntax` 着色，保留语言标签与复制原始源码；新增多语言 / 纯文本 / CJK 换行单测
- PDF 文本层投影分行：以书写方向向量与法线投影 glyph quad 得到 along / cross 区间，行匹配容忍约 20° 方向变化并按 along 排序（统一支持 LTR / RTL / 竖排 / 斜排与小角度曲线文本），空格判定也基于法线宽度；新增 45° 斜排文本分组排序单测
- PDF `/ActualText`：Device `begin_marked_content` / `end_marked_content` 读取 BDC 属性中的 `/ActualText`，支持 UTF-16BE（含 BOM）、UTF-8 与 Latin-1 解码；合并内部 glyph 边界为单个替换 glyph 供搜索 / 选区 / 复制使用；新增解码与边界合并单测（`text_actual.rs`）
- PDF 跨页选区：选区改为 anchor / focus 页面 + glyph，新增 `select_span`；拖拽越过页面时落到距离最近的页面更新 focus；逐页绘制选区范围并按页换行拼接复制文本；新增跨页选区单测
- PDF 搜索归一化：常见拉丁连字（ff / fi / fl / ffi / ffl / st）展开并保持 glyph 归属，软连字符与行尾连字符断行连接（跨行搜索 "hyphen"），新增连字 / 连字符单测；阅读顺序辅助拆分至 `text_order.rs`
- PDF 文本层排版：按书写方向分行（竖排按列、沿书写方向排序），横向按行内间距避免并排栏合并；保守 XY-cut 按竖栏空隙与页眉 / 页脚横向带生成阅读顺序；新增竖排与多栏阅读顺序单测
- 文档表面主题：Markdown（含 Mermaid、diff、表格）、PDF、Word、Sheet、Slides 与 Workbench 主题切换渲染回归测试，确认外壳、工具栏、选区与图表随设计主题重绘；PDF / Word / Sheet / Slides 工具栏与状态文本统一改用 `Theme` 字体角色（`Caption` / `MonoSmall` / `small_font`），移除裸字号
- Markdown 选区交互：补充双击选词与 Shift+方向键扩展选区回归测试（跨块捕获、复制 / 清除保持有效）
- Markdown 选区工具条：Workbench 顶部工具栏在 Markdown 有选区时显示「复制选区」「清除选区」；修复选区捕获在点击工具条的按下帧提前清空导致复制为空的问题，释放帧读取原选区后再清理；新增工具条复制 / 清除回归测试
- Markdown 选区与查找：捕获跨块字符级选区（拖选 / 双击 / Shift 扩展）并提供 `selected_text` / `has_selection` / `copy_selection` / `clear_selection` API；修复当前搜索匹配高亮在渲染首帧被重置的问题，输入查询即定位到首个命中；新增跨块拖选、复制 / 清除与当前匹配重绘测试
- Mermaid ER / 块图样式：`erDiagram` 与 `block-beta` 支持 `classDef` / `class` / `style` 实体 / 节点填充、描边、文字色与线宽，样式与点击外链高亮共存；非法样式 / 未知目标回退源码卡片；新增解析与渲染测试
- Mermaid 类图 / 状态图样式：支持 `classDef`、`cssClass` / `class` 分配、`style` 节点样式（填充 / 描边 / 文字色 / 线宽），节点填充 / 描边 / 文字与高亮遵循样式并随主题回退；非法样式 / 未知节点或类回退源码卡片；新增解析与渲染测试
- Mermaid 块图外链：`block-beta` 节点支持 `click <id> "url"` / `href "url"`，节点暴露 Link 角色、悬停聚焦高亮并使用主题色，点击 / Enter / Space 打开新标签页；非法协议 / 重复或缺失节点回退源码卡片；新增解析与点击测试
- Sheet 删除线：字体功能区新增删除线开关（`StylePatch.strikethrough`），网格按缓存样式绘制删除线
- Mermaid 时序图外链：`sequenceDiagram` participant / actor 支持 `click <id> "url"` / `href "url"`，参与者框暴露 Link 角色并支持悬停聚焦高亮与点击 / Enter / Space 打开新标签页；非法协议 / 重复或缺失参与者回退源码卡片；新增解析与点击测试
- PDF 选词交互：`PageText::word_range` 按行内字母数字 / 下划线扩展单词范围；新增 `select_word` 与 `extend_selection_to`，页面双击选词、Shift 点击保留锚点扩展选区；新增词范围与选词往返单测
- PDF 搜索命中导航：按全文档命中序号循环跳转（同页 / 跨页），当前命中使用强化背景并自动定位页面，工具栏显示 `当前/总数 处 · 页数`；新增跨页命中导航单测
- Mermaid ER 外链：`erDiagram` 支持 `click <Entity> "url"` / `href "url"`（http / https / mailto），实体节点暴露 Link 角色、悬停聚焦高亮并使用主题色，点击 / Enter / Space 打开新标签页；非法协议 / 重复或缺失实体回退源码卡片；新增解析与点击测试
- Mermaid 外链扩展：`classDiagram` 与 `stateDiagram` 支持 `click <id> "url"` / `href "url"`（http / https / mailto），类 / 状态节点暴露 Link 角色、悬停聚焦高亮并使用主题色，点击 / Enter / Space 打开新标签页；非法协议 / 重复或缺失目标回退源码卡片；新增解析与点击测试
- Mermaid flowchart 自定义样式：支持 `classDef` / `class` / `:::class` / `style` 节点填充、描边、文字色与 `stroke-width`，`linkStyle default|index` 边描边、线宽与 `stroke-dasharray` 虚线；十六进制 / none 颜色校验，未知节点 / 类 / 越界 linkStyle / 非法属性回退源码卡片；新增解析与渲染测试
- Mermaid flowchart 外链：支持 `click <id> "url"` / `click <id> href "url"`（仅 http / https / mailto），节点暴露 Link 可访问角色、悬停 / 聚焦强调并使用主题色，点击 / Enter / Space 通过 `OpenUrl` 在新标签页打开；非法协议 / callback / 重复或缺失节点回退源码卡片；新增解析与点击测试
- Mermaid 新增 `block-beta` / `block`：columns 网格、嵌套 block / end 容器、节点形状包装、space 占位、`:span` 跨列、`-->` / `---` 连线与箭头 / 虚线；非法列数 / 未闭合容器 / 未知端点回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `sankey-beta` / `sankey`：CSV 三元组与引号字段、正数值校验、DAG 分层节点列、按流量比例节点高度与三次贝塞尔流带、水平滚动；非法值 / 字段数错误 / 超量回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `gitGraph`：commit（id / tag / NORMAL / REVERSE / HIGHLIGHT）、branch / checkout / switch / merge、多泳道配色与跨泳道连线、id / tag 标注与 tag 胶囊；非法指令 / 重复分支 / 缺失分支回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `journey` 与 `quadrantChart`：journey 支持 title / section、任务 / 1–5 评分点 / 角色图标与卡片；quadrantChart 支持标题、x/y 轴标签、四象限标签与数据点及标注；非法输入回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `timeline`：title / section、多事件冒号分隔、续行事件、竖向时间脊柱、周期标签与自动换行事件卡；非法输入回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `mindmap`：缩进树解析、常见形状包装剥离、`<br/>` 文本替换、`::icon` / `:::class` 忽略、左到右子树高度分配与折线连线；多根 / 过深 / 过宽回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `gantt`：title、`dateFormat YYYY-MM-DD`、section 分组、done / active / crit / milestone 标记、任务 id 与 `after` 依赖、d / w / h / m / s 时长与显式结束日期、日期轴刻度与里程碑菱形；非法或不支持的配置回退源码卡片；新增日期算法、解析与渲染测试
- Mermaid 新增 `pie`：标题（同行 / 下一行）、`showData` 选项、引号 / 非引号标签、扇区渲染与带数值 / 百分比图例、窄宽度自适应半径；非法数据回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `erDiagram`：实体属性块（PK / FK 等标记）、隐式实体、四种基数标记（`||` / `o|` / `}o` / `|{`）、实线 / 虚线关系与标签、`direction`；未支持行回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `stateDiagram` / `stateDiagram-v2`：`[*]` 起止伪状态、状态别名、带标签转移、自转移、`direction`、多个状态居中布局；未支持语法回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `classDiagram`：类与成员列表（含单行 / 多行类块）、继承 / 实现 / 组合 / 聚合 / 关联 / 依赖关系、虚线与空心 / 实心标记、关系标签、`direction LR`；未支持行回退源码卡片；新增解析与渲染测试
- Mermaid 新增 `sequenceDiagram`：participant / actor、solid / dashed 消息（`->>` / `-->>` / `->` / `-->`）、自调用、Note left/right/over、loop / alt / opt / par / critical / break 分组条；未支持语法继续回退源码卡片；新增解析与渲染测试
- Markdown 远程图片完善：按 URL 复用纹理（去掉宽度分桶重复加载）、LRU 纹理缓存（32 张 / 64 MiB）+ 有界失败缓存（64 条）、失败/离线占位按类型显示图标与文案、远程失败提供「重试加载图片」按钮、新增 `MarkdownView::clear_image_cache()` 与缓存/重试测试
- 键盘补齐：Tree / Table 方向键移动行焦点并同步选中、Tree Left / Right 折叠展开、Table 可排序表头键盘切换与排序状态可访问值；Web 演示与组件画廊补充 StatusChip 与 StackedBarChart 展示；WebView 批注叠加层在 prefers-reduced-motion 下关闭过渡
- 测试与文档：Gallery `set_section` 支持第 10 个分区（应用外壳）；`kit_diff` 快照覆盖 10 深色 + 8 浅色分区，a11y golden 覆盖全部 10 分区；新增键盘交互测试与 widget 级动效 / Reduce Motion 测试；同步中英文 README、architecture、roadmap、design-system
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
