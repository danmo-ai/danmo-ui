# AGENTS.md — danmo-ui

## Scope

This repository is the **UI layer only**: design tokens, egui widgets, shell
components and document surfaces (Markdown, code/diff, PDF, read-only Word /
Sheet / Slides). Agent loop, model catalog, providers and product business
logic are out of scope.

Toolchain is pinned in `rust-toolchain.toml` (Rust 1.100.1; the Office
engines need the integer intrinsics stabilized in 1.100).

WebView surfaces (`danmo-webview`, `examples/webview-demo`) are native-only:
created from the eframe window handle and positioned from `EmbeddedView` rects in
`App::output_hook`. Linux builds need the system webkit2gtk development packages.

## Commands

```bash
cargo run -p component-gallery
cargo run -p document-workbench
cargo run -p sidebar-demo
cd examples/web-demo && trunk serve   # browser demo
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p web-demo --target wasm32-unknown-unknown
UPDATE_A11Y_GOLDEN=1 cargo test -p component-gallery --test a11y_golden
UPDATE_KIT_SNAPSHOTS=1 cargo test -p component-gallery --test kit_diff -- --ignored
```

Visual previews (require wgpu):

```bash
cargo test -p component-gallery --test preview -- --ignored --nocapture
cargo test -p component-gallery --test preview_extra -- --ignored --nocapture
cargo test -p document-workbench --test preview -- --ignored --nocapture
cargo test -p document-workbench --test preview_extra -- --ignored --nocapture
```

## Boundaries

- `danmo-ui-core` owns all tokens. Never hardcode colours or font sizes in widgets.
- The visual direction follows macOS 27 structure and hierarchy on opaque
  surfaces (`docs/design-research.md`); type sizes and control heights come
  from the original Rust reference UI (MIT; `THIRD_PARTY_NOTICES.md`). Do not
  adjust metrics against the Web build. Type, control geometry and component status
  live in `docs/design-system.md` and `danmo_ui_core::spec`.
- Component crates must not depend on product/domain crates.
- Document surfaces do not share a content model; only the host protocol in
  `danmo-document-core` is shared.
- DOCX / XLSX / PPTX parsing, layout, formula calculation and rasterization are
  BetterOffice's job (Apache-2.0, native Rust crates). Surfaces map engine output
  to egui and own interaction only; do not hand-roll OOXML parsing here.
- Office edits go through BetterOffice's own edit sessions (`edit_cell`,
  `replace_paragraph_text_at`, `set_story_paragraphs`) and are saved by the host
  through `save_bytes()`; surfaces never write files themselves.
- `SavePolicy` gates write-back. Never auto-overwrite a read-only or copy-only
  document.
- Public widgets need accessible names and kittest coverage.
- CJK text is first-class: keep the system font fallback and 2-column width
  handling intact.
- `vendor/egui-0.38.0` is a patched copy of crates.io egui 0.38.0 (word-selection
  CharIndex underflow fix), wired via `[patch.crates-io]` here and in
  danmo-work/native/Cargo.toml. Before bumping egui read
  `vendor/egui-0.38.0/PATCH.md`: replay the 4 `DANMO-PATCH` spots on the new
  version, or drop vendor + patch sections once upstream ships the fix. Do not
  reformat or otherwise edit the vendored crate.

## Conventions

- Layout rules live in `docs/design-system.md` section 3.7. Use
  `.cursor/skills/apple-hig-layout/SKILL.md` only as the checklist when
  changing layout. Interaction rules live in section 3.8; use
  `.cursor/skills/interaction-consistency/SKILL.md` when changing overlays,
  focus, keyboard or command entry. Motion rules live in section 3.6; use
  `.cursor/skills/motion-consistency/SKILL.md` when changing durations,
  springs or Reduce Motion. Metrics still come from `docs/design-system.md`
  and `danmo_ui_core::spec`.
- Keep files under ~800 lines where practical; split widget modules.
- Porting a component: update its row in `docs/design-system.md`, use `spec`
  metrics, and check `THIRD_PARTY_NOTICES.md` for attribution.
- Prefer explicit builder structs over wide free-function signatures.
- Use `TextRole` and `Palette` rather than raw `Color32` literals.
- Tests live next to the behaviour; visual previews stay `#[ignore]`.
- When editing files over 50 KB, use targeted edits. Reading a whole file in one
  page truncates it (the read tool is paginated).