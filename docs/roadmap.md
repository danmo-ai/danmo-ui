# 路线图与阶段边界

本仓库承接重构方案中的 **Track B：danmo-ui 与 Native 桌面**，且第一步只做 UI 层。

## 已完成（当前分支）

- macOS 27 风格主题与组件：不透明表面阶梯、同心圆角、统一 elevation、窗口失焦样式、工具栏分组、侧栏行与分组表单，见 `docs/design-research.md`
- Phase 0 基础：workspace、CI、示例宿主、设计令牌、组件测试
- 设计规范：`docs/design-system.md` 以 Rust 参考实现为唯一基准；统一 Inter 440/530/600、28pt 控件、surface / ring / elevation 与焦点规则；中英文 README 同步
- 通用组件按规范重写：Button / Select / Field / TextInput / TextArea / Checkbox / Radio / Switch / Menu / Dialog / Toast / Tooltip / Tabs / Badge / Keycap / Avatar
- 质感与动效：悬停 / 按下 / 选中缓动、滑块与弹层入场、Tabs / PillTabs / SectionTabs / Segmented 指示器弹簧滑动、开关 / 勾选 / 单选 / 滑块纵深、Reduce Motion 覆盖 Loader / Skeleton / TextShimmer 与全部过渡
- 键盘与可访问性：Tabs / PillTabs / SectionTabs / Segmented 方向键 + Home / End 漫游焦点，Select 键盘打开 / 导航 / 选择 / Esc 焦点回归，ImageView 键盘缩放平移；图表可访问摘要与 StackedBarChart 图例
- 预览与回归：a11y golden 覆盖 10 个 Gallery 分区，kit_diff 覆盖 10 深色 + 8 浅色分区；widget 级动效 / Reduce Motion 与键盘交互测试
- Phase 2 只读文档：Markdown、代码、Diff、PDF、Word、Sheet、Slides、数据保护门
- 本地 Markdown 图片、tree-sitter 语法着色
- PDF 文本层、几何选区、搜索命中高亮与选区复制
- PDF 文本层竖排 / 多栏阅读顺序：按书写方向分行与排序，保守 XY-cut 拆分侧栏与页眉 / 页脚横向带
- PDF 搜索归一化：常见拉丁连字展开、软连字符折叠与行尾连字符跨行连接
- PDF 搜索命中导航：按全文档匹配顺序逐个跳转（含同页多命中），当前命中强化高亮并定位到所在页
- PDF 跨页选区：`select_span`、跨页拖拽落到最近页、逐页 glyph 高亮与按页换行拼接复制；双击按词选择与 Shift 点击锚点扩展
- PDF `/ActualText`：解析 marked content 属性（UTF-16BE / UTF-8 / Latin-1），合并内部 glyph 边界生成替换文本 glyph，供搜索 / 选区 / 复制使用
- PDF 旋转 / 斜排文本分行：按书写方向将 glyph quad 投影到 along / cross 轴分组与排序，支持 RTL、竖排、斜排与小角度弯曲文本
- Shell 基础：Inspector、PrefForm、CommandPalette、MenuButton、ToastHost
- 应用外壳：AppBar、Tooltip、遮罩抽屉（Drawer）
- 导航体系：PillTabs、SectionTabs、CountBadge、Stack 布局原语
- 基础与动效：Skeleton、弹簧动效预设（Reduce Motion 静止）、OKLCH 强调色派生
- 流式 Markdown（自动闭合 fence / 光标）、diff / mermaid fence、跨块选择
- 虚拟化 Table / Tree / List（固定 row_pitch）、滚动条样式系统
- RangeSlider、ColorPicker、DateTimeField（日历弹层）
- a11y golden 与 kit-diff 视觉对拍
- 边界收紧：Composer / ToolCard / MessageBubble 及 Agent 页面组合已从本仓库移除，danmo-ui 只保留通用组件与文档 Surface
- Markdown：Mermaid 基础 flowchart 与 sequenceDiagram、find 上/下一个、Host 注入的远程图片加载与缓存 / 重试
- Row / Col 响应式栅格、PrefPane、Inspector empty / stack 组合件
- JSON 主题系统（theme.json，系统蓝亮色 / 暗色）；Slider、InputNumber、RadioGroup、CheckboxGroup、Collapse、ActionCard
- 独立 WebAssembly 组件演示（`examples/web-demo`）
- 中文 / 符号字体回退、单色 Noto Emoji 回退、可访问名称、kittest 交互与预览
- 共享图像 Surface：`ImageView`（缩放 / 平移 / 键盘操作）与 `FrameView`（连续帧纹理复用）
- StatusChip 状态胶囊、StackedBarChart、表格可点击排序表头与横向滚动、DiffView::from_patch
- WebView 元素批注（页面聚光灯、回传 selector / 文本 / 位置、批注卡片与列表）与地址栏站点图标
- Markdown 远程图片：Host 注入 ImageLoader、按 URL 复用纹理、LRU 纹理缓存（32 张 / 64 MiB）、有界失败缓存、离线 / 失败占位与重试
- Mermaid 序列图：sequenceDiagram 的参与者 / actor、实线 / 虚线消息、自调用、Note 与 loop / alt / opt 分组标签
- Mermaid 类图：classDiagram 的类与成员、继承 / 实现 / 组合 / 聚合 / 关联 / 依赖关系（虚线与标记）及关系标签
- Mermaid 状态图：stateDiagram / stateDiagram-v2 的起止伪状态、别名、带标签转移与自转移
- Mermaid ER 图：erDiagram 的实体 / 属性块、主外键标记、四种基数（`||` / `o|` / `}o` / `|{`）与实线 / 虚线关系标签
- Mermaid 饼图：pie 的 title / showData、引号 / 非引号标签、扇区配色与带数值 / 百分比图例
- Mermaid 甘特图：gantt 的 title / dateFormat / section、done / active / crit / milestone、after 依赖、时长与日期范围、日期轴与里程碑菱形
- Mermaid 思维导图：mindmap 的缩进树、形状包装 / 图标 / class 注释剥离、左到右树布局与连线
- Mermaid 时间线：timeline 的 title / section、多事件周期、续行事件、竖向时间脊柱与事件卡
- Mermaid 用户旅程与象限图：journey 的分组 / 1–5 评分点 / 角色；quadrantChart 的四象限标签、轴标签与数据点标注
- Mermaid Git 提交图：gitGraph 的 commit / branch / checkout / switch / merge、id / tag、NORMAL / REVERSE / HIGHLIGHT 样式与多泳道连线
- Mermaid 桑基图：sankey-beta 的 CSV 三元组、引号字段、正数值校验、分层节点列与按流量缩放的贝塞尔流带
- Mermaid 块图：block-beta 的 columns 网格、嵌套 block / end 容器、节点形状、space 占位、`:span` 跨列与 `-->` / `---` 连线
- Mermaid 外链：flowchart / sequenceDiagram / classDiagram / stateDiagram / erDiagram / block-beta 支持 `click <id> "url"` / `href "url"`（仅 http / https / mailto），节点 / 参与者 / 类 / 状态 / 实体 / 块可聚焦、悬停高亮并支持鼠标 / Enter / Space 打开新标签页
- Mermaid 自定义样式：flowchart 的 `classDef` / `:::class` / `class` / `style` 节点填充 / 描边 / 文字 / 线宽与 `linkStyle default|index` 边样式；classDiagram / stateDiagram / erDiagram / block-beta 的 `classDef` / `cssClass` / `class` / `style` 节点样式
- Mermaid 全图类型外链与样式：pie / gantt / mindmap / timeline / journey / quadrantChart / gitGraph / sankey-beta 接入共享 `DiagramDirectives`，支持 `click` / `href` 外链（可聚焦 Link 角色、Enter / Space 打开、悬停高亮）与 `classDef` / `class` / `style` 节点样式（mindmap 支持 `:::class`、带引号目标名）；解析单测与点击 / 样式集成测试覆盖全部类型
- Markdown 字符级选择：跨块拖选与剪贴板复制、双击选词、Shift+方向键扩展、`selected_text` / `has_selection` / `copy_selection` / `clear_selection` API、Workbench 选区复制 / 清除工具条、查找当前匹配高亮与自动定位
- Markdown 独立选区模型：每个文本块记录几何与逻辑偏移，公开 `insertion_point` 插入点与 `selection_state` 锚点 / 焦点 `TextPosition`，自绘跨块选区高亮与 IP 光标；支持三击选行、Shift 点击扩展、⌘A / ⌘C / Esc 与 Workbench 工具条 Enter / Space 键盘激活
- 文档表面主题切换：Markdown（含 Mermaid / diff / 表格）、PDF、Word、Sheet、Slides 与 Workbench 跟随深色 / 浅色与设计主题切换重绘，并加入逐表面渲染回归测试
- Markdown 代码块语法高亮：复用 `danmo-code-view` 共享高亮器（tree-sitter 与行 tokenizer 回退），按主题 `syntax` 色板着色，保留复制的原始源码；搜索命中统计 / 高亮与当前匹配滚动定位同样覆盖代码块
- CodeView 原地编辑：`danmo-code-view` 在当前代码画布内直接启用编辑（保留行号 / 语法高亮 / 选区 / 自动换行，支持键盘编辑、剪贴板、撤销重做与 IME），`danmo-work` 文件面板接入保存 / 取消与写回刷新
- Office 编辑：BetterOffice 编辑会话上的单元格 / 段落 / 形状文字编辑与 `SavePolicy` 写回；无头 `danmo-office` 统一打开 / 读取 / 保存 / 按页 PNG / CSV 转换
- WebView 产品化：导航协议拦截、新窗口外部打开策略、下载开始 / 完成 / 失败提示、失败页重试与系统浏览器打开；工具栏「页面缩放」菜单支持放大 / 缩小 / 重置（50%–300%，经 wry `zoom` 同步）
- Word 审阅侧栏：顶部「批注与修订」按钮打开只读侧栏，经 BetterOffice `EditSessionCore` 解析批注正文 / 作者 / 解决状态与修订类型 / 作者 / 摘要
- Word 段落级格式：模型写回字号 / 文字颜色 / 下划线 / 删除线，功能区菜单与 ⌘U 快捷切换，写回后重新排版
- Word 表格插入：模型构造空 `Table` 块插入段落前后，功能区「表格」菜单提供 2×2 / 3×3 / 4×4 并重新排版
- Word 文档内搜索：工具栏搜索框大小写不敏感匹配段落、命中计数与上 / 下一个命中跳转，选中段落并滚动到首次出现页面
- Word 表格行列操作：模型支持 `table_dimensions` / `table_cell_of_paragraph` 与插入 / 删除表格行列，保留至少一行一列并限制尺寸；功能区「表格行列」菜单对选中单元格所在表格生效并重新排版；新增模型与界面 kittest 用例
- Word run 级选区格式与批注写入：编辑器内选区通过 `WordDocument::format_range` 拆分 run 并应用加粗 / 斜体 / 下划线 / 删除线 / 字号 / 颜色，功能区字体操作按选区或整段分流；审阅面板可为选中段落输入并写入批注（comment range / reference + 正文），读取时从模型注入作者 / 日期 / 状态 / 正文到编辑会话；新增模型与界面测试
- Word 修订接受 / 拒绝：`WordDocument::resolve_revision` 在模型上解包 / 移除 tracked inline，按接受 / 拒绝恢复或保留 run / 段落属性更改，保存后重排；审阅侧栏修订卡片提供「接受 / 拒绝」按钮；新增模型往返与面板 kittest 用例
- PDF 弧线 / 路径文字 flow 排序：直线聚类片段按端点局部方向 / 前向间隙 / 横向偏移合并为单条 flow line（闭环断边保持无环），大角度弧线文字按路径顺序输出并支持搜索命中；新增弧线 flow 与搜索单测
- PDF 链接批注：解析页面 `/Annots` 的 URI Link 与内部 `/Dest` / `GoTo` 批注并按初始变换映射为页面矩形，渲染悬停高亮的可聚焦 Link 区域；外链支持点击 / Enter / Space 新标签页打开（http / https / mailto，拦截 javascript:），内部链接跳转到目标页，当前页取视口重叠面积最大的页面；新增标注提取、外链点击与内部跳页 kittest 用例
- Slides 演讲者备注：底部备注面板读取 / 编辑 / 保存当前页 notes，切页自动同步，只读文档禁用编辑
- Slides 批注面板：读取 BetterOffice 快照批注并映射到幻灯片，工具栏「批注」切换右侧面板列出当前页作者 / 正文 / 解决状态，支持标记已解决 / 重新打开 / 删除与主批注回复（`reply_to_comment`、`parent_id` 分组与内联回复编辑）；提供 `Presentation::add_slide_comment` / `set_comment_resolved` / `remove_comment` / `reply_to_comment` 与 `SlideComment` 模型
- Slides 幻灯片背景与形状描边：`Presentation::set_slide_background` 走引擎设置纯色 / 清除背景，功能区「幻灯片背景」菜单提供主题强调色 / 浅强调 / 深色与默认背景；形状「边框颜色 / 边框粗细」菜单支持无边框、主题描边色与 1 / 2 磅并读取当前 `shape_stroke`
- Slides 形状对齐：新增 `Presentation::align_shape` 与 `ShapeAlignment`，功能区「对齐幻灯片」菜单支持左 / 水平居中 / 右 / 顶 / 垂直居中 / 底对齐；新增对齐往返单测
- Sheet 单元格样式渲染：重载时缓存每格加粗 / 斜体 / 删除线 / 字号 / 文字色 / 填充 / 对齐，网格按样式绘制；功能区补齐数字格式（文本 / 科学 / 时间 / 小数位）、删除线、字号与文字颜色控件
- Sheet 行高列宽：`Workbook::set_row_height` / `set_column_width` 走引擎 `SetRowHeight` / `SetColWidth`，支持预设与重置及范围校验；功能区「行高 / 列宽」菜单应用到选区行列并重新读取几何；新增几何单测
- Sheet 垂直对齐与文本换行：缓存 `vertical_alignment` / `text_wrapping`，网格按顶端 / 居中 / 底端与自动换行绘制；功能区「对齐」组新增「垂直对齐」「文本换行」菜单并写回选区样式；新增样式单测
- Drawer / Dialog / CommandPalette 可访问性：模态层拦截底层指针与 Tab 焦点，打开聚焦关闭按钮 / 搜索框，关闭后恢复先前焦点
- PDF 文档大纲：解析 `/Outlines` 嵌套书签与显式 / 命名目标页码，工具栏「文档大纲」与侧栏缩略图 / 大纲切换、点击跳页
- Word 撤销 / 恢复：`WordDocument` 快照历史栈支持 `undo` / `redo` / `can_undo` / `can_redo`，功能区历史按钮与 ⌘Z / ⇧⌘Z 接入
- Slides 文字格式与层级：删除线、字号预设、文字颜色、上标 / 下标与形状上移一层 / 下移一层
- Sheet 选区填充：向下 / 向右平铺并翻译相对公式，新增「填充」菜单与 `select_range` API
- Word 段落间距 / 行距 / 缩进：模型写回与功能区菜单；支持左 / 右 / 首行 / 悬挂缩进预设与与下段同页 / 段中不分页 / 孤行控制
- Word 段落自定义制表位（左 / 居中 / 右 / 小数点对齐、引导符与预设 / 清除）
- Slides 幻灯片复制按钮、复制图形保留描边、文字编辑条删除线与文字颜色
- Sheet 单元格查找：跨表搜索、⌘F 查找条、n/m 导航与命中高亮
- Word 文档替换：大小写不敏感替换当前 / 全部替换并刷新页面与搜索
- Slides 文本搜索：跨页形状文本搜索、n/m 导航与命中形状选中
- Mermaid flowchart 子图与边标签：`subgraph` 嵌套分组背景框与 `-->|text|` / `-- text -->` 边标签
- WebView 页面内查找：⌘F 查找条、DOM 文本节点 mark 高亮、命中计数与上下导航
- Mermaid sequence 激活条与 autonumber 编号
- Word 标题大纲菜单跳转
- Sheet 自动调整列宽
- Sheet 查找条替换当前 / 全部替换（跳过公式单元格，支持区分大小写开关）
- Word 「表格行列」删除当前表格
- Word 表格单元格向右 / 向下合并与拆分
- Markdown 表格列对齐（左 / 居中 / 右）
- Markdown 行内链接点击（http / https / mailto，新标签页打开）
- Slides 段落项目符号开关
- PDF 页面 90° 旋转视图（含缩略图 / 选区 / 链接坐标）
- Markdown 脚注定义渲染
- WebView 查找区分大小写开关
- Word 段落上移 / 下移与段前分页
- WebView 浏览器菜单打印页面
- Word 项目符号 / 编号列表（模型编号定义 + numbering.xml 写回）
- Word 超链接段落插入（模型 Hyperlink + 关系自动写回）
- Mermaid classDiagram 类注解显示
- Sheet 超链接与工作表标签管理（新建 / 重命名 / 移动 / 删除）
- Slides 跨页查找替换（保留段落与 run 样式）
- Word 页面设置（纵向 / 横向与页边距预设）
- Word 表格样式（底纹 / 边框 / 垂直对齐 / 重复表头行）
- Sheet 条件格式（cellIs 规则写回 + 网格样式渲染；规则列表与单条删除）
- Sheet 命名区域（选区绝对引用命名、公式重算、名称编辑条与删除）
- Sheet 自动筛选范围（写回 SetAutoFilter、筛选首行指示与启用 / 取消）
- Markdown 数学公式（行内 / 块级 TeX 转 Unicode 渲染）
- Word 内联图片插入（模型 Drawing + 宿主图片选择器，Word / Slides 接入系统文件对话框）
- CodeView 画布顶部查找条（⌘F / 计数 / 上下命中 / Esc）
- PDF 页码输入跳转与全文复制
- Word 页眉页脚编辑（默认 / 首页不同 / 奇偶页不同的页眉 / 页脚部件、关系写入与按 section 引用解析）
- Word 文字水印（默认页眉水印写入 / 清除 + 布局请求 headerWatermarks）
- Markdown 安全 HTML 渲染（白名单标签样式 / 实体 / script 与 style 丢弃）
- Word 多栏 section 布局（1–4 栏、栏间距预设与栏间分隔线）
- CodeView 编辑模式查找替换
- Word 字符高亮 / 上下标 / 大小写与隐藏文字、文档动态段落样式与段落底纹 / 边框
- Word 页面边框预设（细 / 粗 / 无边框）
- Slides 表格行 / 列插入与删除（选中表格单元格；支持按原列宽复制插入新列）
- Slides 文本编辑保真（按段落保留 run 样式 / 项目符号 / 对齐）与段落拆分 / 合并 API
- CodeView 多行缩进 / 反缩进、自动缩进与行注释切换
- Mermaid 需求图（requirementDiagram 字段卡片、关系箭头与共享外链 / 样式）
- Mermaid 坐标图（xychart-beta 柱状 / 折线与坐标轴渲染）
- Sheet 选区排序（按当前列升序 / 降序，保留样式与翻译公式）
- Word 页脚自动页码（PAGE / NUMPAGES 域与数字 / 中文样式）
- Slides 幻灯片版式切换（占位符自动匹配与保存保留）
- Slides 形状参数调整（圆角 / 星形 / 箭头 / 三角形 / 燕尾预设）
- Word 表格布局（行高与规则 / 禁止跨页断行 / 单元格内边距）
- Word 表格单元格文字方向（横排 / 顺逆时针竖排）
- Word 段落从右到左排版（bidi / run rtl）
- Word 字体族选择（字体与字号菜单 / run 级字体格式）
- Word 字符间距、两端 / 分散对齐与单元格边框预设
- Word 多级列表（9 级编号定义与增 / 减列表级别）
- Word 纸张尺寸预设（A3 / A4 / A5 / Letter / Legal）
- Word 页码格式与起始页码（十进制 / 罗马 / 字母、重新编号）与页面垂直对齐
- Word 表格水平对齐与自动 / 固定布局
- Word 表格列宽（列宽读取 / 设置、当前列增减、平均分布与 gridSpan 单元格宽度同步）
- CodeView 行移动 / 复制 / 删除与括号引号自动配对
- CodeView 跳转到行（⌘G 行号条与范围校验）
- CodeView 跨行 / 嵌套括号匹配高亮
- Sheet 格式刷（捕获并平铺选区完整格式到目标区域）
- Sheet 清除选区格式（清除样式并恢复自动数字格式）
- Mermaid 看板图（kanban 列 / 卡片布局与共享外链 / 样式）
- Mermaid 报文图（packet-beta 位区间字段布局与共享外链 / 样式）
- Mermaid 架构图（architecture-beta 分组 / 服务 / junction 与端口连线）
- Word 批注解决 / 重新打开 / 删除与锚点清理
- Word 批注编辑与回复（嵌套 parent_id 与审阅面板内联编辑）
- Word 脚注与尾注（FootnoteRef / EndnoteRef 插入、footnotes / endnotes 部件关系与分隔符、编辑 / 删除与注释编辑条）
- Slides 文本框复制保留文字与样式；PDF 适合页面缩放模式
- SplitPane 键盘可达性：分割条暴露 `Role::Splitter`，支持方向键 / Shift+方向键 / Home / End 调整并保持最小尺寸约束

## 下一步

当前 UI / Surface 层的高价值能力已收口；以下事项依赖外部语料、真机环境或 BetterOffice 引擎升级，不再以继续堆叠 UI 功能作为收口条件：

1. **PDF 真实语料回归**：复杂路径文字与真实 PDF 语料的阅读顺序 / 选区回归。
2. **IME 矩阵**：Windows / macOS / Linux 中文输入法、候选框位置、滚动跟随。
3. **Office 引擎能力跟进**：当前层已覆盖段落 / 字体 / 列表 / 表格 / 页面 / 页眉页脚 / 脚注尾注 / 批注修订以及 Sheet / Slides 主要编辑路径；行列隐藏与移动、筛选执行、图表创建、复杂形状旋转等需等待 BetterOffice 开放对应 API 后再接入。
4. **WebView 真机回归**：Windows WebView2 与 Linux WebKitGTK 实机验证与窗口集成细节。
5. **高对比度外观**：在现有令牌上增加高对比度和显示边框选项。

## 明确不在本仓库

- Agent Loop、Provider 流式解析、协议 / 方言注册表
- 模型目录同步、快照生成、EffectiveModelSpec 解析
- 小说 / 短剧业务模型
- Go 控制面、Turn Log、工具网关

这些属于 `danmo-agent` 与 `danmo-work`，通过 API 与本仓库衔接。