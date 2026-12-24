# -*- coding: utf-8 -*-
"""Składa rozszerzenia z folderu source:
  firefox-zen/MegaBypass.xpi            Firefox, Zen i pochodne
  chrome-edge-brave-opera/              Chrome, Edge, Brave, Opera, Vivaldi (folder do wczytania)
Listę stron, core.js i tłumaczenia bierze z programu."""
import hashlib
import json
import shutil
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC, UI, LANGS = HERE / "source", HERE.parent / "MegaBypass", HERE.parent / "jezyki"
TEXTS = ["puść film, żeby go złapać", "film złapany", "link", "Pobierz", "Kopiuj", "Skopiowane", "Wysłane", "{0}: wysłane do MegaBypass",
         "Pokaż też linki ze strony ({0})", "program działa", "program wyłączony", "nie udało się",
         "Nic tu nie znalazłem. Puść film i kliknij ikonę MegaBypass jeszcze raz. Jeśli film już leci, odśwież stronę.",
         "Program jest wyłączony, więc nic nie skanuję. Włącz MegaBypass, a skan ruszy sam.",
         "Rozszerzenie", "masz wersję {0}, a powinna być {1}", "wersja {0}, wszystko się zgadza", "Odśwież rozszerzenie",
         "Zen i Firefox: wejdź na about:addons, kliknij kółko zębate i wybierz „Sprawdź dostępność aktualizacji”. Jeśli to nie pomoże, wgraj jeszcze raz plik firefox-zen\\MegaBypass.xpi.",
         "Skanuję stronę…", "Skanuj jeszcze raz", "Znaleziono: {0}", "Tej strony przeglądarka nie pozwala skanować.",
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
    # stała data, żeby z tych samych plików zawsze wychodziła ta sama paczka
    for name, data in [("manifest.json", (SRC / "manifest.json").read_bytes()), *sorted(files.items())]:
        z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED, 9)
# stąd Zen i Firefox same biorą nową wersję (update_url w manifeście)
man = json.loads((SRC / "manifest.json").read_text(encoding="utf-8"))
gecko, pack = man["browser_specific_settings"]["gecko"], (HERE / "firefox-zen" / "MegaBypass.xpi").read_bytes()
web = HERE.parent / "docs" / "ext"
shutil.rmtree(web, ignore_errors=True)
web.mkdir()
name = "MegaBypass-%s.xpi" % man["version"]
(web / name).write_bytes(pack)
(web / "updates.json").write_text(json.dumps({"addons": {gecko["id"]: {"updates": [{
    "version": man["version"], "update_link": gecko["update_url"].rsplit("/", 1)[0] + "/" + name,
    "update_hash": "sha256:" + hashlib.sha256(pack).hexdigest(),
    "applications": {"gecko": {"strict_min_version": gecko["strict_min_version"]}}}]}}}, indent=2) + "\n", encoding="utf-8", newline="\n")
out = HERE / "chrome-edge-brave-opera"
shutil.rmtree(out, ignore_errors=True)
out.mkdir()
(out / "manifest.json").write_bytes((SRC / "manifest.chrome.json").read_bytes())
for name, data in files.items():
    (out / name).write_bytes(data)
print("gotowe:", len(files) + 1, "plików, języki:", " ".join(texts))
