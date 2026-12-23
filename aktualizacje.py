# -*- coding: utf-8 -*-
"""Aktualizacje z wydań na GitHubie: sprawdzenie, pobranie w tle, suma kontrolna i cicha instalacja.

Instalator uruchamia się dopiero, gdy program się zamyka; sam czeka na jego koniec i włącza nową wersję."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import threading
import urllib.request
from pathlib import Path
from urllib.parse import urlsplit

REPO = "Yasaiek/MegaBypass"
SETUP = "MegaBypass-Setup.exe"


def numbers(v):
    """"v1.10.2" → (1, 10, 2); coś innego niż trzy liczby → None."""
    m = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)", str(v or "").strip())
    return tuple(int(x) for x in m.groups()) if m else None


class Updater:
    API = "https://api.github.com/repos/%s/releases/latest" % REPO
    FILES = "https://github.com/%s/releases/download/v%%s/" % REPO
    HOSTS = ("github.com", ".githubusercontent.com")
    MAX = 1 << 30

    def __init__(self, version, folder, can_install, emit=lambda state: None):
        self.version, self.folder, self.can_install, self.emit = version, Path(folder), can_install, emit
        self.lock = threading.Lock()
        self.s = {"state": "idle", "version": version, "new": "", "pct": 0, "error": "", "install": can_install}
        self.file = None

    def state(self):
        return dict(self.s)

    def _set(self, **k):
        self.s = {**self.s, **k}
        self.emit(self.state())

    # --- ile razy próbowałem daną wersję: nieudana instalacja nie może wracać w kółko -------------
    def _tries(self):
        try:
            d = json.loads((self.folder / "proby.json").read_text(encoding="utf-8"))
            return d["n"] if d["version"] == self.s["new"] else 0
        except (OSError, ValueError, KeyError, TypeError):
            return 0

    def may_auto(self):
        return self.s["state"] == "ready" and self._tries() < 2

    def clean(self):
        """Po udanej aktualizacji instalator jest już niepotrzebny."""
        if self.s["state"] in ("idle", "latest"):
            shutil.rmtree(self.folder, ignore_errors=True)

    # --- sieć --------------------------------------------------------------------------------------
    def _open(self, url):
        r = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "MegaBypass", "Accept": "*/*"}), timeout=30)
        self._trust(r.geturl())
        return r

    def _trust(self, url):
        u = urlsplit(url)
        if u.scheme != "https" or not any(u.hostname == h or (h[0] == "." and u.hostname.endswith(h)) for h in (*self.HOSTS, "api.github.com")):
            raise OSError("zły adres: %s" % u.hostname)

    def check(self, download=True):
        """W tle: sprawdza i, gdy download, od razu pobiera. Drugie wywołanie w trakcie nic nie robi."""
        if not self.lock.acquire(blocking=False):
            return False
        threading.Thread(target=self._work, args=(download,), daemon=True).start()
        return True

    def _work(self, download):
        try:
            if self.s["state"] != "ready":
                self._set(state="checking", error="")
            with self._open(self.API) as r:
                tag = json.loads(r.read(1 << 20)).get("tag_name")
            new = numbers(tag)
            if not new or new <= numbers(self.version):
                self._set(state="latest", new="")
                return
            name = "%d.%d.%d" % new
            if self.s["state"] == "ready" and self.s["new"] == name:
                return
            self._set(state="found", new=name, pct=0)
            if download and self.can_install:
                self._download(name)
        except Exception as ex:  # noqa: BLE001
            self._set(state="error", error=str(ex) or type(ex).__name__)
        finally:
            self.lock.release()

    def _download(self, name):
        base = self.FILES % name
        with self._open(base + "SHA256.txt") as r:
            text = r.read(4096).decode("ascii", "ignore")
        m = re.search(r"\b([0-9a-fA-F]{64})\b\s+\*?" + re.escape(SETUP), text)
        if not m:
            raise OSError("wydanie nie ma sumy kontrolnej")
        want, path = m.group(1).lower(), self.folder / ("MegaBypass-%s.exe" % name)
        self.folder.mkdir(parents=True, exist_ok=True)
        if not (path.exists() and self._sum(path) == want):
            for old in self.folder.glob("MegaBypass-*"):
                old.unlink(missing_ok=True)
            part, h, got, shown = path.with_suffix(".part"), hashlib.sha256(), 0, -1
            with self._open(base + SETUP) as r, open(part, "wb") as f:
                size = int(r.headers.get("Content-Length") or 0)
                while True:
                    b = r.read(1 << 18)
                    if not b:
                        break
                    got += len(b)
                    if got > self.MAX:
                        raise OSError("plik jest za duży")
                    f.write(b)
                    h.update(b)
                    pct = got * 100 // size if size else 0
                    if pct != shown:
                        shown = pct
                        self._set(state="downloading", pct=min(pct, 100))
            if h.hexdigest() != want:
                part.unlink(missing_ok=True)
                raise OSError("zła suma kontrolna")
            os.replace(part, path)
        self.file, self.sum = path, want
        self._set(state="ready", pct=100)

    @staticmethod
    def _sum(path):
        h = hashlib.sha256()
        with open(path, "rb") as f:
            for b in iter(lambda: f.read(1 << 20), b""):
                h.update(b)
        return h.hexdigest()

    # --- instalacja ----------------------------------------------------------------------------------
    def launch(self, hidden, extra=()):
        """Uruchamia instalator, który poczeka, aż ten program się zamknie. Zaraz potem trzeba zakończyć program."""
        if self.s["state"] != "ready" or not self.file or self._sum(self.file) != self.sum:
            raise OSError("instalator jest uszkodzony")
        n = self._tries() + 1
        (self.folder / "proby.json").write_text(json.dumps({"version": self.s["new"], "n": n}), encoding="utf-8")
        env = {k: v for k, v in os.environ.items() if not k.startswith("_PYI_")}
        env["PYINSTALLER_RESET_ENVIRONMENT"] = "1"  # nowa wersja ma wstać jak uruchomiona od zera
        subprocess.Popen([str(self.file), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER", "/FORCECLOSEAPPLICATIONS",
                          "/waitpid=%d" % os.getpid(), "/relaunch=%s" % ("tray" if hidden else "show"),
                          "/LOG=%s" % (self.folder / "instalacja.log"), *extra],
                         cwd=str(self.folder), env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True)
