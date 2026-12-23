# -*- coding: utf-8 -*-
"""Odświeża demo na stronie (docs/demo) z plików programu. Uruchom po każdej zmianie w MegaBypass/ albo jezyki/."""
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT, OUT = HERE.parent, HERE / "demo"
shutil.rmtree(OUT, ignore_errors=True)
shutil.copytree(ROOT / "MegaBypass", OUT, ignore=shutil.ignore_patterns("hook.js", "relay.js", "platform.js", "panel.html", "__pycache__"))
shutil.copytree(ROOT / "jezyki", OUT / "lang")
page = (ROOT / "MegaBypass" / "panel.html").read_text(encoding="utf-8")
assert '<script src="platform.js">' in page
(OUT / "index.html").write_text(page.replace('<script src="platform.js">', '<script src="sim.js">'), encoding="utf-8", newline="\n")
shutil.copy(HERE / "sim.js", OUT / "sim.js")
shutil.copy(ROOT / "MegaBypass" / "icon128.png", HERE / "img" / "icon.png")
print("demo:", sum(1 for f in OUT.rglob("*") if f.is_file()), "plików")
