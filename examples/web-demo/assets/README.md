# Web demo assets

`DanmoSansSC.ttf` is a glyph subset of **Noto Sans SC** containing only the
Latin, punctuation and CJK characters used by `examples/web-demo` and the
design-system crates, so the wasm bundle stays small.

- Source: Noto Sans SC 400, Google Fonts (`ofl/notosanssc`)
- License: SIL Open Font License 1.1 — see `OFL.txt`
- Regenerate after adding new UI text:

```bash
python3 - <<'PY'
import io, re, urllib.parse, urllib.request
from pathlib import Path
from fontTools.ttLib import TTFont

root = Path(".")
chars = set()
for path in list((root / "examples/web-demo/src").glob("*.rs")) + list(
    (root / "crates/danmo-ui-egui/src").glob("*.rs")
) + list((root / "crates/danmo-ui-core/src").glob("*.rs")):
    chars.update(path.read_text(errors="ignore"))
chars.update(chr(c) for c in range(0x20, 0x7F))
chars.update("•·—…↑↓←→⇧⌘×✓")
text = "".join(sorted(c for c in chars if c not in "\n\r\t"))

url = (
    "https://fonts.googleapis.com/css2?family=Noto+Sans+SC:wght@400&text="
    + urllib.parse.quote(text, safe="")
)
req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
css = urllib.request.urlopen(req, timeout=60).read().decode()
font_url = re.search(r"url\((https://[^)]+)\)", css).group(1)
data = urllib.request.urlopen(font_url, timeout=120).read()
font = TTFont(io.BytesIO(data))
font.flavor = None
font.save(root / "examples/web-demo/assets/DanmoSansSC.ttf")
PY
```

macOS system fonts (PingFang, Hiragino, Arial Unicode) must never be copied
into this directory; only redistributable OFL fonts belong here.
