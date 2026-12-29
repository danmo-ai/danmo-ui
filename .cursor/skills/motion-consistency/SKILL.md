---
name: motion-consistency
description: 在 danmo-ui 里设计、审查或改动效时使用。动效规则以 docs/design-system.md 第 3.6 节为准。本技能只保留检查步骤。时长来自 Theme.motion，不手写毫秒。
---

# 动效检查

动效规则的唯一规范是 [`docs/design-system.md`](../../../docs/design-system.md) 第 3.6 节。本技能不另写一套时长表。

## 何时使用

- 新过渡、浮层进退场、指示器滑动、进度、加载和骨架。
- 改 `Theme.motion`、弹簧预设或 Reduce Motion。
- 审查“有的地方快、有的地方慢、关掉动画后还在闪”的问题。

改交互合同看第 3.8 节。改布局看第 3.7 节。

## 权威顺序

1. `docs/design-system.md` 第 3.6 节与 `Theme.motion`。
2. `danmo_ui_egui::motion` 与 `danmo_ui_core::motion` 弹簧预设。
3. 已有控件的角色归属：悬停 `hover`，按下 `press`，菜单和命令面板 `overlay`，Dialog 与状态控件 `control`，Collapse 和 Toast `disclosure`，Drawer 默认 `SNAPPY`，进度 `SMOOTH`。

## 检查步骤

1. 写清这次动效的角色，再对第 3.6 节的表选令牌。
2. 不在控件里手写毫秒。`normal` / `slow` 不用于新控件。
3. 只动 opacity、位移和颜色。不用 `BOUNCY`。
4. 入场和退场用同一角色。退场期间保持拦截，离场后再归还焦点。
5. 下一次操作可以打断当前过渡。
6. Reduce Motion 下立即到终态，并不再请求重绘。状态在静止画面里仍可读。

## 交付前

对照第 3.6 节。规范与实现冲突时，先改实现或先改第 3.6 节，不在技能里另写规则。
