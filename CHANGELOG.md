# Changelog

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
