# Office font packs (trimmed, external)

These are the BetterOffice font-pack files used by `danmo-word`/`danmo-office`
for Word/PPTX/PDF layout and rasterization. They are **not embedded** in the
native shell or backend binaries; both processes load the same copy from the
application resources directory (`fonts/<pack>/<version>/<file>`).

Source: crates `betteroffice-fonts-{latin,cjk-sc,cjk-serif-sc}` 0.6.0
(betteroffice catalog version `0.4.2`). Files are the upstream `.zst` packs
unchanged. See `LICENSES/` for font and dependency licenses.

Trimmed set:

- Latin: Word-compatible metric substitutes and common document fonts
  (Carlito, Caladea, Liberation Sans/Serif/Mono, Selawik, Gelasio, Open Sans,
  Inter, Roboto, Noto Arabic/Hebrew).
- CJK: Simplified Chinese sans + serif (`NotoSansSC`, `NotoSerifSC`).
- Omitted: the Intl pack (Indic/SE-Asian/etc.) and CJK TC/JP/KR fonts, plus
  decorative Latin display families that fall back to Liberation Sans.

Override the directory with `DANMO_OFFICE_FONT_DIR` (or `WORK_OFFICE_FONT_DIR`).
