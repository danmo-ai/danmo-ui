# danmo-ui

[简体中文](README.md) | English

The native design system and document surfaces for Danmo desktop products, built on **egui / eframe + wgpu**. Normal startup never loads Chromium.

This repository owns the **UI layer only**: design tokens, general-purpose components, shell components, and document surfaces for Markdown, code, diff, PDF, images, and Office files. Agent loops, model catalogs, protocol/dialect registries, and other engine internals live elsewhere.

![Component gallery](docs/screenshots/gallery.png)

![Document workbench](docs/screenshots/workbench.png)

![Theme presets](docs/screenshots/themes.png)

![Data views and tables](docs/screenshots/components.png)

![Application chrome](docs/screenshots/chrome.png)

![More controls](docs/screenshots/controls.png)

![Tabs and count badges](docs/screenshots/navigation.png)

![Web demo](docs/screenshots/web-demo.png)

![Web demo · light theme](docs/screenshots/web-demo-light.png)

![Read-only / editable PDF, Word, Sheet and Slides surfaces](docs/screenshots/surfaces.png)

![Mermaid and diff fences](docs/screenshots/markdown-fences.png)

## Status

**Phase 0 / Phase 2 slices are in place** (including PDF, image, Office read-only / editing surfaces, and embedded WebView), and can be built, run, and tested independently:

- **Design system**: Based on the Rust reference implementation's design system (MIT; see `THIRD_PARTY_NOTICES.md`). Component type, geometry, and migration status live in [`docs/design-system.md`](docs/design-system.md). Colours, typography, spacing, radii, and motion share the desktop JSON theme system (`theme.json` as default, `themes.json` providing 47 built-in themes in light / dark modes, named by palette).
- **Feel and motion**: Hover / press overlays cross-fade over 100 ms / 80 ms cubic-out; switches, radio buttons, checkboxes, input focus rings and clear buttons ease smoothly; the Tabs underline, PillTabs / SectionTabs selected pill, and Segmented thumb slide on springs; Select chevrons rotate and popups / tooltips / dialogs / toasts ease in; Loader, Skeleton and TextShimmer sample at 30 fps. Everything respects Reduce Motion (snaps to the target state and stops requesting repaints).
- **Core controls**: Button, IconButton, Field / TextInput / TextArea / InlineInput, InputNumber, Checkbox, CheckboxGroup, RadioGroup, Switch, Select, Segmented, Tabs, Slider, RangeSlider, ColorPicker, DateTimeField, Keycap, Avatar, DiffChanges, ProgressCircle, TextShimmer, StatusChip, and charts (BarChart / LineChart / Sparkline / StackedBarChart on `egui_plot`).
- **Layout components**: Card, Section, Toolbar, Divider, EmptyState, Collapse, ActionCard, WorkspacePane, virtual list, virtualized tree, virtualized table (clickable sortable headers, horizontal scrolling), resizable split panes, Stack, and responsive Row / Col grid.
- **Shell components**: Inspector (kv / list / callout / empty / stack composition helpers), PrefForm / PrefPane (dirty-state tracking), CommandPalette, MenuButton / MenuItem, and `context_menu`.
- **Application chrome**: AppBar, Tooltip (supports opening upward to avoid native WebView occlusion), Drawer (scrim, slide animation, Esc / scrim / close button), Dialog / Confirm, ToastHost.
- **Feedback components**: Badge, CountBadge, StatusDot, StatusChip (actionable process status capsule with tone / pulse / meta / chevron), Notice, Progress, Spinner, Skeleton.
- **Navigation tabs**: Tabs, PillTabs (icon / count), SectionTabs (full-width underline), Segmented.
- **Document surfaces**:
  - **Image**: `ImageView` fits the window by default and supports 10%–800% zoom, drag panning, and double-click fit / actual size. `FrameView` reuses a single texture for a live frame stream and keeps the last frame on decode errors.
  - **Markdown**: headings, body, lists, blockquotes, tables, code blocks, task lists, TOC, search highlighting with next / previous navigation, source mode, local images; streaming rendering (auto-closes unfinished fences with a cursor), diff fences, basic Mermaid flowchart auto-layout, cross-block selection. Remote images are loaded through a host-injected `ImageLoader`.
  - **Code**: line-level virtualization (variable-height wrapped lines use the same offset model), line numbers, tree-sitter syntax highlighting, character-level selection across lines, full-line selection from the gutter, word-wrap toggle, search (materialized matches + n/m counter + Enter / Shift+Enter navigation), copy, and empty states for binary or unreadable files.
  - **Diff**: unified / split views, line numbers, stats, tree-sitter syntax highlighting, `DiffView::from_patch` for git patch review, 20-line folding of unchanged hunks (click to expand, double-click all, header display / fold), word-level highlighting for replaced lines, `]` / `[` change navigation, `j` / `k` line navigation, Esc to clear, ⌘C to copy lines, and the same n/m search navigation as Code.
  - **PDF**: pure-Rust rendering (hayro), continuous scrolling, zoom / fit width, thumbnails, text-layer search, geometric selection, selection copy, and hit highlighting.
  - **Word**: BetterOffice layout and paginated rasterization with page-by-page preview, zoom, text statistics, and copy. Click a paragraph to edit its text; the toolbar applies Body / Heading 1–3, inserts paragraphs above or below, and deletes paragraphs (re-layout after writing back to the model).
  - **Sheet**: BetterOffice opens and recalculates formulas; cell geometry (column widths, row heights, merges) comes from the engine. Drag selection, row / column selection, merge / unmerge, insert / delete rows and columns, border presets (all / outline / inside / none), sticky row and column headers, and frozen panes. Region copy / paste uses TSV and Delete clears the selection. Double-click (or click again) edits a cell in place; the formula bar is editable; undo / redo, dirty state, and `save_bytes`.
  - **Slides**: BetterOffice parsing and per-page rasterization with thumbnails and a reading canvas. The ribbon includes select / text box / rectangle / ellipse / rounded rectangle / line; drag to draw shapes, plus bold / italic / underline / alignment, undo / redo, and delete shape. Selected shapes expose 8 drag handles to move / resize, with arrow-key nudging. Double-click a text box to edit text (bold / italic / underline applies to the selection, or the whole paragraph when nothing is selected). Images can be inserted through a host-provided `with_image_picker`; drag thumbnails to reorder (`move_slide`).
  - **Editing entry point**: All three surfaces use BetterOffice edit sessions (Yrs / change sets) directly, never through MCP or an agent; the host decides when to write back.
  - **Ribbon**: All three surfaces share the `danmo_ui_egui::ribbon` grouped ribbon (icon buttons, centered group titles, dividers between groups, one button-row height). Groups follow BetterOffice's native toolbar (history / slides / tools / font / text formatting / shape formatting / number formatting / color / alignment / insert); unsupported items stay in their native positions, disabled.
  - **Common shortcuts**: Across all three surfaces, ⌘Z / ⇧⌘Z (undo / redo; not exposed by the Word engine), ⌘C / ⌘V (copy / paste — cell text for sheets, shapes for slides), and Delete (clears sheet cells or deletes slide shapes). Slides also support ⌘D to duplicate the current slide and ⌘B / ⌘I for document bold / italic.
  - **Office engine**: DOCX / XLSX / PPTX parsing, layout, formula calculation, and rasterization are handled by [BetterOffice](https://betteroffice.dev) (Apache-2.0, pure Rust); the UI only handles interaction and presentation.
- **Headless Office layer**: `danmo-office` provides unified open / read / save, paragraph indexes, sheet ranges, slide shape outlines, PDF text and search, per-page PNG export, and CSV ↔ workbook conversion for hosts to wrap as built-in tools. See [docs/office.md](docs/office.md).
- **Data protection gate**: `SavePolicy` (Editable / SaveCopyOnly / ReadOnly) and effective capabilities.
- **CJK first**: Inter 440 / 530 / 600 plus system CJK fallback, symbol font fallback, a monochrome Noto Emoji subset, and native egui IME input for Chinese.
- **Accessibility**: Interactive components expose accessible names, component-level kittest interaction tests, and a11y goldens.
- **Previews and visual regression**: Manual kittest PNG renders and kit-diff pixel snapshots.

Not in this repository yet:

- Deeper rich-text and structural editing for Word / Sheet / Slides (run-level styling, comments, revisions, complex row / column operations)
- Remote Markdown image caching / offline placeholders and character-level Markdown selection
- LSP, multi-cursor editing, and full two-way source editing
- More Mermaid diagram types (sequence / class / state, etc.)
- A real-device Chinese IME matrix on Windows / Linux

## Crates

| Crate | Responsibility |
|---|---|
| `danmo-ui-core` | Tokens, JSON themes (47), icons, commands, keybindings, spring motion presets, TestId |
| `danmo-ui-egui` | egui components, layout, font installation, theme application, motion and paint helpers |
| `danmo-shell-egui` | Inspector, PrefForm / PrefPane, CommandPalette, menu helpers |
| `danmo-document-core` | Document host protocol, capabilities, SavePolicy, opaque snapshots |
| `danmo-image` | Image decoding and caching, `ImageView` viewer, `FrameView` live-frame surface |
| `danmo-markdown` | Markdown reading / source mode / TOC / search / basic Mermaid flowcharts |
| `danmo-code-view` | Virtualized code view, tree-sitter syntax highlighting, unified / split diff |
| `danmo-pdf` | Pure-Rust PDF rendering, thumbnails, zoom, text-layer search, geometric selection |
| `danmo-webview` | Embedded wry child WebView (address bar, site icon, back / forward / reload, element annotations) driven by an egui `EmbeddedView` rect |
| `danmo-word` | DOCX surface (BetterOffice paginated preview, paragraph editing, zoom, text copy) |
| `danmo-sheet` | XLSX virtual grid and worksheets (BetterOffice formula recalculation, cell / structure editing) |
| `danmo-slides` | PPTX slide canvas (BetterOffice rasterization, slide / shape / text editing) |
| `danmo-office` | Headless document understanding / editing layer (unified open / read / save, page PNG export, CSV conversion); see [docs/office.md](docs/office.md) |
| `danmo-ui` | Facade and prelude |
| `component-gallery` | Component gallery (example app) |
| `document-workbench` | Document workbench (example app, including the WebView surface) |
| `web-demo` | Browser / WebAssembly component demo |
| `webview-demo` | Native window with an embedded wry WebView (`cargo run -p webview-demo`) |

Dependency direction: product → `danmo-ui` → individual component crates. Component crates never depend on product business logic, databases, or agent runtimes.

## Quick start

Requires Rust **1.100+** (see `rust-toolchain.toml`). The Office engine's `betteroffice-xlsx-render` uses integer bit-operation APIs stabilized in 1.100, so 1.95 cannot compile it.

```bash
cargo run -p component-gallery      # component gallery
cargo run -p document-workbench     # document workbench
```

A working Chinese and symbol font must be available. The system is searched by platform (PingFang / Microsoft YaHei / Noto Sans CJK / Apple Symbols / DejaVu, etc.); override it with:

```bash
export DANMO_UI_CJK_FONT="/path/to/font.ttc#0"
```

## Native WebView (optional)

`danmo-webview` embeds a platform WebView with [wry](https://github.com/tauri-apps/wry). Its rect comes from egui's `EmbeddedView`, and the host positions it by calling `WebViewPanel::sync` in `App::output_hook`.

```bash
cargo run -p webview-demo            # native window + address bar + inline HTML demo
cargo run -p document-workbench      # the "BetterOffice (WebView)" surface in the document tree
```

```rust
let mut panel = WebViewPanel::new("https://betteroffice.dev");
// App::ui(): let window = frame.embedded_views().clone(); panel.show(ui);
// App::output_hook(): panel.sync(window, ctx, &output.platform_output);
```

- The address bar shares `TextInput` and embeds a site icon (HTTPS / HTTP / local); wry page-load callbacks sync the address and history.
- The native child view hides while egui popups are open so menus are never covered. Chrome sitting directly above the WebView can use `Tooltip::above()` / `IconButton::tooltip_above()`.
- **Element annotations**: Picking mode draws a dark scrim, spotlight, element label, and top hint bar inside the page; selection returns the selector, text, and position over IPC. The panel provides an annotation card (element badge, quick intents, multiline input, shortcut) and list (hover highlights the page, delete); "fill into composer" hands the prompt back to the host.
- Linux builds need the system webkit2gtk development packages; the wasm demo does not use this crate.

## Browser demo (optional)

`examples/web-demo` is a standalone WebAssembly demo depending only on the core design-system components (no PDF / Office / tree-sitter) to exercise themes and components in the browser.

```bash
cargo install trunk
cd examples/web-demo
trunk serve
# open http://127.0.0.1:8080
```

You can also preview the same UI in a desktop window with `cargo run -p web-demo`.

Deep links share a section or theme:
`http://127.0.0.1:8080/?section=themes&theme=frost-blue&mode=light`.
Sections: `overview` / `themes` / `buttons` / `inputs` / `feedback` / `layout` / `chrome`;
themes use ids from `all_themes()` (such as `graphite-blue` / `fog-teal` / `night-blue` / `frost-blue`); appearance uses `mode=dark|light`.
Drawer deep link: `?section=chrome&drawer=right` (`left` or `right`).

Browsers have no system CJK fonts, so the demo embeds two subset Noto Sans SC faces (400 / 600, OFL, about 100 KB each). Desktop behaviour is unchanged and still prefers system CJK fonts.

Native desktop remains the default target and never loads Chromium on normal startup; the Web demo is an optional preview entry point.

![Web demo · themes](docs/screenshots/web-demo-themes.png)

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p web-demo --target wasm32-unknown-unknown
```

Manual preview renders (require a working wgpu adapter):

```bash
cargo test -p component-gallery --test preview -- --ignored --nocapture
cargo test -p component-gallery --test preview_extra -- --ignored --nocapture
cargo test -p document-workbench --test preview -- --ignored --nocapture
cargo test -p document-workbench --test preview_extra -- --ignored --nocapture

# a11y golden / pixel snapshots (kit-diff needs a GPU)
UPDATE_A11Y_GOLDEN=1 cargo test -p component-gallery --test a11y_golden
UPDATE_KIT_SNAPSHOTS=1 cargo test -p component-gallery --test kit_diff -- --ignored
```

PNG output is written to `target/` at the repository root.

## Design constraints

- Colours, typography, spacing, and radii come only from `danmo-ui-core`; components never hardcode them.
- Motion only changes opacity, position, and colour, with no bounce. Easing / springs and durations are read from the `motion` module and Theme `Motion`; Reduce Motion switches instantaneously and stops requesting repaints.
- Themes use the desktop JSON tokens: `theme.json` is the default and `themes.json` overrides tokens per theme; `danmo-ui-core` resolves them into a native `Palette` without CSS.
- Components are unaware of sessions, projects, agents, databases, or other product concepts. Agent workflow primitives (MessageBubble / Composer / ToolCard) and page compositions live in `danmo-work/native`, outside this repository.
- Document surfaces are implemented independently with no shared content model; only lifecycle, capabilities, opaque snapshots, and save policies are shared.
- Documents that cannot be safely written back are read-only or save-copy-only; agents must create a snapshot before editing.
- UI and agents connect through explicit APIs / DTOs, never treating agent data directories as an implicit protocol.
- Icons are built-in vector drawing with no icon-font downloads.

## Fonts

- Inter 440 / 530 / 600 are bundled static faces (SIL OFL) for body, UI labels, and headings; epaint does not synthesize weights, so all three files are required.
- Desktop prefers system CJK fonts (PingFang / Microsoft YaHei / Noto Sans CJK) plus symbol fonts, with a bundled monochrome Noto Emoji subset as the last fallback so emoji render instead of tofu.
- The Web demo bundles two subset Noto Sans SC faces (400 / 600, OFL); see `examples/web-demo/assets/OFL.txt`.
- Desktop CJK fonts can be overridden with `DANMO_UI_CJK_FONT`.

## Third-party code

- PdfCraft text layer (MIT OR Apache-2.0)
- BetterOffice (Apache-2.0): DOCX / XLSX / PPTX parsing, layout, formula calculation, and rasterization
- wry (Apache-2.0 OR MIT), hayro (MIT OR Apache-2.0)
- Inter / Noto Sans SC / Noto Emoji (SIL OFL 1.1)
- Full notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Documentation

- [Architecture and implementation](docs/architecture.md)
- [Design system](docs/design-system.md)
- [Headless Office layer](docs/office.md)
- [Roadmap and boundaries](docs/roadmap.md)
- [Contributing](CONTRIBUTING.md)

## License

MIT © 2026 Danmo AI
