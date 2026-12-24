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
g.GetPixel.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int]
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
    raise SystemExit("::error::nie doczekałem się: " + what)


def start(*args):
    return subprocess.Popen([str(exe), *args], env=env)


def settings():
    return json.loads(file.read_text(encoding="utf-8"))


def ok(text):
    print("OK  ", text, flush=True)


file.write_text(json.dumps({"tray": True, "clip": True, "bypass": False, "lang": "pl", "update": False, "win": "60,50,960,690,0"}), encoding="utf-8")
p = start()
h = until(lambda: find(p.pid, "Okno"), "okno")
until(lambda: u.IsWindowVisible(h), "widoczne okno")
assert rect(h) == (60, 50, 960, 690), rect(h)
ok("okno wstaje tam, gdzie było ostatnio")


def colours():
    l, t, r, b = rect(h)
    dc = u.GetDC(None)
    s = {g.GetPixel(dc, x, y) for x in range(l + 20, r - 20, 9) for y in range(t + 50, b - 20, 9)}
    return len(s) > 60


until(colours, "narysowany panel", 40)
ok("panel jest narysowany")
u.MoveWindow(h, 80, 40, 860, 620, True)
time.sleep(1)
panel = max(children(h), key=lambda c: u.IsWindowVisible(c) and rect(c)[2] - rect(c)[0])
assert abs((rect(panel)[2] - rect(panel)[0]) - rect(h, True)[2]) <= 1 and len(children(h)) == 2, (rect(panel), rect(h, True))
ok("panel zmienia rozmiar razem z oknem")
time.sleep(3)
link = "https://mega.nz/file/AbCdEfGh#" + "k" * 43
subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard '{link}'"], check=True)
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
assert p.wait(15) == 0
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
