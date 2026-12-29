# Third-party notices

## PdfCraft text layer

`crates/danmo-pdf/src/text.rs` is a targeted port of PdfCraft's PDF text layer
(`pdfcraft-render`), adapted from:

- `crates/render/src/text.rs`
- `crates/render/src/text/device.rs`
- `crates/render/src/text/search.rs`

Source: https://github.com/storytold/pdfcraft
Source revision: `a9aadfd146e2bdf661f8c63dd8c540ac97b4de32` (2026-12-07)
Upstream version: 0.23.1
License: MIT OR Apache-2.0 (this repository uses the MIT option)

The port keeps only glyph capture, simple line grouping, search and nearest
glyph selection. It does not include PdfCraft's application code, UI, brand
assets, ActualText replacement handling, advanced flow ordering or metadata
databases.

### MIT license

MIT License

Copyright (c) 2026 ArtCraft Team and the PdfCraft contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## BetterOffice native viewer / opencode-rune office-preview

`crates/danmo-word/src/engine.rs` adapts the Word pipeline of BetterOffice's
native viewer and of opencode-rune's `crates/office-preview/src/docx`
(Apache-2.0): parsing the package, seeding the editing engine, resolving the
layout's font requirements against the bundled font packs, building the display
list once, and mapping embedded pictures to their scoped relationship keys.

Source: https://github.com/openooxml/betteroffice (native viewer)
Source: https://github.com/anomalyco/opencode-rune (`crates/office-preview`)
License: Apache-2.0

The port keeps only the layout, font registration and picture mapping needed to
rasterize pages with `docx-raster`; no Vello scene translation is included.

## BetterOffice

DOCX / XLSX / PPTX parsing, layout, formula calculation and rasterization in
`danmo-word`, `danmo-sheet` and `danmo-slides` are provided by BetterOffice
0.6 (https://github.com/openooxml/betteroffice), licensed Apache-2.0.

The engines are used as unmodified crates (`betteroffice-docx`,
`betteroffice-xlsx`, `betteroffice-pptx`) and run natively; no BetterOffice
application code, JavaScript or WebAssembly bundle is included here.

## wry

Embedded web views in `danmo-webview` are provided by wry 0.58
(https://github.com/tauri-apps/wry), licensed Apache-2.0 OR MIT. At runtime the
panel uses the platform's own engine: WebKit on macOS and Linux, WebView2 on
Windows. Those system components keep their own licenses.

## hayro

PDF rasterization and PDF interpretation are provided by hayro 0.10
(https://github.com/LaurenzV/hayro), licensed MIT OR Apache-2.0.

## Other dependencies

See `Cargo.lock` and each crate's `Cargo.toml`. egui/eframe, pulldown-cmark,
ropey, similar, image, tree-sitter, the tree-sitter grammars, BetterOffice and
its transitive engine crates retain their upstream licenses.

## Noto Sans SC (web demo subset)

`examples/web-demo/assets/DanmoSansSC.ttf` (400) and
`DanmoSansSC-SemiBold.ttf` (600) are character-subsets generated from
Noto Sans SC (Google Fonts), licensed under the SIL Open Font License 1.1.
The full license text is included at `examples/web-demo/assets/OFL.txt`.

## Inter

`crates/danmo-ui-egui/assets/fonts/Inter-440.ttf`, `Inter-530.ttf` and
`Inter-600.ttf` are static instances generated from `InterVariable.ttf` in
opencode-rune's `apps/desktop/assets/fonts`, then subset to the Latin,
punctuation, currency, arrow and symbol ranges the UI uses. Inter is licensed
under the SIL Open Font License 1.1; the full text is included at
`crates/danmo-ui-egui/assets/fonts/Inter-LICENSE.txt`.

Source: https://github.com/anomalyco/opencode-rune
License: SIL OFL 1.1

## opencode-rune UI reference

The type scale and control heights in `docs/design-system.md`,
`crates/danmo-ui-core/src/theme/spec.rs` and `danmo-ui-egui` are derived from
opencode-rune's Rust UI (`crates/opencode-ui`, `crates/session-view`,
`apps/desktop`). Radii, elevation and component styling now follow the
direction described in `docs/design-research.md`. Rune is a Rust
implementation of OpenCode's design language; OpenCode is credited as the
upstream design source. Only token and metric definitions are referenced; no
application code is copied.

Sources: https://github.com/anomalyco/opencode-rune and
https://github.com/anomalyco/opencode
License: MIT

### MIT license

MIT License

Copyright (c) 2026 Anomaly

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## OpenCode Desktop theme assets

`crates/danmo-ui-core/assets/theme.json` started from OpenCode Desktop's theme
file, copied from opencode-rune's `apps/desktop/assets` (which resolves
`@opencode/ui`'s theme bundle). The bundled colours are now the system-blue
light and dark appearances. The file is data only: no Desktop or Rune
application code is included.

Source: https://github.com/anomalyco/opencode-rune
License: MIT

### MIT license

MIT License

Copyright (c) 2026 Anomaly

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Noto Emoji (monochrome subset)

- File: `crates/danmo-ui-egui/assets/fonts/NotoEmoji-Subset.ttf`
- Source: https://github.com/googlefonts/noto-emoji (Noto Emoji Regular, instanced at wght=400 and subset to symbols/dingbats plus common pictographs)
- License: SIL Open Font License 1.1 — full text in `crates/danmo-ui-egui/assets/fonts/NotoEmoji-LICENSE.txt`
- Purpose: egui's rasterizer cannot read colour emoji fonts; this glyf-based monochrome face is the last fallback in every font chain so emoji render instead of tofu.
