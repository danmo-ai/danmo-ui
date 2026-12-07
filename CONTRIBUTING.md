# 贡献指南

## 开发环境

- Rust 1.95+（`rust-toolchain.toml`）
- macOS / Linux / Windows
- 系统 CJK 字体（用于中文渲染）

## 必跑检查

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

UI 改动请在 `component-gallery` 与 `document-workbench` 中实际查看效果，并更新 `docs/screenshots/`（可选）。

## 代码约定

- 颜色 / 字号 / 间距 / 圆角必须来自 `danmo-ui-core`，不要硬编码。
- 组件不引入产品业务类型（Session、Project、Turn、Agent 等）。
- 新增可交互组件必须：
  - 使用 `Sense::click()`（自动支持键盘 Space / Enter）
  - 提供可访问名称（`WidgetInfo` / `accessible_name`）
  - 添加 kittest 交互测试或组件预览
- 文本使用 `TextRole`；中文换行、CJK 宽度按 2 列处理。
- 性能敏感列表使用虚拟化，不要每帧全量布局。
- 文档以中文为主，标识符保持英文。

## 提交

- 一个提交只做一件事；示例与库变更可以分开。
- 提交信息使用 `type(scope): summary`，例如 `feat(ui): add segmented control`。