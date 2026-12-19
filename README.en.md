# danmo-ui

[简体中文](README.md) | English

[![License](https://img.shields.io/github/license/danmo-ai/danmo-ui)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.100-orange)](https://www.rust-lang.org/)

The **native design system and document surfaces** for Danmo desktop products, built on **egui / eframe + wgpu**. Normal startup never loads Chromium.

This repository owns the **UI layer only**: design tokens, general-purpose components, shell components, and document surfaces for Markdown, code, diff, PDF, images, Word, Sheet, Slides, and embedded WebView. Agent loops, model catalogs, protocol / dialect registries, and other engine internals live in [danmo-agent](https://github.com/danmo-ai/danmo-agent) and [danmo-work](https://github.com/danmo-ai/danmo-work).

`danmo-work/native` consumes this repository for components, themes, and document surfaces; product workflow primitives (MessageBubble / Composer / ToolCard / session layout) remain in the host.

![Component gallery](docs/screenshots/gallery.png)

![Document workbench](docs/screenshots/workbench.png)

![Theme presets](docs/screenshots/themes.png)

![Data views and tables](docs/screenshots/components.png)

![Application chrome](docs/screenshots/chrome.png)

![More controls](docs/screenshots/controls.png)

![Tabs and count badges](docs/screenshots/navigation.png)

![Web demo · themes](docs/screenshots/web-demo-themes.png)

![Web demo](docs/screenshots/web-demo.png)

![Web demo · light theme](docs/screenshots/web-demo-light.png)

![Read-only / editable PDF, Word, Sheet and Slides surfaces](docs/screenshots/surfaces.png)

![Mermaid and diff fences](docs/screenshots/markdown-fences.png)

## Status

**The UI / Surface layer is closed out** (including PDF, image, Office read-only / editing surfaces, the headless Office layer, and embedded WebView), and can be built, run, and tested independently:

- **Design system**: based on the Rust reference implementation's design system (MIT; see `THIRD_PARTY_NOTICES.md`). Component type, geometry, and migration status live in [docs/design-system.md](docs/design-system.md); §4.2.1 defines host product-page button hierarchy, sizes, icon semantics, and localized terminology. Colours, typography, spacing, radii, and motion share the desktop JSON theme system (`theme.json` default; `themes.json` provides 47 built-in themes in light / dark modes, named by palette).
- **Feel and motion**: hover / press overlays cross-fade over 100 ms / 80 ms cubic-out; switches, radio buttons, checkboxes, input focus rings, and clear buttons ease smoothly; Tabs underline, PillTabs / SectionTabs selected pill, and Segmented thumb slide on springs; Select chevrons rotate and popups / tooltips / dialogs / toasts ease in; Loader, Skeleton, and TextShimmer sample at 30 fps. Everything respects Reduce Motion (snaps to target state and stops requesting repaints).
- **Core controls**: Button, IconButton, Field / TextInput (supports `password` masking and `quiet` shadowless search state) / TextArea / InlineInput, InputNumber, Checkbox, CheckboxGroup, RadioGroup, Switch, Select, Segmented (with `quiet` view switcher), Tabs, Slider, RangeSlider, ColorPicker, DateTimeField, Keycap, Avatar, DiffChanges, ProgressCircle, TextShimmer, StatusChip, and charts (BarChart / LineChart / Sparkline / StackedBarChart on `egui_plot`).
- **Layout components**: Card, Section, Toolbar, Divider, EmptyState, Collapse, ActionCard, WorkspacePane, virtual list, virtualized tree, virtualized table (clickable sortable headers, horizontal scrolling), resizable split panes, Stack, and responsive Row / Col grid; ListRow supports `neutral_selected` navigation selection (no accent rail).
- **Shell components**: Inspector (kv / list / callout / empty / stack helpers), PrefForm / PrefPane (dirty-state tracking), CommandPalette (modal focus trap and focus restoration), MenuButton / MenuItem, and right-click `context_menu`.
- **Application chrome**: AppBar, Tooltip (supports opening upward to avoid native WebView occlusion), Drawer (scrim, slide animation, Esc / scrim / close, modal focus trap and restoration), Dialog / Confirm (modal focus trap and restoration), ToastHost.
- **Feedback**: Badge, CountBadge, StatusDot, StatusChip (actionable status capsule with tone / pulse / meta / chevron), Notice, Progress, Spinner, Skeleton.
- **Navigation tabs**: Tabs, PillTabs (icon / count), SectionTabs (full-width underline), Segmented — shared roving focus with arrow / Home / End navigation.
- **Accessibility**: interactive components expose accessible names; Select opens / chooses from the keyboard and returns focus on Escape; SplitPane dividers resize with arrows; Tree / Table support keyboard row navigation and sorting; ImageView supports keyboard zoom / pan; charts expose accessible summaries; covered by kittest interaction tests, keyboard tests, and a11y goldens.
- **Previews and visual regression**: manual kittest PNG renders and kit-diff pixel snapshots.

## Document surfaces

- **Image**: `ImageView` fits the window by default and supports 10%–800% zoom, drag panning, double-click fit / actual size, and keyboard zoom / pan. `FrameView` reuses one texture for a live frame stream and keeps the last frame on decode errors.
- **Markdown**: headings, body, lists, blockquotes, tables (left / center / right alignment from separator rows), footnote references and definitions, inline / block math (common TeX to readable Unicode), safe inline / block HTML (common tags and entity decoding; script / style blocks dropped), inline links (http / https / mailto with hover URL and new-tab open), code blocks, task lists, TOC, search highlight with next / previous, source mode, local images, `compact(true)` narrow-panel typography; streaming rendering (auto-closes unfinished fences + caret), syntax-highlighted code blocks with search highlight, diff fences; cross-block character selection (independent selection model exposing `selection_state` and `insertion_point`; double-click word, triple-click line, Shift+arrow extension, ⌘A / ⌘C / Esc) with selection copy / clear APIs; host-injected `ImageLoader` for remote images (LRU texture / failure caches, typed placeholders, retry).
  - Mermaid: flowchart (nested `subgraph` groups, edge labels), sequence (autonumber + activation bars), class (annotations), state, ER, pie, gantt, mindmap, timeline, journey, quadrant, gitGraph, sankey, block, requirement, xychart (bar / line), kanban, packet, and architecture; every type except xychart supports `click` / `href` links (http / https / mailto only, focusable Link role + Enter / Space) and `classDef` / `class` / `style` node styling; invalid styles / unknown targets / repeated clicks fall back to the source card.
- **Code**: line-level virtualization (variable-height wrapped lines share the same offset model), line numbers, tree-sitter syntax highlighting, cross-line character selection and gutter full-line selection, word-wrap toggle, top find bar (⌘F, n/m count, previous / next, case-sensitive, whole-word, replace current / all, Esc clear), go-to-line (⌘G), bracket / quote auto-pairing and matching-bracket highlight, multi-line Tab / Shift+Tab indent, Enter auto-indent, ⌘/ line comments, Alt+↑/↓ line moves, ⌘D duplicate line, ⌘⇧K delete line, single-buffer raw editing + undo / redo, copy, binary / unreadable empty states.
- **Diff**: unified / split views, line numbers, stats, tree-sitter syntax highlighting, `DiffView::from_patch` for git patches, 20-line folding of unchanged hunks (click to expand, double-click all, header toggle), word-level highlighting on replaced lines, `]` / `[` change navigation, `j` / `k` line navigation, Esc clear, ⌘C copy line, same n/m search navigation as Code.
- **PDF**: pure-Rust rendering (hayro), continuous scrolling, page-number jump and copy-all-text, zoom / fit width / fit page / actual size, 90° page rotation (synced thumbnails / selection / link coordinates), thumbnails and document outline (nested `/Outlines` bookmarks with explicit / named destinations, click to jump), text-layer search (per-match navigation and strengthened current-hit highlight), single- and cross-page geometric selection (double-click word, Shift-click extend), selection copy, hit highlighting; link annotations render as focusable Link regions (hover highlight; URI links open in a new tab on click / Enter / Space for http / https / mailto; internal `/Dest` / `GoTo` jump to their page); text layer handles `/ActualText`, vertical writing order, arc / path text merging, multi-column / header-footer reading order; search folds ligatures and hyphenated line breaks.
- **Word** (BetterOffice DOCX layout and paginated rasterization; page-by-page scroll, zoom, text stats and copy; click a paragraph to edit):
  - Text and paragraphs: Body / Heading 1–3 plus document-specific paragraph styles, bold / italic / underline / strikethrough / font family and size / character spacing / text color / highlight / super- and subscript / small caps / all caps / hidden text, run-level range formatting (`format_range`); insert above / below, delete, move paragraph up / down, justify / distribute, right-to-left; line spacing, paragraph spacing, keep-with-next / keep-lines-together / widow control, indent increase / decrease and first-line / hanging / right-indent presets, custom tab stops, page-break-before, paragraph shading / borders; bullet / numbered lists (9 levels, increase / decrease level, clear list).
  - Page: portrait / landscape, narrow / normal / wide margins, A3 / A4 / A5 / Letter / Legal paper, vertical alignment top / center / bottom / both, page borders; default / different-first-page / odd-even headers and footers with toggles; text watermark; one to four equal columns, 18 / 36 / 54 pt column spacing and separator line; automatic footer page numbers (plain / page and total / Chinese 第 X 页 / 共 Y 页), page-number formats (decimal / Roman / letters), and start numbering at 1.
  - Tables and insertion: insert 2×2 / 3×3 / 4×4 tables; row / column insert and delete, delete table, merge right / down, split cells, widen / narrow a column by 24 pt, distribute widths; table style (cell shading / borders / vertical alignment / repeating header); table layout (row heights 24 / 36 pt, exact 36 pt, automatic; prevent / allow row splitting; cell margins; cell text direction; table alignment and autofit / fixed layout); hyperlink paragraph; inline image insertion through a host image picker (media part and relationship written on save); footnotes / endnotes with the note bar.
  - Review and search: comments and tracked-changes sidebar (`resolve_revision` accept / reject per revision; add / resolve / reopen / edit / reply / delete comments), run-range font / color actions; in-document search and replace (hit count, previous / next, select paragraph and scroll, replace current / all), heading outline menu; ⌘Z / ⇧⌘Z up to 64 snapshot steps.
- **Sheet** (BetterOffice opens and recalculates formulas; geometry comes from the engine):
  - Grid and editing: drag selection, row / column selection, merge / unmerge, insert / delete rows and columns, border presets, frozen panes, row-height / column-width presets / reset / `autofit_columns`; double-click or click-again cell editing, editable formula bar, TSV copy / paste, Delete clears, undo / redo, dirty state and `save_bytes`.
  - Formatting and data: number formats (automatic / text / number / percent / scientific / currency / date / time / decimals), font / size / color / fill / alignment / wrap / borders; format painter (copy / tile apply / clear clipboard / clear selection formatting); fill down / right with relative-formula translation; range sort (ascending / descending, preserving styles and translating formulas); conditional formats (cellIs rules, color presets, apply / clear, per-rule delete, highest-priority fill / color / bold).
  - Find and workbook: workbook-wide find / ⌘F (case-sensitive toggle, n/m, previous / next, highlight hits, replace current / all text cells skipping formulas); sheet add / rename / move left / right / delete; named-range bar; auto-filter toggle with header dropdown indicator; hyperlink bar (insert / remove, accent underline, ⌘-click opens).
- **Slides** (BetterOffice parsing and per-page rasterization, thumbnails and reading canvas):
  - Editing: select / text box / rectangle / ellipse / rounded rectangle / line, drag to draw; 8 drag handles, arrow-key nudging; double-click text editing (selection-level bold / italic / underline / strikethrough / text color; multi-paragraph edits preserve run styles, bullets, and alignment); copy / paste keeps fill, stroke, and text; image insertion (host picker); table row insertion above / below, column insertion left / right (split width or copy source column width), delete rows / columns, double-click cell editing.
  - Layout and appearance: new / duplicate / delete slide, thumbnail drag reordering, ⌘D duplicate; slide settings layout switch (automatic placeholder matching) and theme-color solid background; bullet toggle; border color / width, align to slide, bring to front / send to back / move forward / backward, shape adjustment presets (rounded corners / star / arrows / triangle / chevron); speaker notes; comments panel (resolve / reopen / reply / delete).
  - Search, replace, and shortcuts: deck-wide shape text search (n/m, previous / next, selects shape); replace toggle with replace / replace all preserving paragraph alignment, bullets, and run styles. All three surfaces share ⌘Z / ⇧⌘Z, ⌘C / ⌘V, Delete; Slides adds ⌘D / ⌘B / ⌘I.
- **Editing entry point**: all three surfaces use BetterOffice edit sessions (Yrs / change sets) directly, never MCP or an agent; the host decides when to write back.
- **Ribbon**: all three surfaces share `danmo_ui_egui::ribbon` grouped ribbon (icon buttons + centered group titles + dividers, uniform button-row height; groups follow BetterOffice's native toolbar; unsupported items stay in place, disabled).
- **Office engine**: DOCX / XLSX / PPTX parsing, layout, formula calculation, and rasterization are handled by [BetterOffice](https://betteroffice.dev) (Apache-2.0, pure Rust); the UI only handles interaction and presentation.
- **Headless Office layer**: `danmo-office` provides unified open / read / save, paragraph indexes, cell ranges, slide shape outlines, PDF text and search, per-page PNG export, and CSV ↔ workbook conversion for hosts to wrap as built-in tools. See [docs/office.md](docs/office.md).
- **Data protection gate**: `SavePolicy` (Editable / SaveCopyOnly / ReadOnly) and effective capabilities; documents that cannot be safely written back are read-only or copy-only.
- **CJK first**: Inter 440 / 530 / 600 plus system CJK fallback, symbol font fallback, a monochrome Noto Emoji subset, and native egui IME input for Chinese.
- **Theme repaint**: Markdown / PDF / Word / Sheet / Slides surfaces (including Mermaid diagrams, toolbars, and selections) repaint with design theme switches.

## Out of scope

The following are outside this repository's current scope or depend on external conditions:

- Agent loop, model catalog, protocol / dialect layer, and product workflow primitives (live in danmo-agent / danmo-work/native)
- Office operations limited by BetterOffice (Sheet row / column hide or move, executing filters, chart creation, some complex shape operations)
- LSP, multi-cursor editing, and full two-way source editing
- PDF complex-corpus regression, a real-device Chinese IME matrix on Windows / Linux, and cross-platform WebView device regression
- Unsupported Mermaid syntax details continue to fall back to source cards

## Crates

| Crate | Responsibility |
|---|---|
| `danmo-ui-core` | Tokens, JSON themes (47), icons, commands, keybindings, spring motion presets, TestId |
| `danmo-ui-egui` | egui components, layout, font installation, theme application, motion and paint helpers |
| `danmo-shell-egui` | Inspector, PrefForm / PrefPane, CommandPalette, menu helpers |
| `danmo-document-core` | Document host protocol, capabilities, SavePolicy, opaque snapshots |
| `danmo-image` | Image decoding / caching, `ImageView` viewer, `FrameView` live-frame surface |
| `danmo-markdown` | Markdown reading / source / search / streaming / selection / safe HTML / math / full Mermaid family |
| `danmo-code-view` | Virtualized code view with raw-source editing, tree-sitter highlighting, unified / split diff |
| `danmo-pdf` | Pure-Rust PDF rendering, thumbnails, outline, zoom, rotation, text-layer search, geometric selection |
| `danmo-webview` | Embedded wry child WebView (address bar, site icon, back / forward / reload, zoom, find-in-page, print, external-link / download policies, failure-page retry, element annotations) driven by an egui `EmbeddedView` rect |
| `danmo-word` | DOCX surface (BetterOffice paginated preview, paragraph / table / review / page-setup editing) |
| `danmo-sheet` | XLSX virtual grid and worksheets (BetterOffice recalculation, cell / structure / format editing) |
| `danmo-slides` | PPTX slide canvas (BetterOffice rasterization, slide / shape / text / table / comment editing) |
| `danmo-office` | Headless document understanding / editing layer (unified open / read / save, per-page PNG export, CSV conversion). See [docs/office.md](docs/office.md) |
| `danmo-ui` | Facade and prelude |
| `component-gallery` | Component gallery (example app) |
| `document-workbench` | Document workbench (example app, including the WebView surface) |
| `web-demo` | Browser / WebAssembly component demo |
| `webview-demo` | Native-window wry WebView example |

Dependency direction: products → `danmo-ui` → component crates. Component crates never depend on product business logic, databases, or agent runtimes.

## Quick start

Requires Rust **1.100+** (see `rust-toolchain.toml`). BetterOffice's `betteroffice-xlsx-render` uses integer bit operations stabilized in 1.100, so 1.95 cannot compile it.

```bash
cargo run -p component-gallery      # component gallery
cargo run -p document-workbench     # document workbench
```

A usable CJK and symbol font is required. Platform fonts are discovered by default (PingFang / Microsoft YaHei / Noto Sans CJK / Apple Symbols / DejaVu, etc.), and can be overridden:

```bash
export DANMO_UI_CJK_FONT="/path/to/font.ttc#0"
```

## Native WebView (optional)

`danmo-webview` embeds a platform WebView via [wry](https://github.com/tauri-apps/wry) positioned from an egui `EmbeddedView` rect; the host calls `WebViewPanel::sync` from `App::output_hook`.

```bash
cargo run -p webview-demo            # native window + address bar + inline HTML demo
cargo run -p document-workbench      # 「BetterOffice（WebView）」surface in the document tree
```

```rust
let mut panel = WebViewPanel::new("https://betteroffice.dev");
// App::ui(): let window = frame.embedded_views().clone(); panel.show(ui);
// App::output_hook(): panel.sync(window, ctx, &output.platform_output);
```

- The address bar uses the shared `TextInput` and inline site icons (HTTPS / HTTP / local); wry callbacks sync URL and history when loading completes
- Child views hide automatically when egui popups open so native views never cover menus; chrome above a WebView (such as tooltips) can use `Tooltip::above()` / `IconButton::tooltip_above()`
- The zoom menu supports zoom in / out / reset (50%–300%, synced through wry `zoom`); find-in-page / ⌘F highlights text nodes with an n/m counter, case-sensitive toggle, previous / next, and DOM restore on close; browser actions include print page
- Element annotation: select mode draws a dimmed backdrop, spotlight, element label, and top hint bar; selection returns selector / text / bounds. The panel shows an annotation card (element badge, quick intents, multiline input, shortcuts) and annotation list (hover highlights the page, delete), and "fill into input" hands it back to the host
- Linux builds need system webkit2gtk development packages; the wasm demo does not use this crate

## Browser demo (optional)

`examples/web-demo` is an independent WebAssembly demo that depends only on design-system core components — no PDF / Office / tree-sitter — for previewing themes and components in a browser.

```bash
cargo install trunk
cd examples/web-demo
trunk serve
# open http://127.0.0.1:8080
```

`cargo run -p web-demo` previews the same UI in a desktop window.

Deep links share a section or theme:
`http://127.0.0.1:8080/?section=themes&theme=frost-blue&mode=light`.
Sections: `overview` / `themes` / `buttons` / `inputs` / `feedback` / `layout` / `chrome`;
themes: ids from `all_themes()` (e.g. `graphite-blue` / `fog-teal` / `night-blue` / `frost-blue`), mode: `mode=dark|light`.
Drawer deep link: `?section=chrome&drawer=right` (`left` or `right`).

Browsers lack system fonts, so the demo bundles two subsetted Noto Sans SC weights (400 / 600, OFL, ~100 KB each);
desktop behaviour is unchanged and still prefers system CJK fonts.

Native desktop remains the default target and normal startup never loads Chromium; the web demo is an optional preview.

## Verification

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p web-demo --target wasm32-unknown-unknown
```

Rendered previews (manual, requires a wgpu adapter):

```bash
cargo test -p component-gallery --test preview -- --ignored --nocapture
cargo test -p component-gallery --test preview_extra -- --ignored --nocapture
cargo test -p document-workbench --test preview -- --ignored --nocapture
cargo test -p document-workbench --test preview_extra -- --ignored --nocapture

# a11y golden / pixel snapshots (kit-diff needs a GPU)
UPDATE_A11Y_GOLDEN=1 cargo test -p component-gallery --test a11y_golden
UPDATE_KIT_SNAPSHOTS=1 cargo test -p component-gallery --test kit_diff -- --ignored
```

PNGs are written under `target/` at the repository root.

## Design constraints

- Colours, fonts, spacing, and radii come only from `danmo-ui-core`; never hardcode them in components.
- Motion only animates opacity, position, and colour — no bounce; easing / springs and durations come from the `motion` module and theme `Motion`, and Reduce Motion switches instantly without requesting repaints.
- Themes reuse the desktop JSON token system: `theme.json` default, `themes.json` token overrides, parsed by `danmo-ui-core` into native `Palette` without CSS.
- Components know nothing about sessions, projects, agents, or databases. Agent workflow primitives (MessageBubble / Composer / ToolCard) and page composition live in `danmo-work/native`.
- Document surfaces are implemented independently without a unified document model; only lifecycle, capability declaration, opaque snapshots, and save policy are shared.
- Documents that cannot be safely written back are read-only or copy-only; agent edits must snapshot first.
- UI and Agent connect through explicit APIs / DTOs; the Agent data directory is never an implicit protocol.
- Icons are built-in vector drawings with no icon-font download.

## Fonts

- Inter 440 / 530 / 600 are bundled static weights (SIL OFL) for UI body, labels, and headings; epaint does not synthesize weights, so all three faces are required.
- Desktop prefers system CJK fonts (PingFang / Microsoft YaHei / Noto Sans CJK) plus symbol fonts, falling back to a bundled monochrome Noto Emoji subset so emoji never render as tofu.
- The web demo bundles two subsetted Noto Sans SC weights (400 / 600, OFL); see `examples/web-demo/assets/OFL.txt`.
- Desktop can override the CJK font path with `DANMO_UI_CJK_FONT`.

## Third-party code

- PdfCraft text layer (MIT OR Apache-2.0)
- BetterOffice (Apache-2.0): DOCX / XLSX / PPTX parsing, layout, formula calculation, and rasterization
- wry (Apache-2.0 OR MIT), hayro (MIT OR Apache-2.0)
- Inter / Noto Sans SC / Noto Emoji (SIL OFL 1.1)
- Full notices: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## Documentation

- [Architecture and implementation notes](docs/architecture.md)
- [Design system](docs/design-system.md)
- [Headless Office layer](docs/office.md)
- [Roadmap and phase boundaries](docs/roadmap.md)
- [CHANGELOG](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)

## License

MIT © 2026 Danmo AI
