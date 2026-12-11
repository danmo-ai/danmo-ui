# 路线图与阶段边界

本仓库承接重构方案中的 **Track B：danmo-ui 与 Native 桌面**，且第一步只做 UI 层。

## 已完成（当前分支）

- Phase 0 基础：workspace、CI、示例宿主、设计令牌、组件测试
- 设计规范：`docs/design-system.md` 以 opencode-rune 为唯一基准；统一 Inter 440/530/600、28pt 控件、surface / ring / elevation 与焦点规则
- 通用组件按规范重写：Button / Select / Field / TextInput / TextArea / Checkbox / Radio / Switch / Menu / Dialog / Toast / Tooltip / Tabs / Badge / Keycap / Avatar
- Phase 2 只读文档：Markdown、代码、Diff、PDF、Word、Sheet、Slides、数据保护门
- 本地 Markdown 图片、tree-sitter 语法着色
- PDF 文本层、几何选区、搜索命中高亮与选区复制
- Shell 基础：Inspector、PrefForm、CommandPalette、MenuButton、ToastHost
- 应用外壳：AppBar、Tooltip、遮罩抽屉（Drawer）
- 导航体系：PillTabs、SectionTabs、CountBadge、Stack 布局原语
- 基础与动效：Skeleton、弹簧动效预设（Reduce Motion 静止）、OKLCH 强调色派生
- 流式 Markdown（自动闭合 fence / 光标）、diff / mermaid fence、跨块选择
- 虚拟化 Table / Tree / List（固定 row_pitch）、滚动条样式系统
- RangeSlider、ColorPicker、DateTimeField（日历弹层）
- a11y golden 与 kit-diff 视觉对拍
- 产品工作流（MessageBubble / Composer / ToolCard / 会话页）在 `danmo-work/native`
- 边界收紧：Composer / ToolCard / MessageBubble 及 Agent 页面组合已从本仓库移除，danmo-ui 只保留通用组件与文档 Surface
- Markdown：Mermaid 基础 flowchart、find 上/下一个、Host 注入的远程图片加载
- Row / Col 响应式栅格、PrefPane、Inspector empty / stack 组合件
- OpenCode Desktop JSON 主题系统（theme.json + 47 套 themes.json）；Slider、InputNumber、RadioGroup、CheckboxGroup、Collapse、ActionCard
- 独立 WebAssembly 组件演示（`examples/web-demo`）
- 中文 / 符号字体回退、可访问名称、kittest 交互与预览

## 下一步

1. **补齐 dq-ui 组件**：Mermaid 更多图表类型、剩余产品专用组件与更完整的设置页示例。
2. **PDF 复杂排版**：多栏、竖排、曲线文本与跨页选择的语料回归。
3. **远程图片与附件**：Markdown 远程图片、缓存与离线占位策略。
4. **Markdown 字符级选择**：代码与 Markdown 的文本框选、复制、查找定位。
5. **IME 矩阵**：Windows / macOS / Linux 中文输入法、候选框位置、滚动跟随。
6. **Office 编辑深化**：已在 BetterOffice 编辑会话之上接入单元格 / 段落 / 形状文字编辑与 `SavePolicy` 写回；下一步是富文本 run 级编辑（加粗 / 字号 / 颜色）、插删行列与形状、批注与修订视图。
7. **Native 主工作流接入**：`danmo-work/native` 已开始只读切片（sessions / turns / 缓冲事件）；下一步接入 Composer 发送与 SSE。
8. **模型设置 UI**：只消费 Host 返回的 DTO，不读写 models.dev 缓存。

## 明确不在本仓库

- Agent Loop、Provider 流式解析、协议 / 方言注册表
- 模型目录同步、快照生成、EffectiveModelSpec 解析
- 小说 / 短剧业务模型
- Go 控制面、Turn Log、工具网关

这些属于 `danmo-agent` 与 `danmo-work`，通过 API 与本仓库衔接。