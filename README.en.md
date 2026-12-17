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
- **Shell components**: Inspector (kv / list / callout / empty / stack composition helpers), PrefForm / PrefPane (dirty-state tracking), CommandPalette (modal focus trap and focus restoration on close), MenuButton / MenuItem, and `context_menu`.
- **Application chrome**: AppBar, Tooltip (supports opening upward to avoid native WebView occlusion), Drawer (scrim, slide animation, Esc / scrim / close button, modal focus trap and focus restoration on close), Dialog / Confirm (modal focus trap and focus restoration), ToastHost.
- **Feedback components**: Badge, CountBadge, StatusDot, StatusChip (actionable process status capsule with tone / pulse / meta / chevron), Notice, Progress, Spinner, Skeleton.
- **Navigation tabs**: Tabs, PillTabs (icon / count), SectionTabs (full-width underline), Segmented.
- **Document surfaces**:
  - **Image**: `ImageView` fits the window by default and supports 10%–800% zoom, drag panning, and double-click fit / actual size. `FrameView` reuses a single texture for a live frame stream and keeps the last frame on decode errors.
  - **Markdown**: headings, body, lists, blockquotes, tables (left / center / right column alignment from separator markers), footnote references and definitions, inline and block math (common TeX converted to readable Unicode with superscripts / subscripts / fractions / roots / Greek letters and operators), safe inline and block HTML (common tags and entity decoding; script / style blocks dropped), inline links (http / https / mailto with hover URL and click to open in a new tab), code blocks, task lists, TOC, search highlighting with next / previous navigation, source mode, local images; streaming rendering (auto-closes unfinished fences with a cursor), syntax-highlighted code blocks with search highlighting, diff fences, basic Mermaid flowchart / sequence / class / state / ER / pie / gantt / mindmap / timeline / journey / quadrant / gitGraph / sankey / block chart layout, cross-block character selection (independent selection model exposing `selection_state` anchor / focus and `insertion_point`; painted selection highlights and IP caret; double-click word, triple-click line, Shift+arrow extension, ⌘A / ⌘C / Esc) with selection query / copy / clear APIs, keyboard-accessible Workbench selection copy / clear toolbar actions (Tab / Enter / Space), and current-match search highlight navigation. Remote images are loaded through a host-injected `ImageLoader` with an LRU texture cache, offline / failure placeholders, and retry.
  - **Code**: line-level virtualization (variable-height wrapped lines use the same offset model), line numbers, tree-sitter syntax highlighting, character-level selection across lines, full-line selection from the gutter, word-wrap toggle, an in-surface find bar (⌘F, materialized matches + n/m counter + Enter / Shift+Enter and previous / next buttons, replace-current / replace-all while editing, Esc to close and clear), copy, and empty states for binary or unreadable files.
  - **Diff**: unified / split views, line numbers, stats, tree-sitter syntax highlighting, `DiffView::from_patch` for git patch review, 20-line folding of unchanged hunks (click to expand, double-click all, header display / fold), word-level highlighting for replaced lines, `]` / `[` change navigation, `j` / `k` line navigation, Esc to clear, ⌘C to copy lines, and the same n/m search navigation as Code.
  - **PDF**: pure-Rust rendering (hayro), continuous scrolling, page-number jump input and copy-all-text, zoom / fit width / fit page / actual size, 90° page rotation (synced thumbnails / selection / link coordinates), thumbnails and a document outline (nested `/Outlines` bookmarks with explicit / named destinations, sidebar thumbnail / outline switching, click to jump), text-layer search with per-match navigation and strengthened current-hit highlight, single- and cross-page geometric selection (double-click word, Shift-click extend), selection copy, hit highlighting, and clickable link annotations exposed as focusable Link regions (hover highlight; external URI links open in a new tab with click / Enter / Space for http / https / mailto, internal `/Dest` / `GoTo` links jump to their page); the text layer handles `/ActualText`, orders vertical writing, merges large-angle arc / path text fragments into one flow line, orders multi-column / header-footer reading order, and search folds ligatures and hyphenated line breaks.
  - **Word**: BetterOffice layout and paginated rasterization with page-by-page preview, zoom, text statistics, and copy. Click a paragraph to edit its text; the toolbar applies Body / Heading 1–3, bold / italic / underline / strikethrough / font family and size / text color, inserts paragraphs above or below, deletes paragraphs, and inserts 2×2 / 3×3 / 4×4 tables (re-layout after writing back to the model); the History group and ⌘Z / ⇧⌘Z undo / redo up to 64 document snapshots. The Paragraph group sets line spacing (single / 1.15 / 1.5 / double), paragraph spacing (with keep-with-next / keep-lines-together / widow-control toggles), indentation increase / decrease plus first-line / hanging / right-indent presets and clear, custom tab stops (left / dotted leader / center / right presets and clear), page-break-before, moves the selected body paragraph up / down, applies bullet or numbered lists (9 nesting levels with increase / decrease level), and toggles right-to-left paragraph flow. The paragraph-actions menu inserts footnotes or endnotes at the selected paragraph and opens a note bar that lists existing notes with inline edit / delete actions; it also offers a hyperlink bar that inserts a linked paragraph after the selected paragraph; its image button inserts a scaled inline image paragraph when the host supplies an image picker (the engine writes the media part and relationship on save). The Page group's page-setup menu switches between portrait / landscape, narrow / normal / wide margins and A3 / A4 / A5 / Letter / Legal paper sizes, and its header/footer menu edits the default header or footer, a different first-page header / footer, and different even-page headers / footers, and can turn off a different first page or odd/even headers (the engine writes the header / footer parts, section references, `titlePg` and `evenAndOddHeaders` on save); its watermark menu applies or removes a diagonal semi-transparent text watermark, and its columns menu switches between one to four equal text columns, sets 18 / 36 / 54 pt column spacing, and toggles a vertical separator line between columns. The paragraph-style menu lists the document's own paragraph styles (such as Title / Subtitle / Quote) in addition to Body / Heading 1–3; the Font group's font-and-size menu adds font family, character spacing and size presets plus text highlight and superscript / subscript menus (the superscript / subscript menu also toggles small caps / all caps / normal casing and hidden / visible text); the Paragraph group adds paragraph shading and border menus, and paragraph operations support justify / distribute and right-to-left flow; table styles add cell all / bottom / clear borders; the Page group's page-border menu applies thin / thick / no page borders, and its page-number menu inserts or removes an automatic footer page number (plain number, page / total, or Chinese 第 X 页 / 共 Y 页), sets page-number formats (decimal / lower or upper Roman / lower or upper letter) and restarts numbering at page 1 or clears the start; the page-setup menu also sets page vertical alignment (top / center / bottom / both). The table-style menu sets cell shading, all / outer / no borders, vertical cell alignment and a repeating header row; the table-layout menu sets row heights (24 / 36 pt, exact 36 pt, automatic), prevents or allows rows splitting across pages, applies uniform cell margins (narrow / normal / wide / clear), sets cell text direction (horizontal / vertical clockwise / counter-clockwise), and aligns tables left / center / right with autofit or fixed layout. With a table-cell paragraph selected, the 「表格行列」 menu inserts or deletes the current row / column, deletes the current table, merges cells right / down and splits merged cells, widens or narrows the current column by 24 pt, and distributes column widths evenly. Selecting text in the paragraph editor applies font / color menu actions to the selected run range (`WordDocument::format_range`). The top-bar 「批注与修订」 toggle opens a review sidebar listing comments and pending tracked changes read from BetterOffice's edit session, adds comments to the selected paragraph through the DOCX model, resolves / reopens, edits, replies to or deletes comments (cleaning comment anchors), and accepts or rejects tracked revisions one by one (`resolve_revision`). The toolbar also provides a 「标题大纲」 heading-outline menu with indented headings that jump to the paragraph, plus in-document search and replace: hit count, previous / next navigation (selects the paragraph and scrolls to its page), and a 「替换」 bar with replace current / replace all.
  - **Sheet**: BetterOffice opens and recalculates formulas; cell geometry (column widths, row heights, merges) comes from the engine. Drag selection, row / column selection, merge / unmerge, insert / delete rows and columns, border presets (all / outline / inside / none), sticky row and column headers, frozen panes, and row-height / column-width preset and reset menus (`set_row_height` / `set_column_width`); 「自动调整列宽」 estimates each selected column's width from its longest displayed text. The ribbon supports number formats (automatic / text / number / percent / scientific / currency / date / time / decimals), bold / italic / strikethrough / font size / text color / fill / horizontal and vertical alignment / text wrapping / borders, and the grid paints cached cell styles (text color, size, italic, strikethrough, fill, alignment, wrapping). Region copy / paste uses TSV and Delete clears the selection; the 「填充」 menu fills the selection down from its first row or right from its first column, translating relative formulas; the top-bar 「格式刷」 menu copies a selection's full formatting and tiles it onto a target selection, clears the format clipboard, or clears the selection's formatting; the 「排序」 menu sorts the selected rows by the active column ascending or descending, preserving cell styles and translating moved formulas. The top 「查找」 button / ⌘F opens a workbook-wide find bar (case-insensitive by default with a 「区分大小写」 case-sensitive toggle, n/m count, previous / next, warning-tinted hits, jumps to the sheet and scrolls the cell into view) with replace-current / replace-all actions for text cells (formulas are skipped). A worksheet menu adds, renames, moves left / right and deletes sheets, and opens a named-ranges bar that defines the selection as a workbook name, lists existing names and deletes them; the row / column menu enables or clears an auto-filter with a dropdown marker on its header row. The Edit group's hyperlink toggle opens a bar with optional link text / URL and insert / remove actions; linked cells are drawn with an accent underline and open on ⌘-click. The conditional-format toggle opens a bar with operators (greater / less / equal / between and more), threshold values, color presets and apply / clear actions, lists existing rules with their ranges and supports deleting individual rules; matching cells render the highest-priority rule's fill, text color and bold weight. Double-click (or click again) edits a cell in place; the formula bar is editable; undo / redo, dirty state, and `save_bytes`.
  - **Slides**: BetterOffice parsing and per-page rasterization with thumbnails and a reading canvas. The ribbon includes select / text box / rectangle / ellipse / rounded rectangle / line, new / duplicate / delete slide, and a slide settings menu that lists the deck layouts (switching the current slide while matching placeholders automatically) and sets a theme-color solid background or restores the default; drag to draw shapes, plus bold / italic / underline / strikethrough / font-size presets and steps / text color / superscript-subscript / alignment, undo / redo, and delete shape. Selected shapes expose 8 drag handles to move / resize, with arrow-key nudging. Double-click a text box to edit text (bold / italic / underline / strikethrough / text color applies to the selection, or the whole paragraph when nothing is selected). The Text group provides a 「项目符号」 bullet toggle. Editing multi-paragraph text preserves each paragraph's run styles, bullets and alignment. Copied shapes keep their fill and stroke when pasted. Images can be inserted through a host-provided `with_image_picker`; 「演讲者备注」 opens a bottom speaker-notes editor saved through the engine's `set_slide_notes`; 「批注」 opens a right-hand comments panel listing the current slide's comments (author / text / resolved), with resolve / reopen / reply (inline reply composer with grouped replies) / delete actions; 「边框颜色 / 边框粗细」 provide no-border, theme / accent / danger stroke colors and 1 / 2 pt widths; 「对齐幻灯片」 aligns the selected shape left / horizontal center / right / top / vertical center / bottom on the slide (`align_shape`); the Arrange menu brings to front / sends to back, moves one layer up / down, and offers shape adjustment presets (rounded corners, star points, arrow shaft / head, triangle apex and chevron depth); drag thumbnails to reorder (`move_slide`); the Table group's row / column menu inserts rows above / below, columns left / right (splitting width or copying the source column's width) or deletes rows / columns (always keeping at least one) on the selected table, and double-clicking a table cell edits that cell's text; the top 「搜索幻灯片」 button opens a search field that finds text across slide shapes (case-insensitive n/m count, previous / next, selects the matching shape); its 「替换」 toggle reveals a replace field with replace / replace-all actions that preserve paragraph alignment, bullets and run styles across the deck. Copied text boxes keep their text as well as fill and stroke.
  - **Editing entry point**: All three surfaces use BetterOffice edit sessions (Yrs / change sets) directly, never through MCP or an agent; the host decides when to write back.
  - **Ribbon**: All three surfaces share the `danmo_ui_egui::ribbon` grouped ribbon (icon buttons, centered group titles, dividers between groups, one button-row height). Groups follow BetterOffice's native toolbar (history / slides / tools / font / text formatting / shape formatting / number formatting / color / alignment / insert); unsupported items stay in their native positions, disabled.
  - **Common shortcuts**: Across all three surfaces, ⌘Z / ⇧⌘Z (undo / redo; snapshot history for Word), ⌘C / ⌘V (copy / paste — cell text for sheets, shapes for slides), and Delete (clears sheet cells or deletes slide shapes). Slides also support ⌘D to duplicate the current slide and ⌘B / ⌘I for document bold / italic.
  - **Office engine**: DOCX / XLSX / PPTX parsing, layout, formula calculation, and rasterization are handled by [BetterOffice](https://betteroffice.dev) (Apache-2.0, pure Rust); the UI only handles interaction and presentation.
- **Headless Office layer**: `danmo-office` provides unified open / read / save, paragraph indexes, sheet ranges, slide shape outlines, PDF text and search, per-page PNG export, and CSV ↔ workbook conversion for hosts to wrap as built-in tools. See [docs/office.md](docs/office.md).
- **Data protection gate**: `SavePolicy` (Editable / SaveCopyOnly / ReadOnly) and effective capabilities.
- **CJK first**: Inter 440 / 530 / 600 plus system CJK fallback, symbol font fallback, a monochrome Noto Emoji subset, and native egui IME input for Chinese.
- **Markdown images**: host `ImageLoader` with bounded LRU texture / failure caches, typed fallbacks and retry; Mermaid supports flowchart (nested `subgraph` groups, edge labels, `click` links and `classDef` / `style` / `linkStyle` styling), sequenceDiagram (with autonumber and activation bars), classDiagram (with class annotations), stateDiagram, erDiagram, pie, gantt, mindmap, timeline, journey, quadrantChart, gitGraph, sankey-beta, block-beta, requirementDiagram, xychart-beta (bar / line charts), kanban (columns / cards), packet-beta (bit-field packets) and architecture-beta (grouped services / connections); every diagram type except xychart-beta supports `click <id> "url"` / `href "url"` links (http / https / mailto only, focusable Link role with Enter / Space) and `classDef` / `class` / `style` node styling (plus `:::class` on mindmap, with invalid styles / unknown targets / duplicate clicks falling back to the source card). Markdown / PDF / Word / Sheet / Slides surfaces (including Mermaid diagrams, toolbars and selections) repaint with design theme switches.
- **Keyboard and accessibility**: Interactive components expose accessible names; Tabs / PillTabs / SectionTabs / Segmented use arrow-key + Home / End roving focus, Select opens / chooses from the keyboard and returns focus on Escape, SplitPane dividers resize with arrows / Shift+arrows / Home / End, Tree / Table support keyboard row navigation and sorting, ImageView supports keyboard zoom and pan, and charts expose accessible summaries; covered by component-level kittest interaction tests, keyboard tests, and a11y goldens.
- **Previews and visual regression**: Manual kittest PNG renders and kit-diff pixel snapshots.

The UI / Surface layer is now closed out. Items outside the current scope or blocked on external conditions:

- Office operations limited by the current BetterOffice engine (Sheet row / column hide or move, executing filters, creating charts, and some complex shape operations)
- LSP, multi-cursor editing, and full two-way source editing (CodeView offers single-buffer raw editing and save, including multi-line Tab / Shift+Tab indentation, Enter auto-indent, ⌘/ line comments, Alt+↑/↓ line moves, ⌘D duplicate line, ⌘⇧K delete line, ⌘G go-to-line, bracket / quote auto-pairing, matching-bracket highlighting, case-sensitive / whole-word search and undo)
- PDF complex-corpus regression, a real-device Chinese IME matrix on Windows / Linux, and cross-platform WebView device regression
- Unsupported Mermaid syntax details continue to fall back to source cards

## Crates

| Crate | Responsibility |
|---|---|
| `danmo-ui-core` | Tokens, JSON themes (47), icons, commands, keybindings, spring motion presets, TestId |
| `danmo-ui-egui` | egui components, layout, font installation, theme application, motion and paint helpers |
| `danmo-shell-egui` | Inspector, PrefForm / PrefPane, CommandPalette, menu helpers |
| `danmo-document-core` | Document host protocol, capabilities, SavePolicy, opaque snapshots |
| `danmo-image` | Image decoding and caching, `ImageView` viewer, `FrameView` live-frame surface |
| `danmo-markdown` | Markdown reading / source mode / TOC / search / basic Mermaid flowcharts (subgraphs and edge labels) + sequence, class, state, ER, pie, gantt, mindmap, timeline, journey, quadrant, gitGraph, sankey and block charts |
| `danmo-code-view` | Virtualized code view with raw-source editing, tree-sitter syntax highlighting, unified / split diff |
| `danmo-pdf` | Pure-Rust PDF rendering, thumbnails, zoom, text-layer search, geometric selection |
| `danmo-webview` | Embedded wry child WebView (address bar, site icon, back / forward / reload, external-link / download policies, failure-page retry and system-browser open, element annotations) driven by an egui `EmbeddedView` rect |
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
- The toolbar 「页面缩放」 menu zooms in / out / resets (`WebViewPanel::zoom` / `set_zoom`, 50%–300%), synced to the page through wry `zoom`. The browser menu can print the current page; the 「页面内查找」 button / ⌘F opens an in-page find bar (with an 「Aa」 case-sensitive toggle) that wraps text-node matches case-insensitively with highlights, reports n/m matches, steps previous / next, and restores the DOM on close.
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
