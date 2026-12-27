# -*- coding: utf-8 -*-
"""Tylko na GitHubie: instaluje prawdziwe 1.1.2 i aktualizuje je nowym instalatorem dokładnie tak, jak robi to stary program.
Wywołanie:  python installer/upgrade.py dist/MegaBypass-Setup.exe 2.0.0"""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.request
import winreg
from pathlib import Path

if not os.environ.get("GITHUB_ACTIONS"):
    raise SystemExit("ten test instaluje program, uruchamiaj go tylko w GitHub Actions")
setup, version = Path(sys.argv[1]).resolve(), sys.argv[2]
work = Path(tempfile.mkdtemp())
old = work / "stary.exe"
urllib.request.urlretrieve("https://github.com/Yasaiek/MegaBypass/releases/download/v1.1.2/MegaBypass-Setup.exe", old)
quiet = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER"]
subprocess.run([str(old), *quiet], check=True, timeout=300)
UNINSTALL = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B4E0C-3D5B-4C57-9A1C-6C3A1E5B7F42}_is1"


def installed():
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, UNINSTALL) as k:
        return winreg.QueryValueEx(k, "DisplayVersion")[0], Path(winreg.QueryValueEx(k, "InstallLocation")[0])


def memory():
    """Ile pamięci zajmuje program razem z oknem (wszystkie procesy, które sam uruchomił)."""
    ps = ("$a=Get-CimInstance Win32_Process; $ids=@(($a|?{$_.Name -eq 'MegaBypass.exe'}).ProcessId); do{$n=$ids.Count; $ids=@($a|?{$ids -contains $_.ProcessId -or $ids -contains $_.ParentProcessId}).ProcessId}while($ids.Count -ne $n);"
          "$a|?{$ids -contains $_.ProcessId}|%{ $t=if($_.CommandLine -match '--type=(\\S+)'){$matches[1]}else{$_.Name}; '{0} {1}' -f $t,[int]((Get-Process -Id $_.ProcessId -ea 0).PrivateMemorySize64/1MB) }")
    rows = [r.rsplit(" ", 1) for r in subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.splitlines() if " " in r]
    return f"{sum(int(r[1]) for r in rows)} ({', '.join(' '.join(r) for r in rows)})"


v, app = installed()
assert v == "1.1.2" and (app / "_internal").is_dir(), (v, app)
size = lambda: sum(f.stat().st_size for f in app.rglob("*") if f.is_file()) >> 20
before = size()
data = Path(os.environ["LOCALAPPDATA"]) / "Sowka" / "MegaBypassSowka"
data.mkdir(parents=True, exist_ok=True)
(data / "ustawienia.json").write_text(json.dumps({"lang": "de", "bypass": False, "folder": "C:\\pobrane", "lastVersion": "1.1.2", "update": False, "tray": True, "theme": "ocean"}), encoding="utf-8")
running = subprocess.Popen([str(app / "MegaBypass.exe"), "--tray"], env=dict(os.environ, QTWEBENGINE_CHROMIUM_FLAGS="--disable-gpu"))
time.sleep(12)
assert running.poll() is None, "stara wersja nie wstała"
ram = memory()
# tak samo woła instalator aktualizacje.py z 1.1.2: instalator czeka, a program kończy się chwilę później
new = subprocess.Popen([str(setup), *quiet, "/FORCECLOSEAPPLICATIONS", f"/waitpid={running.pid}", "/relaunch=tray", f"/LOG={work / 'instalacja.log'}", f"/DIR={app}"])
time.sleep(3)
running.kill()
assert new.wait(300) == 0, (work / "instalacja.log").read_text(encoding="utf-8", errors="replace")[-3000:]
v, where = installed()
assert v == version and where == app, (v, where, app)
assert not (app / "_internal").exists(), "zostały pliki Pythona"
for _ in range(60):  # instalator ma sam włączyć nową wersję, a ta zapisuje swój numer w ustawieniach
    time.sleep(1)
    s = json.loads((data / "ustawienia.json").read_text(encoding="utf-8"))
    if s.get("lastVersion") == version:
        break
time.sleep(10)
print("::notice::po aktualizacji:", s.get("lastVersion"), "| rozmiar", before, "->", size(), "MB | pamięć", ram, "->", memory(), "MB")
assert s["lastVersion"] == version and s["folder"] == "C:\\pobrane" and s["theme"] == "ocean" and s["lang"] == "de", s
names = subprocess.run(["tasklist", "/fi", "imagename eq MegaBypass.exe", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout
assert names.count("MegaBypass.exe") == 1, names
subprocess.run(["taskkill", "/f", "/im", "MegaBypass.exe"], check=False)
subprocess.run([sys.executable, str(Path(__file__).with_name("check.py")), str(app)], check=True)
print("aktualizacja 1.1.2 ->", version, "działa")

# mała aktualizacja: bez narzędzi, tylko na zainstalowany program
light = setup.with_name("MegaBypass-Update.exe")
print("::notice::instalator:", setup.stat().st_size >> 20, "MB | mała aktualizacja:", light.stat().st_size >> 20, "MB")
assert light.stat().st_size < 15 << 20
tools = lambda: {f.name: (f.stat().st_size, f.stat().st_mtime) for f in (app / "tools").iterdir()}
had, exe = tools(), app / "MegaBypass.exe"
exe.write_bytes(b"stary program")
subprocess.run([str(light), *quiet, f"/DIR={app}"], check=True, timeout=300)
assert exe.stat().st_size > 1 << 20 and tools() == had and installed() == (version, app)
subprocess.run([sys.executable, str(Path(__file__).with_name("check.py")), str(app)], check=True)
empty = work / "pusty"
assert subprocess.run([str(light), *quiet, f"/DIR={empty}"], timeout=300).returncode != 0 and not (empty / "MegaBypass.exe").exists()
print("mała aktualizacja działa")
