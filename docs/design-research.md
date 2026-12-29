# 设计调研：Rust 原生 UI 与 macOS 27

调研时间：2026 年 12 月。本文记录 `docs/design-system.md` 背后的来源和取舍。规范性内容以设计规范为准。

## 1. 结论

- 继续使用 egui。2026 年的几份评测都认为 egui 在输入法和无障碍上较完整，而本仓库的组件、文档表面和 kittest 测试都建立在它之上。
- 从其他 Rust 框架借鉴主题机制，不复制代码。
- 采用 macOS 27 的结构与层级。所有表面保持不透明，不做 Liquid Glass、背景模糊和折射，这样三个桌面平台和 wasm 的表现一致。

## 2. Rust 原生 UI 框架

| 框架 | 许可 | 值得借鉴的机制 | 在本仓库的落点 |
| --- | --- | --- | --- |
| [GPUI Kit](https://github.com/longbridge/gpui-kit/blob/main/docs/STYLING-AND-MOTION.md) | Apache-2.0 | 圆角只来自主题；禁用态把叠在一起的层预混成一次合成 | `spec::radius`；`paint::disabled_on` |
| [Slint Kit](https://slint-kit.dev/guides/themes/) | GPL-3.0 | 按角色组织形状、层级、焦点令牌；每级两层阴影；跟随系统外观 | `Elevation`、`ElevationStyle`；`follow_system_theme` |
| [Rerun re_ui](https://github.com/rerun-io/rerun/blob/main/crates/ui_tools/re_ui/src/design_tokens.rs) | MIT / Apache-2.0 | 对比度规则进测试；用 `FontTweak` 校准字体 | `palette.rs` 对比度测试；`fonts.rs` |
| [Iced 0.14](https://github.com/iced-rs/iced/blob/0.14.0/core/src/theme/palette.rs) | MIT | 在 OKLCH 中调明度得到可读的前景色 | `color::ensure_contrast` |
| [ArtCraft](https://github.com/storytold/craft-libs/blob/main/docs/suite-themes.md) | MIT / Apache-2.0 | 实心强调色保留白字；悬停和按下朝远离文字色的方向变化 | `overlay_contrast_hover/pressed` |
| [libcosmic](https://github.com/pop-os/libcosmic) | MPL-2.0 | 每层容器有自己的表面色 | `bg_group`、`bg_field`、`bg_popover` |
| [Zed theme](https://github.com/zed-industries/zed/blob/main/crates/theme/src/styles/colors.rs) | GPL-3.0 | 实心与幽灵控件分开定义状态 | `control_fill*` 与 `surface_inset*` |
| [Freya](https://github.com/freya-rs/freya)、[Floem](https://github.com/lapce/floem)、[Masonry](https://github.com/linebender/xilem) | MIT / Apache-2.0 | 可继承的样式属性和局部覆盖 | 只取 `ToolbarGroup` 这类轻量上下文，不引入样式级联 |
| [shadcn-egui](https://github.com/oetiker/shadcn-egui) | MIT | 调整暗色文字的 gamma | `style.rs` 的 `text_options` |
| [opencode-rune](https://github.com/anomalyco/opencode-rune) | MIT | 统一的 2 pt 焦点环，默认在外，贴边控件在内 | `paint::focus_ring`、`focus_ring_inside` |

egui 0.37 起的 `StyleProvider` 仍在 `experimental` 特性下，并把焦点和按下合并为同一状态，因此没有采用。

生态参考：[A 2026 Survey of Rust GUI Libraries](https://blog.wybxc.cc/blog/rust-gui-survey-2026/)、[The Rust desktop GUI ecosystem, measured](https://goldstrikearch.github.io/rust-gui-desktop-ecosystem-state/)。

## 3. macOS 27 官方规则

| 规则 | 来源 | 采用方式 |
| --- | --- | --- |
| 侧栏延伸到窗口边缘，选中文字用 semibold | [WWDC26 289](https://developer.apple.com/videos/play/wwdc2026/289/) | 通栏外壳；`ListRow::sidebar` |
| 侧栏图标默认用强调色 | [HIG Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars) | `ListRow::sidebar` |
| 有自由文字时滚动边缘用硬边 | WWDC26 289 | `AppBar` 底部 1 px 分隔线 |
| 工具栏按功能分组，最多三组；文字按钮单独放置；只有一个主操作且在右侧 | [HIG Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars) | `ToolbarGroup` 与规范 4.10 |
| 嵌套圆角与容器同心，并设最小值 | WWDC26 289 | `spec::radius::concentric` |
| 菜单图标克制使用，同组要么都有要么都没有 | [HIG Menus](https://developer.apple.com/design/human-interface-guidelines/menus)、[macOS 27 发布说明](https://developer.apple.com/documentation/macos-release-notes/macos-27-release-notes) | 规范约束；调用方传入的图标照常显示并按组对齐 |
| 禁用的复选框不再着色 | macOS 27 发布说明 | 复选框、单选、开关、主按钮 |
| 切换视图的分段控件有独立外观 | macOS 27 发布说明 | `PillTabs` 与 `Segmented` 区分 |
| 非活动窗口的外壳变淡，选中改为非强调样式 | [WWDC26 269](https://developer.apple.com/videos/play/wwdc2026/269/)、[HIG Windows](https://developer.apple.com/design/human-interface-guidelines/windows) | `window_active`、`selection_inactive` |
| 系统色（蓝 `#0088FF` / `#0091FF` 等） | [HIG Color](https://developer.apple.com/design/human-interface-guidelines/color) | 图形色直接使用；文字和实心填充调明度到 4.5:1 |
| 正文 13 pt，最小 10 pt；控件默认 28×28，最小 20×20 | [HIG Typography](https://developer.apple.com/design/human-interface-guidelines/typography)、[HIG Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) | 保留 13 pt 与 24 / 28 / 32 |
| 中小控件为圆角矩形，大控件可用胶囊 | [WWDC25 310](https://developer.apple.com/videos/play/wwdc2025/310/) | 默认圆角矩形，`capsule(true)` 可选 |
| 分组框的标题在框上方 | [HIG Boxes](https://developer.apple.com/design/human-interface-guidelines/boxes) | `PrefPane` |

## 4. 社区测量

Apple 没有公布这些数值。下表来自第三方对 macOS 26 / 27 的测量，只作参考。

| 项目 | 社区数值（pt） | 本仓库 |
| --- | --- | --- |
| 窗口圆角 | 16 | 对话框 16 |
| 常规按钮圆角 | 6 | 6 |
| 菜单圆角 / 内缩 / 高亮圆角 | 12–13 / 5–6 / 5–10 | 12 / 4 / 8 |
| 分组框圆角 | 12 | 12 |
| 侧栏行高 / 圆角 | 24–32 / 6–8 | 28 / 8 |
| 开关 | 36×16（mini）、44×20（small） | 36×20 |
| 滑块 | 20×16 | 20×16 |
| 工具栏高度 | 52 | 52 |

来源：[cupertino-ui](https://www.cupertino-ui.com/docs/sources)、[macvue](https://github.com/antonreshetov/macvue)、[yab #1308](https://github.com/yetanotherbrowser/yab/pull/1308)、[tsurupdf #167](https://github.com/claudiumio/tsurupdf/pull/167)。

## 5. 没有采用的内容

- Liquid Glass、透明度滑杆和点击回弹：需要背景采样，跨平台成本高。
- 自动隐藏菜单图标：会改变宿主已有菜单的含义。
- SF Pro 与 SF Symbols：许可不允许随跨平台应用分发，继续使用 Inter 和自有图标。
- macOS 的 16 行高：中文需要更宽松的行高，保留 20。
- 高对比度与“显示边框”模式：留作后续。
