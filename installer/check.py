# -*- coding: utf-8 -*-
"""Sprawdza gotowy .exe: czy startuje bez okna, czy panel wstaje, czy silnik i narzędzia działają.
Wywołanie:  python installer/check.py dist/MegaBypass"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

exe = Path(sys.argv[1]).resolve() / "MegaBypass.exe"
out = Path(tempfile.mkdtemp()) / "wynik.json"
env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QTWEBENGINE_CHROMIUM_FLAGS="--disable-gpu")
subprocess.run([str(exe), "--selftest", str(out)], env=env, timeout=180, check=False)
r = json.loads(out.read_text(encoding="utf-8")) if out.exists() else {"error": "program nic nie zapisał"}
print(json.dumps(r, ensure_ascii=False, indent=1))
sys.exit(0 if r.get("ok") else 1)
