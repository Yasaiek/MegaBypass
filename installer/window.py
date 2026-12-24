# -*- coding: utf-8 -*-
"""Tylko na GitHubie: widoczne okno programu, zasobnik, druga kopia, schowek, rozmiar i zamykanie.
Wywołanie:  python installer/window.py <folder z MegaBypass.exe>"""
import ctypes
import json
import os
import subprocess
import sys
import tempfile
import time
import traceback
from ctypes import wintypes as w
from pathlib import Path

if not os.environ.get("GITHUB_ACTIONS"):
    raise SystemExit("ten test pokazuje okna, uruchamiaj go tylko w GitHub Actions")
exe = Path(sys.argv[1]).resolve() / "MegaBypass.exe"
data = Path(tempfile.mkdtemp())
file = data / "ustawienia.json"
env = dict(os.environ, MEGABYPASS_DATA=str(data), MEGABYPASS_PORT="47999")
u, g = ctypes.windll.user32, ctypes.windll.gdi32
u.SetProcessDPIAware()
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.GetDC.restype = w.HDC
g.CreateCompatibleDC.restype = w.HDC
g.CreateCompatibleBitmap.restype = g.SelectObject.restype = w.HANDLE
g.CreateCompatibleDC.argtypes = g.DeleteDC.argtypes = [w.HDC]
g.CreateCompatibleBitmap.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int]
g.SelectObject.argtypes = [w.HDC, w.HANDLE]
g.DeleteObject.argtypes = [w.HANDLE]
g.BitBlt.argtypes = [w.HDC] + [ctypes.c_int] * 4 + [w.HDC, ctypes.c_int, ctypes.c_int, w.DWORD]
g.GetDIBits.argtypes = [w.HDC, w.HANDLE, w.UINT, w.UINT, ctypes.c_void_p, ctypes.c_void_p, w.UINT]
u.ReleaseDC.argtypes = [w.HWND, w.HDC]
u.GetDC.argtypes = [w.HWND]
u.MoveWindow.argtypes = [w.HWND] + [ctypes.c_int] * 4 + [w.BOOL]
u.IsWindowVisible.argtypes = u.IsWindow.argtypes = [w.HWND]
u.GetWindowRect.argtypes = u.GetClientRect.argtypes = [w.HWND, ctypes.POINTER(w.RECT)]
ENUM = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
u.EnumWindows.argtypes = [ENUM, w.LPARAM]
u.EnumChildWindows.argtypes = [w.HWND, ENUM, w.LPARAM]
u.GetWindowThreadProcessId.argtypes = [w.HWND, ctypes.POINTER(w.DWORD)]
u.GetClassNameW.argtypes = [w.HWND, w.LPWSTR, ctypes.c_int]


def name(h):
    b = ctypes.create_unicode_buffer(256)
    u.GetClassNameW(h, b, 256)
    return b.value


def find(pid, what):
    out = []

    def one(h, _):
        p = w.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and name(h).startswith("MegaBypassSowka" + what):
            out.append(h)
        return True
    u.EnumWindows(ENUM(one), 0)
    return out[0] if out else None


def children(h):
    out = []
    u.EnumChildWindows(h, ENUM(lambda c, _: out.append(c) or True), 0)
    return [c for c in out if name(c) == "WRY_WEBVIEW"]


def rect(h, client=False):
    r = w.RECT()
    (u.GetClientRect if client else u.GetWindowRect)(h, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def until(f, what, s=30):
    end = time.time() + s
    while time.time() < end:
        v = f()
        if v:
            return v
        time.sleep(0.2)
    raise TimeoutError(what + (f", okno {rect(h)}, widoczne {u.IsWindowVisible(h)}, kolorów {shades[-1:]}" if "h" in globals() else ""))


def start(*args):
    return subprocess.Popen([str(exe), *args], env=env)


def settings():
    return json.loads(file.read_text(encoding="utf-8"))


passed = []


def ok(text):
    passed.append(text)
    print("OK  ", text, flush=True)


def broken(kind, e, tb):  # dziennika Actions nie widać bez logowania, a adnotacje tak
    where = " < ".join(str(f.lineno) for f in reversed(traceback.extract_tb(tb)))
    print(f"::error::test okna, linia {where}: {kind.__name__} {e} | przeszło: {passed}".replace("\n", " "), flush=True)
    sys.exit(1)


sys.excepthook = broken


def copy(text):
    q = subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard '{text}'"], capture_output=True, text=True)
    if q.returncode:
        raise RuntimeError(f"kopiowanie '{text[:20]}' nie wyszło: {q.stderr[:300]}")


copy("próba bez programu")
ok("kopiowanie działa, gdy program jest wyłączony")
file.write_text(json.dumps({"tray": True, "clip": True, "bypass": False, "lang": "pl", "update": False, "win": "60,50,960,690,0"}), encoding="utf-8")
p = start()
h = until(lambda: find(p.pid, "Okno"), "okno")
until(lambda: u.IsWindowVisible(h), "widoczne okno")
assert rect(h) == (60, 50, 960, 690), rect(h)
ok("okno wstaje tam, gdzie było ostatnio")


shades = []


def colours():
    """Zdjęcie ekranu w miejscu okna (GetPixel na ekranie czeka na każdą klatkę, więc trwałby minuty)."""
    l, t, r, b = rect(h)
    w_, h_ = r - l, b - t
    dc = u.GetDC(None)
    mem = g.CreateCompatibleDC(dc)
    bmp = g.CreateCompatibleBitmap(dc, w_, h_)
    old = g.SelectObject(mem, bmp)
    g.BitBlt(mem, 0, 0, w_, h_, dc, l, t, 0x00CC0020)
    g.SelectObject(mem, old)
    head = (ctypes.c_uint32 * 10)(40, w_, (-h_) & 0xFFFFFFFF, 1 | 32 << 16)
    px = (ctypes.c_uint32 * (w_ * h_))()
    g.GetDIBits(dc, bmp, 0, h_, px, head, 0)
    g.DeleteObject(bmp)
    g.DeleteDC(mem)
    u.ReleaseDC(None, dc)
    shades.append(len({px[y * w_ + x] for y in range(50, h_ - 20, 3) for x in range(20, w_ - 20, 3)}))
    return shades[-1] > 60


until(colours, "narysowany panel", 40)
ok("panel jest narysowany")
u.MoveWindow(h, 80, 40, 860, 620, True)
time.sleep(1)
panel = max(children(h), key=lambda c: u.IsWindowVisible(c) and rect(c)[2] - rect(c)[0])
assert abs((rect(panel)[2] - rect(panel)[0]) - rect(h, True)[2]) <= 1 and len(children(h)) == 1, (len(children(h)), rect(panel), rect(h, True))
ok("panel zmienia rozmiar razem z oknem")
time.sleep(3)
link = "https://mega.nz/file/AbCdEfGh#" + "k" * 43
copy(link)
time.sleep(1)
for n in range(8):  # program nie może przeszkadzać w kopiowaniu
    copy(f"zwykły tekst {n}")
until(lambda: "AbCdEfGh" in file.read_text(encoding="utf-8"), "link ze schowka w kolejce")
ok("skopiowany link trafia do kolejki")
u.PostMessageW(h, 0x10, 0, 0)  # krzyżyk
until(lambda: not u.IsWindowVisible(h), "schowane okno")
time.sleep(1)
assert p.poll() is None
ok("krzyżyk chowa okno, program działa dalej")
q = start()
until(lambda: u.IsWindowVisible(h), "okno pokazane przez drugie uruchomienie")
assert q.wait(15) == 0 and p.poll() is None
ok("drugie uruchomienie tylko pokazuje okno")
u.PostMessageW(h, 0x11, 0, 0)
s = settings()
p.kill()
p.wait()
s["tray"] = False
file.write_text(json.dumps(s), encoding="utf-8")
p = start()
h = until(lambda: find(p.pid, "Okno"), "okno po ponownym starcie")
until(colours, "narysowany panel", 40)
time.sleep(3)
u.MoveWindow(h, 100, 60, 900, 640, True)
time.sleep(1)
u.PostMessageW(h, 0x10, 0, 0)
try:
    assert p.wait(15) == 0
except subprocess.TimeoutExpired:
    raise RuntimeError(f"program nie wyszedł: okno {u.IsWindow(h)}, widoczne {u.IsWindowVisible(h)}, zasobnik {settings()['tray']}")
if (data / "zamykanie.txt").exists():
    print("::warning::zamykanie: " + (data / "zamykanie.txt").read_text(encoding="utf-8"))
s = settings()
assert s["win"] == "100,60,1000,700,0" and "AbCdEfGh" in json.dumps(s), s
ok("bez zasobnika krzyżyk zamyka program, a miejsce okna i kolejka są zapisane")
p = start("--tray")
h = until(lambda: find(p.pid, "Okno"), "schowane okno")
time.sleep(4)
assert not u.IsWindowVisible(h) and p.poll() is None
p.kill()
ok("start z Windows nie pokazuje okna")
print("::notice::okno, zasobnik i schowek działają")
