# 架构与实现说明

## 1. 依赖方向

```text
component-gallery / document-workbench
                │
                ▼
            danmo-ui (facade)
        ┌───────┼──────────────┐
        ▼       ▼              ▼
 danmo-shell-egui  danmo-markdown  danmo-code-view
        │               │              │
        └───────────────┴──────────────┘
                        ▼
                danmo-document-core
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
- `Typography`：caption 12 / nav 13 / body 14 / title 16 / display 20 / mono 13。
- `Spacing`、`Radius`、`Motion`。

`danmo_ui_egui::apply_theme(ctx, &theme)` 同时设置 egui 的 Dark/Light style 并写入 context，组件通过 `ThemeExt::danmo_theme()` 读取。

字体安装：

- egui 默认字体不含中文；`fonts.rs` 加载系统 CJK 字体作为 Proportional / Monospace 的 fallback。
- 快捷键使用 ⌘ / ⇧ / ↑ 等符号，额外加载系统符号字体，避免缺字 panic。
- 不内嵌大型 CJK 字体，保持仓库体积。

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
- Sheet 的单元格、公式由将来的 GridCraft 适配器定义。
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
- 代码块提供语言标签与复制按钮；暂不做语法高亮（代码 Surface 已有 tokenizer，后续可复用）。
- 图片当前渲染为占位文本，等待图片加载策略落地。

## 5. 代码视图

- `ropey` 保存文本缓冲，行级虚拟化只绘制可见行。
- 行号、选择区间、搜索高亮、复制快捷键均在手绘 canvas 中完成。
- 语法着色由 `syntax::tokenize_line` 提供，`TokenKind` 是 tree-sitter 接入的替换点。
- `Language` 从扩展名推断；未知语言退化为纯文本。
- 大文件不进行全量行布局，只对可见行创建 `LayoutJob`。

## 6. Diff

- `similar::TextDiff::from_lines` 生成操作序列。
- Replace 操作把删除行与插入行按序配对，供分栏视图对齐。
- 统一视图把 Replace 展开为「删除行 + 插入行」。
- 分栏视图左右两侧按最长行计算内容宽度，放在水平滚动区域，避免截断长行。
- 统计新增 / 删除行数；语法着色复用代码视图 tokenizer。

## 7. Shell 组件

- `Inspector`：右栏标题、副标题、可折叠 section（状态存入 egui memory）。
- `PrefForm`：两列表单，label / description / control，`PrefFormState::dirty` 聚合变更。
- `CommandPalette`：模糊评分、分类、快捷键展示、↑↓ / Enter / Esc、点击背景关闭；打开时自动聚焦搜索框。

## 8. 可访问性与测试

- 所有可交互自定义组件调用 `Response::widget_info` 或 `accessible_name`，保证屏幕阅读器与 kittest 查询可用。
- kittest 渲染会检查未命名输入控件；CI 中运行的组件测试覆盖按钮、命令面板、主题切换、搜索。
- 预览测试标记为 `#[ignore]`，手动渲染 PNG 用于视觉评审，避免无 GPU 的 CI 失败。

## 9. 已知边界

- 未实现字符级文本选择（代码 / Markdown 目前为块级选择或整段选择）。
- 未做 Windows / Linux 中文 IME 真机矩阵，只保留设备测试入口。
- 未做 PDF、Office、图片解码。
- 未引入 tree-sitter，tokenizer 为单行、无状态的保守实现。