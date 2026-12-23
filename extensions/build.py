# -*- coding: utf-8 -*-
"""Składa rozszerzenia z folderu source:
  firefox-zen/MegaBypass.xpi            Firefox, Zen i pochodne
  chrome-edge-brave-opera/              Chrome, Edge, Brave, Opera, Vivaldi (folder do wczytania)
Listę stron, core.js i tłumaczenia bierze z programu."""
import json
import shutil
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC, UI, LANGS = HERE / "source", HERE.parent / "MegaBypass", HERE.parent / "jezyki"
TEXTS = ["puść film, żeby go złapać", "film złapany", "link", "Pobierz", "Kopiuj", "Skopiowane", "Wysłane", "{0}: wysłane do MegaBypass",
         "Pokaż też linki ze strony ({0})", "program działa", "program wyłączony", "nie udało się",
         "Na tej karcie nic jeszcze nie złapałem. Wybierz odtwarzacz i puść film, a pojawi się tutaj.",
         "MegaBypass nie działa. Włącz program i spróbuj jeszcze raz.", "wpisz najpierw w MegaBypass nazwę serii"]

files = {f.name: f.read_bytes() for f in SRC.iterdir() if f.is_file() and not f.name.startswith("manifest")}
for name in ("hosty.js", "core.js", "jezyk.js"):
    files[name] = (UI / name).read_bytes()
texts = {}
for f in sorted(LANGS.glob("*.json")):
    d = json.loads(f.read_text(encoding="utf-8"))
    texts[f.stem] = {k: d[k] for k in TEXTS}
files["teksty.js"] = ("globalThis.MB_TEXTS = " + json.dumps(texts, ensure_ascii=False) + ";\n").encode("utf-8")

(HERE / "firefox-zen").mkdir(exist_ok=True)
with zipfile.ZipFile(HERE / "firefox-zen" / "MegaBypass.xpi", "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("manifest.json", (SRC / "manifest.json").read_bytes())
    for name in sorted(files):
        z.writestr(name, files[name])
out = HERE / "chrome-edge-brave-opera"
shutil.rmtree(out, ignore_errors=True)
out.mkdir()
(out / "manifest.json").write_bytes((SRC / "manifest.chrome.json").read_bytes())
for name, data in files.items():
    (out / name).write_bytes(data)
print("gotowe:", len(files) + 1, "plików, języki:", " ".join(texts))
