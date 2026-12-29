---
name: interaction-consistency
description: 在 danmo-ui 里设计、审查或改浮层、焦点、键盘和命令入口时使用。交互规则以 docs/design-system.md 第 3.8 节为准。本技能只保留检查步骤。
---

# 交互检查

交互规则的唯一规范是 [`docs/design-system.md`](../../../docs/design-system.md) 第 3.8 节。本技能不另写一套键盘或浮层合同。

## 何时使用

- 新菜单、Select、Dialog、Drawer、CommandPalette、弹出层。
- 改焦点进入、Escape 关闭、焦点归还、禁用或加载态。
- 审查“只能用鼠标、关掉后焦点丢失、命令找不到”的问题。

改布局看第 3.7 节和布局技能。改时长和弹簧看第 3.6 节和动效技能。

## 权威顺序

1. `docs/design-system.md` 第 3.8 节，以及第 4 节里对应控件的键盘说明。
2. 已有控件：`MenuButton`、`Select`、`Dialog`、`Drawer`、`CommandPalette`。
3. 快捷键文本用 `Keybinding`，不写死平台符号。

## 检查步骤

1. 写清谁打开浮层、焦点进到哪里、Escape 关哪一层。
2. 确认打开后焦点进入浮层，关闭并完全离场后回到触发器。
3. 菜单、Select、命令面板核对方向键、Home / End、Enter、Esc。命令面板的焦点留在搜索框。
4. 模态层确认底层点不到、Tab 出不去。退场期间不能再点里面的控件。
5. 同一时刻只有一个模态浮层。菜单不叠第二层弹出层。
6. 命令有可见入口；命令面板只加速，不充当唯一入口。禁用项不可激活。状态不只靠颜色或动效。

## 交付前

对照第 3.8 节和第 6 节。规范与实现冲突时，先改实现或先改第 3.8 节，不在技能里另写规则。
