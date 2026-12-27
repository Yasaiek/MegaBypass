# -*- coding: utf-8 -*-
"""Dokłada do dist/MegaBypass to, co ma leżeć obok .exe: rozszerzenia, yt-dlp, ffmpeg i licencje.
Wywołanie:  python installer/pack.py [folder z plikiem .exe]"""
import datetime
import hashlib
import io
import json
import os
import shutil
import sys
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "dist" / "MegaBypass"
YTDLP = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/"


def get(url):
    with urllib.request.urlopen(url, timeout=120) as r:
        return r.read()


def checked(base, name, sums):
    """Pobiera plik i porównuje go z sumą SHA-256 podaną w tym samym wydaniu."""
    want = next(ln.split()[0] for ln in get(base + sums).decode().splitlines() if ln.split()[1:] and ln.split()[-1].lstrip("*") == name)
    data = get(base + name)
    if hashlib.sha256(data).hexdigest() != want.lower():
        raise SystemExit("zła suma kontrolna: " + name)
    return data


def monthly(repo, asset):
    """Najnowsze wydanie sprzed tego miesiąca, sprawdzone sumą z GitHuba. ffmpeg wychodzi codziennie, a deno co tydzień: gdyby
    zawsze brać najświeższe, każda aktualizacja programu musiałaby ściągać ponad 100 MB. Tak zmieniają się raz w miesiącu."""
    head = {"User-Agent": "MegaBypass", **({"Authorization": "Bearer " + os.environ["GH_TOKEN"]} if os.environ.get("GH_TOKEN") else {})}
    now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-01")
    with urllib.request.urlopen(urllib.request.Request(f"https://api.github.com/repos/{repo}/releases?per_page=100", headers=head), timeout=60) as r:
        found = [(d["published_at"], d["tag_name"], a) for d in json.load(r) if not d["prerelease"] and d["published_at"] < now for a in d["assets"] if asset(a["name"])]
    _, tag, a = max(found, key=lambda x: x[0])
    data = get(a["browser_download_url"])
    if "sha256:" + hashlib.sha256(data).hexdigest() != a["digest"]:
        raise SystemExit("zła suma kontrolna: " + a["name"])
    print(repo, tag, a["name"])
    return data


assert (OUT / "MegaBypass.exe").exists(), OUT
tools = OUT / "tools"
shutil.rmtree(tools, ignore_errors=True)
tools.mkdir()
(tools / "yt-dlp.exe").write_bytes(checked(YTDLP, "yt-dlp.exe", "SHA2-256SUMS"))
with zipfile.ZipFile(io.BytesIO(monthly("yt-dlp/FFmpeg-Builds", lambda n: n.startswith("ffmpeg-N-") and n.endswith("-win64-gpl-shared.zip")))) as z:
    for n in z.namelist():
        p = Path(n)
        if p.parent.name == "bin" and p.suffix.lower() in (".exe", ".dll") and p.name != "ffplay.exe":
            (tools / p.name).write_bytes(z.read(n))
        elif p.name.upper().startswith("LICENSE"):
            (tools / "ffmpeg-LICENSE.txt").write_bytes(z.read(n))
# silnik JavaScript, którego yt-dlp potrzebuje do YouTube
with zipfile.ZipFile(io.BytesIO(monthly("denoland/deno", lambda n: n == "deno-x86_64-pc-windows-msvc.zip"))) as z:
    (tools / "deno.exe").write_bytes(z.read("deno.exe"))
# składnik Windows, w którym program pokazuje okno; Windows 11 już go ma, instalator dokłada go tylko tam, gdzie go brak
(OUT.parent / "webview2.exe").write_bytes(get("https://go.microsoft.com/fwlink/p/?LinkId=2124703"))
shutil.rmtree(OUT / "extensions", ignore_errors=True)
for d in ("chrome-edge-brave-opera", "firefox-zen"):
    shutil.copytree(ROOT / "extensions" / d, OUT / "extensions" / d)
for f in ("LICENSE", "README.md", "README.pl.md"):
    shutil.copy(ROOT / f, OUT / f)
(OUT / "THIRD-PARTY.txt").write_text("""MegaBypass is licensed under GNU GPL 3 (see LICENSE). Source: https://github.com/Yasaiek/MegaBypass

It is distributed together with:
- Rust libraries: wry, windows-rs, webview2-com, native-tls, RustCrypto, serde_json, fancy-regex, include_dir, winreg, rfd and others, MIT / Apache 2.0, exact list and versions: Cargo.lock, https://crates.io
- Microsoft Edge WebView2 (loader and, only when Windows does not have it, Microsoft's own installer), https://developer.microsoft.com/microsoft-edge/webview2
- yt-dlp, Unlicense; the .exe build is covered by GPL 3, https://github.com/yt-dlp/yt-dlp
- FFmpeg, GPL 3 build, https://github.com/yt-dlp/FFmpeg-Builds, source: https://git.ffmpeg.org/ffmpeg.git
- Deno, MIT, https://github.com/denoland/deno
The mega engine is modelled on MegaBasterd by tonikelope (GPL 3), https://github.com/tonikelope/megabasterd
""", encoding="utf-8")
print("dołożone:", sum(f.stat().st_size for f in tools.iterdir()) >> 20, "MB narzędzi")
