# Changelog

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
