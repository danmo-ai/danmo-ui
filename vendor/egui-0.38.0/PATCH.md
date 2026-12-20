# Vendored egui 0.38.0 — DANMO patch

Provenance: unmodified crates.io `egui 0.38.0` source (registry
`index.crates.io-1949cf8c6b5b557f/egui-0.38.0`), copied 2026-12-19.
Only `src/text_selection/text_cursor_state.rs` is modified; every change is
marked with a `DANMO-PATCH` comment. `Cargo.lock`, `Cargo.toml.orig` and
`.cargo-checksum.json` from the registry copy were dropped.

## Why

Release builds of the native app panicked in debug/dev runs with:

```
thread 'main' panicked at epaint-0.38.0/src/text/index.rs:134:1:
attempt to subtract with overflow
```

That line is the `CharIndex` subtraction macro. The underflow lives in egui's
word/line selection math (`text_cursor_state.rs`), triggered when the cursor
index disagrees with the line/text extents:

1. **Lone `\r` in the text.** `find_line_start` only searched for `\n`, while
   `is_linebreak`/`ccursor_next_line` treat `\r` as a break too. Double-clicking a
   word after a lone `\r` handed `ccursor_previous_word` a line shorter than the
   relative cursor → `num_chars - ccursor.index` underflowed. With
   `selectable_labels = true` (danmo-ui-egui style) every timeline label showing
   agent/tool output containing `\r` was a crash candidate; TextEdits too.
2. **Cursor stored past the text end.** RTL runs lay out with more glyphs than
   characters (upstream emilk/egui#8576), so a click can map past the last
   character; word-left navigation then underflows the same way
   (upstream emilk/egui#8698).

Upstream status at patch time: 0.38.1 does not fix this; the bidi rework
(emilk/egui#8577 / #8818 / #8836) is still a draft PR.

## The patch (4 spots, one file)

- `find_line_start`: `rfind('\n')` → `rfind(['\n', '\r'])` so a lone `\r` starts a
  line, consistent with `is_linebreak`. CRLF behavior is unchanged (`\n` is
  still the last match).
- `select_word_at`: clamp the relative cursor to the line's char count before
  word-boundary search (defense in depth for any layout/cursor mismatch).
- `ccursor_previous_word`: `num_chars - ccursor.index` →
  `num_chars.saturating_sub(ccursor.index.0)` (mirrors upstream #8698).
- `ccursor_previous_line`: same saturating change.

## Wiring

`[patch.crates-io] egui = { path = … }` in both workspace roots that build egui:

- `danmo-ui/Cargo.toml` → `vendor/egui-0.38.0`
- `danmo-work/native/Cargo.toml` → `../../danmo-ui/vendor/egui-0.38.0`

epaint stays the registry 0.38.0 crate; eframe/egui_kittest/egui-winit resolve
against the patched egui automatically.

## Regression tests

`danmo-work/native/tests/text_selection_crash.rs` reproduces all three variants
(double-click in TextEdit / selectable label with lone `\r`, word-left with
cursor past end). They panic on stock 0.38.0 and pass with this patch.

## Removal

Delete this directory and both `[patch.crates-io]` sections once a released
egui version fixes the underflow (watch emilk/egui#8576 / #8698 and the bidi
PRs), then bump egui normally. Keep the regression tests.
