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

## hayro

PDF rasterization and PDF interpretation are provided by hayro 0.10
(https://github.com/LaurenzV/hayro), licensed MIT OR Apache-2.0.

## Other dependencies

See `Cargo.lock` and each crate's `Cargo.toml`. egui/eframe, pulldown-cmark,
ropey, similar, zip, quick-xml, image, tree-sitter and the tree-sitter grammars
retain their upstream licenses.

## Noto Sans SC (web demo subset)

`examples/web-demo/assets/DanmoSansSC.ttf` is a character-subset generated from
Noto Sans SC (Google Fonts), licensed under the SIL Open Font License 1.1.
The full license text is included at `examples/web-demo/assets/OFL.txt`.
