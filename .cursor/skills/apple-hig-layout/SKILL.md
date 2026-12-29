---
name: apple-hig-layout
description: 在 danmo-ui 里设计、审查或改布局时使用。布局规则以 docs/design-system.md 第 3.7 节为准。本技能只保留改布局时的检查步骤。颜色、字号、间距刻度、圆角和控件几何仍以设计规范与 danmo_ui_core::spec 为准。
---

# 布局检查

布局规则的唯一规范是 [`docs/design-system.md`](../../../docs/design-system.md) 第 3.7 节。本技能不另写一套构图规则。来源是 Apple HIG 的 Layout 判断，已经收进该节。

## 何时使用

- 新页面、新面板、画廊分区、文档 Surface chrome、空态、表单、检查器。
- 窗口变窄、分栏折叠、Ribbon / 工具栏溢出、正文换行、焦点环被裁切。
- 审查“看起来挤、散、对不齐、主次不分”的布局问题。

改颜色、字号、圆角、按钮状态时，回到设计规范其余各节。改浮层焦点和键盘时用交互技能。改时长、弹簧和 Reduce Motion 时用动效技能。

## 权威顺序

1. `docs/design-system.md` 与 `danmo_ui_core` 令牌：颜色、字体、间距、圆角、控件高度，以及第 3.7 节的布局规则。交互看第 3.8 节，动效看第 3.6 节。
2. 已有布局原语，优先复用：`Card`、`WorkspacePane`、`section_header`、`toolbar`、`Divider`、`Stack`、`SplitPane`、`Row` / `ColSpan`、`AppBar`、`Drawer`、`Collapse`、`Tabs`、`ListRow`、`Tree`。
3. 阅读栏宽用 `Theme.spacing.reading_width`。宽度档用 `spec::layout`。

## 检查步骤

1. 写清这一屏的主内容、控件层、补充层。
2. 按第 3.7 节核对阅读顺序、对齐、分组和渐进披露。
3. 用当前面板的可用宽度对表，不拿整窗宽度代替局部宽度。
4. 窄于 768 时确认辅栏改抽屉或折叠，功能仍可达。
5. 正文和说明走 `reading_width`。并排栏保住最小宽度。
6. 在窄、宽两档查看裁切、重叠、焦点环和末尾操作。CJK 截断用省略号。

## 交付前

对照第 3.7 节和第 6 节。规范与实现冲突时，先改实现或先改第 3.7 节，不在技能里另写规则。
