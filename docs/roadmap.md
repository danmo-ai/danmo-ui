# 路线图与阶段边界

本仓库承接重构方案中的 **Track B：danmo-ui 与 Native 桌面**，且第一步只做 UI 层。

## 已完成（当前分支）

- Phase 0 基础：workspace、CI、示例宿主、设计令牌、组件测试
- Phase 2 只读文档：Markdown、代码、Diff、数据保护门
- Shell 基础：Inspector、PrefForm、CommandPalette
- 中文 / 符号字体回退、可访问名称、kittest 交互与预览

## 下一步

1. **PDF Surface**：连续滚动、缩放、缩略图、文本选择与搜索；需要确定 PDF 渲染后端与许可。
2. **图片与附件**：Markdown 图片加载、缓存与离线占位策略。
3. **tree-sitter**：替换单行 tokenizer，加入 Rust / Go / TS / Python / JSON / TOML 语法与 fixture。
4. **字符级选择**：代码与 Markdown 的文本框选、复制、查找定位。
5. **IME 矩阵**：Windows / macOS / Linux 中文输入法、候选框位置、滚动跟随。
6. **Office 只读**：WordCraft / GridCraft / DeckCraft 的只读 Surface 与 `SavePolicy` 联动。
7. **Native 主工作流**：会话侧栏、Agent Stream、Composer、Plan、Trajectory，对接 Go 控制面 HTTP/SSE。
8. **模型设置 UI**：只消费 Host 返回的 DTO，不读写 models.dev 缓存。

## 明确不在本仓库

- Agent Loop、Provider 流式解析、协议 / 方言注册表
- 模型目录同步、快照生成、EffectiveModelSpec 解析
- 小说 / 短剧业务模型
- Go 控制面、Turn Log、工具网关

这些属于 `danmo-agent` 与 `danmo-work`，通过 API 与本仓库衔接。