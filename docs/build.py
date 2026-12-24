# -*- coding: utf-8 -*-
"""Odświeża demo na stronie (docs/demo) z plików programu. Uruchom po każdej zmianie w MegaBypass/ albo jezyki/."""
import hashlib
import json
import re
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT, OUT = HERE.parent, HERE / "demo"
shutil.rmtree(OUT, ignore_errors=True)
shutil.copytree(ROOT / "MegaBypass", OUT, ignore=shutil.ignore_patterns("hook.js", "relay.js", "platform.js", "panel.html", "tester.*", "__pycache__"))
shutil.copytree(ROOT / "jezyki", OUT / "lang")
hosts = (OUT / "hosty.js").read_text(encoding="utf-8")
(OUT / "hosty.js").write_text("".join(ln for ln in hosts.splitlines(True) if '"quiet": true' not in ln), encoding="utf-8", newline="\n")
page = (ROOT / "MegaBypass" / "panel.html").read_text(encoding="utf-8")
assert '<script src="platform.js">' in page
version = re.search(r'(?m)^version = "([\d.]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8")).group(1)
ext = json.loads((ROOT / "extensions" / "source" / "manifest.json").read_text(encoding="utf-8"))["version"]
(OUT / "sim.js").write_text(re.sub(r"version: '[\d.]+'", "version: '%s'" % version, (HERE / "sim.js").read_text(encoding="utf-8")).replace("'EXT'", "'%s'" % ext), encoding="utf-8", newline="\n")
shutil.copy(ROOT / "CHANGELOG.md", OUT / "changelog.md")
shutil.copy(ROOT / "CHANGELOG.pl.md", OUT / "changelog.pl.md")
# same zwierzaki (bez reszty panelu) dla strony głównej
css = (OUT / "panel.css").read_text(encoding="utf-8")
css = css[css.index("/* zwierzak przy prędkości"):css.index("/* nowa wersja */")]
(OUT / "tempo.css").write_text("\n".join(ln for ln in css.split("\n") if ".pill" not in ln), encoding="utf-8", newline="\n")


def fresh(html, base):
    """Dopisuje do plików skrót treści, żeby przeglądarka po zmianie nie pokazywała starych."""
    def one(m):
        f = base / m.group(2)
        return '%s"%s?v=%s"' % (m.group(1), m.group(2), hashlib.sha256(f.read_bytes()).hexdigest()[:8]) if f.exists() else m.group(0)
    return re.sub(r'((?:src|href)=)"([\w/.-]+\.(?:js|css))(?:\?v=\w+)?"', one, html)


demo = fresh(page.replace('<script src="platform.js">', '<script src="sim.js">'), OUT)
(OUT / "index.html").write_text(demo, encoding="utf-8", newline="\n")
site = fresh((HERE / "index.html").read_text(encoding="utf-8"), HERE)
site = re.sub(r"const V = '\w*'", "const V = '%s'" % hashlib.sha256(b"".join(p.read_bytes() for p in sorted(OUT.rglob("*")) if p.is_file()) + (HERE / "strona.json").read_bytes()).hexdigest()[:8], site)
(HERE / "index.html").write_text(site, encoding="utf-8", newline="\n")
shutil.copy(ROOT / "MegaBypass" / "icon128.png", HERE / "img" / "icon.png")
print("demo:", sum(1 for f in OUT.rglob("*") if f.is_file()), "plików")
