# -*- coding: utf-8 -*-
"""Dokłada do dist/MegaBypass to, co ma leżeć obok .exe: rozszerzenia, yt-dlp, ffmpeg i licencje.
Wywołanie:  python installer/pack.py [folder z plikiem .exe]"""
import hashlib
import io
import re
import shutil
import sys
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "dist" / "MegaBypass"
YTDLP = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/"
FFMPEG = "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/"
DENO = "https://github.com/denoland/deno/releases/latest/download/"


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


assert (OUT / "MegaBypass.exe").exists(), OUT
tools = OUT / "tools"
shutil.rmtree(tools, ignore_errors=True)
tools.mkdir()
(tools / "yt-dlp.exe").write_bytes(checked(YTDLP, "yt-dlp.exe", "SHA2-256SUMS"))
name = "ffmpeg-master-latest-win64-gpl-shared.zip"
with zipfile.ZipFile(io.BytesIO(checked(FFMPEG, name, "checksums.sha256"))) as z:
    for n in z.namelist():
        p = Path(n)
        if p.parent.name == "bin" and p.suffix.lower() in (".exe", ".dll") and p.name != "ffplay.exe":
            (tools / p.name).write_bytes(z.read(n))
        elif p.name.upper().startswith("LICENSE"):
            (tools / "ffmpeg-LICENSE.txt").write_bytes(z.read(n))
name = "deno-x86_64-pc-windows-msvc.zip"  # silnik JavaScript, którego yt-dlp potrzebuje do YouTube
data, want = get(DENO + name), re.search(rb"\b[0-9a-fA-F]{64}\b", get(DENO + name + ".sha256sum")).group().decode().lower()
if hashlib.sha256(data).hexdigest() != want:
    raise SystemExit("zła suma kontrolna: " + name)
with zipfile.ZipFile(io.BytesIO(data)) as z:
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
