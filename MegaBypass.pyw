# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – aplikacja.

Wklejasz linki -> bypass.city (także przez pasty z kolejnym linkiem) -> link mega
-> własny silnik (mega.py) pobiera do wybranego folderu.

Aplikacja siedzi w zasobniku, a stronę bypass.city pokazuje po prawej tylko wtedy, gdy captchę trzeba kliknąć.
Interfejs: folder MegaBypass. Języki: folder jezyki.
"""
import concurrent.futures
import base64
import html
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urljoin

APP_NAME = "MegaBypass by Yasaiek"
APP_ID = "MegaBypassSowka"
VERSION = "1.1.2"  # nowy numer wypchnięty na main = nowe wydanie na GitHubie
FROZEN = bool(getattr(sys, "frozen", False))  # działa jako .exe
BASE = Path(__file__).resolve().parent         # pliki programu
ROOT = Path(sys.executable).resolve().parent if FROZEN else BASE  # folder, który widzi użytkownik
TOOLS = ROOT / "tools"                         # yt-dlp i ffmpeg dołączone do wersji .exe
UI_DIR = BASE / "MegaBypass"
LANG_DIR = BASE / "jezyki"
LINK_PORT = 47814  # tu rozszerzenie z Zen oddaje linki (ten sam numer ma extensions/source/background.js)
MEGA_RE = re.compile(r"^https?://mega(?:\.co)?\.nz/(?:#F?!|file/|folder/)", re.I)
NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0


# --------------------------------------------------------------------------
# Pierwsze uruchomienie: doinstalowanie PySide6 (okno i przeglądarka) i cryptography (odszyfrowanie plików z mega)
# --------------------------------------------------------------------------
def ensure_qt():
    if FROZEN:
        return
    try:
        import cryptography.hazmat.primitives.ciphers  # noqa: F401
        import PySide6.QtWebEngineWidgets  # noqa: F401
        return
    except ImportError:
        pass
    import tkinter as tk
    from tkinter import messagebox, ttk

    root = tk.Tk()
    root.title(APP_NAME)
    root.configure(bg="#1a1b1e")
    root.resizable(False, False)
    tk.Label(root, text="MegaBypass – pierwsze uruchomienie", fg="#ededf0", bg="#1a1b1e",
             font=("Segoe UI", 13, "bold")).pack(padx=28, pady=(22, 4))
    tk.Label(root, text="Pobieram składniki (PySide6 i cryptography, ok. 250 MB). To jednorazowe,\nmoże potrwać kilka minut…",
             fg="#9092a0", bg="#1a1b1e", font=("Segoe UI", 10), justify="center").pack(padx=28)
    bar = ttk.Progressbar(root, mode="indeterminate", length=360)
    bar.pack(padx=28, pady=(16, 24))
    bar.start(12)
    result = {}

    def work():
        exe = sys.executable
        if exe.lower().endswith("pythonw.exe") and os.path.exists(exe[:-5] + ".exe"):
            exe = exe[:-5] + ".exe"
        try:
            p = subprocess.run([exe, "-m", "pip", "install", "--upgrade", "PySide6", "cryptography"],
                               capture_output=True, text=True, creationflags=NO_WINDOW)
            result["code"] = p.returncode
            result["out"] = (p.stdout or "")[-600:] + (p.stderr or "")[-900:]
        except Exception as ex:  # noqa: BLE001
            result["code"] = 1
            result["out"] = str(ex)
        root.after(0, root.quit)

    threading.Thread(target=work, daemon=True).start()
    root.mainloop()
    if result.get("code") != 0:
        messagebox.showerror(APP_NAME, "Nie udało się zainstalować składników.\n\n"
                             "Spróbuj ręcznie w cmd:  pip install PySide6 cryptography\n\n" + result.get("out", ""))
        root.destroy()
        sys.exit(1)
    root.destroy()
    subprocess.Popen([sys.executable, str(Path(__file__).resolve())] + sys.argv[1:], cwd=str(BASE))
    sys.exit(0)


ensure_qt()

import aktualizacje  # noqa: E402
import hosty  # noqa: E402
import konwersja as kw  # noqa: E402
import mega  # noqa: E402
import wolno  # noqa: E402
from PySide6.QtCore import (QByteArray, QFile, QIODevice, QLocale, QObject, QStandardPaths, QTimer, QUrl, Qt,  # noqa: E402
                            Signal, Slot)
from PySide6.QtGui import QAction, QColor, QDesktopServices, QIcon, QPalette  # noqa: E402
from PySide6.QtNetwork import QLocalServer, QLocalSocket  # noqa: E402
from PySide6.QtWebChannel import QWebChannel  # noqa: E402
from PySide6.QtWebEngineCore import QWebEnginePage, QWebEngineProfile, QWebEngineScript  # noqa: E402
from PySide6.QtWebEngineWidgets import QWebEngineView  # noqa: E402
from PySide6.QtWidgets import (QApplication, QFileDialog, QLabel, QMainWindow, QMenu, QSplitter,  # noqa: E402
                               QSystemTrayIcon, QVBoxLayout, QWidget)

def idle_html():
    return """<!doctype html><html><body style="margin:0;height:100vh;display:grid;place-items:center;background:#0e0e12;
color:#a2a3b2;font:15px 'Segoe UI',system-ui,sans-serif;text-align:center"><p>%s</p></body></html>""" % html.escape(
        tr("Tu pojawi się bypass.city. Gdy strona poprosi o captchę, kliknij ją tutaj."))


def data_dir() -> Path:
    p = Path(os.environ.get("MEGABYPASS_DATA") or QStandardPaths.writableLocation(QStandardPaths.StandardLocation.AppLocalDataLocation))
    p.mkdir(parents=True, exist_ok=True)
    return p


class Settings:
    DEFAULTS = {"folder": "", "total": 0, "clip": False, "autostart": False, "tray": True, "sort": True, "thumbs": True,
                "bypass": True, "proxyAuto": True, "cdaFolder": "", "anime": False, "animeName": "", "filmFormat": "mp4", "filmQuality": "best", "filmRate": "best", "animeStart": {}, "animeSeen": {},
                "links": "", "queue": [], "queueRun": False, "win": "", "theme": "megabypass", "deco": True, "lang": "auto",
                "smartproxy": False, "update": True, "lastVersion": "", "delMode": "all", "delExt": "txt,url,lnk,html,nfo"}

    def __init__(self):
        self.path = data_dir() / "ustawienia.json"
        self.values = dict(self.DEFAULTS)
        try:
            self.values.update(json.loads(self.path.read_text(encoding="utf-8")))
        except Exception:  # noqa: BLE001
            pass

    def update(self, new):
        self.values.update(new or {})
        try:
            # najpierw obok, potem podmiana: przerwany zapis nie zniszczy ustawień i kolejki
            tmp = self.path.with_suffix(".tmp")
            tmp.write_text(json.dumps(self.values, ensure_ascii=False, indent=1), encoding="utf-8")
            os.replace(tmp, self.path)
        except Exception:  # noqa: BLE001
            pass


class Lang:
    """Tłumaczenia z folderu jezyki; kluczem jest polski tekst (tak samo jak w panelu, jezyk.js)."""
    CODES = ("pl", "en", "de", "fr", "es", "it", "pt", "ru", "uk", "tr", "ja", "zh")

    def __init__(self):
        self.code, self.dict = "pl", {}

    def choose(self, want):
        if want not in self.CODES:
            want = QLocale.system().name()[:2].lower()
        self.code = want if want in self.CODES else "en"
        self.dict = {}
        if self.code != "pl":
            try:
                self.dict = json.loads((LANG_DIR / (self.code + ".json")).read_text(encoding="utf-8"))
            except (OSError, ValueError):
                self.code = "pl"
        return {"code": self.code, "dict": self.dict}

    def __call__(self, text):
        return self.dict.get(text, text)


tr = Lang()


def own_command(*args):
    """Polecenie, które uruchamia ten program: .exe albo skrypt przez Pythona bez okna konsoli."""
    exe = sys.executable
    if FROZEN:
        return [exe, *args]
    if exe.lower().endswith("python.exe") and os.path.exists(exe[:-4] + "w.exe"):
        exe = exe[:-4] + "w.exe"
    return [exe, str(Path(__file__).resolve()), *args]


def set_autostart(on: bool):
    """Start z Windows: wpis w HKCU\\...\\Run (tylko dla tego użytkownika)."""
    if sys.platform != "win32":
        return
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run",
                        0, winreg.KEY_SET_VALUE) as key:
        if on:
            winreg.SetValueEx(key, APP_ID, 0, winreg.REG_SZ,
                              subprocess.list2cmdline(own_command("--tray")))
        else:
            try:
                winreg.DeleteValue(key, APP_ID)
            except FileNotFoundError:
                pass


def start_proxy_tester():
    """Odpala proxy_tester.pyw w osobnym oknie."""
    try:
        subprocess.Popen(own_command("--tester"), cwd=str(ROOT), stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True)
    except Exception as ex:  # noqa: BLE001
        return {"ok": False, "error": "Nie mogę odpalić testera proxy: %s" % ex}
    return {"ok": True}


def old_proxy_list():
    """Lista SmartProxy z MegaBasterd, którego używała poprzednia wersja (tylko odczyt, raz)."""
    import sqlite3
    for db in sorted(Path.home().glob(".megabasterd*/megabasterd.db"), key=lambda f: f.stat().st_mtime, reverse=True):
        try:
            con = sqlite3.connect("file:%s?mode=ro" % db.as_posix(), uri=True)
            try:
                row = con.execute("select value from settings where key='custom_proxy_list'").fetchone()
            finally:
                con.close()
            if row and (row[0] or "").strip():
                return row[0]
        except sqlite3.Error:
            continue
    return ""


def busy_screen():
    """Gra albo film na pełnym ekranie, prezentacja: wtedy aktualizacja czeka."""
    if sys.platform != "win32":
        return False
    import ctypes
    what = ctypes.c_int(0)
    return ctypes.windll.shell32.SHQueryUserNotificationState(ctypes.byref(what)) == 0 and what.value in (2, 3, 4)


def tester_config():
    """Ustawienia testera leżą razem z resztą danych; stare, obok programu, przenoszę raz."""
    new, old = data_dir() / "proxy_tester.json", BASE / "proxy_tester_config.json"
    if not new.exists() and old.exists():
        try:
            shutil.copyfile(old, new)
        except OSError:
            pass
    return new


class ProxyTester:
    """Silnik z proxy_tester.pyw odpalany w tle; działające proxy trafiają do SmartProxy."""

    def __init__(self):
        self.request = None  # Engine.request, gdy silnik mega już działa
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.mod = None
        self.good = []       # [(prędkość, linia do SmartProxy)]
        self.s = self._blank()

    @staticmethod
    def _blank():
        return {"running": False, "phase": "", "total": 0, "done": 0, "ok": 0, "slow": 0, "bad": 0,
                "base": None, "top": [], "error": "", "apply": None}

    def engine(self):
        if self.mod is None:
            import importlib.machinery
            import importlib.util
            path = str(BASE / "proxy_tester.pyw")
            if not os.path.exists(path):
                raise RuntimeError("Nie widzę proxy_tester.pyw w folderze %s" % BASE)
            loader = importlib.machinery.SourceFileLoader("proxy_tester", path)
            mod = importlib.util.module_from_spec(importlib.util.spec_from_loader("proxy_tester", loader))
            loader.exec_module(mod)
            mod.CFG_PATH = str(tester_config())
            self.mod = mod
        return self.mod

    def config(self):
        """Te same ustawienia, których używa osobne okno testera (proxy_tester_config.json)."""
        eng = self.engine()
        cfg = dict(eng.DEFAULTS)
        try:
            with open(eng.CFG_PATH, encoding="utf-8") as f:
                cfg.update(json.load(f))
        except Exception:  # noqa: BLE001
            pass
        return cfg

    def remember(self, link, proxies, min_kbs):
        """Zapamiętuje pola z karty Proxy bez uruchamiania testu."""
        cfg = self.config()
        cfg.update(link=link.strip(), proxies=proxies.strip())
        try:
            cfg["min_kbs"] = max(1, int(float(str(min_kbs).replace(",", "."))))
        except ValueError:
            pass
        try:
            with open(self.engine().CFG_PATH, "w", encoding="utf-8") as f:
                json.dump(cfg, f, ensure_ascii=False, indent=1)
        except OSError as ex:
            return {"ok": False, "error": str(ex)}
        return {"ok": True}

    def start(self, link, proxies, min_kbs, auto):
        if self.s["running"]:
            return {"ok": False, "error": "test już trwa"}
        eng = self.engine()
        cfg = self.config()
        try:
            min_kbs = max(1, int(float(str(min_kbs).replace(",", "."))))
        except ValueError:
            return {"ok": False, "error": "minimalna prędkość to nie jest liczba"}
        cfg.update(link=link.strip(), proxies=proxies.strip(), min_kbs=min_kbs)
        try:
            eng.parse_mega_link(cfg["link"])
        except eng.MegaError as ex:
            return {"ok": False, "error": "link testowy: %s" % ex}
        kind = {"HTTP": "http", "SOCKS5": "socks5", "SOCKS4": "socks4"}.get(cfg.get("kind"))
        items, bad = eng.parse_proxy_list(cfg["proxies"], kind)
        if not items:
            return {"ok": False, "error": "lista proxy jest pusta"}
        try:
            with open(eng.CFG_PATH, "w", encoding="utf-8") as f:
                json.dump(cfg, f, ensure_ascii=False, indent=1)
        except OSError:
            pass
        self.stop = threading.Event()
        self.good = []
        self.s = dict(self._blank(), running=True, total=len(items), phase="zaczynam…")
        threading.Thread(target=self._run, args=(eng, cfg, items, auto, self.stop), daemon=True).start()
        return {"ok": True, "count": len(items), "badLines": bad}

    def _run(self, eng, cfg, items, auto, stop):
        def emit(kind, data):
            with self.lock:
                s = self.s
                if kind == "status":
                    s["phase"] = data
                elif kind == "fatal":
                    s["error"] = str(data)
                elif kind == "result" and data.proxy is None:
                    s["base"] = data.speed
                elif kind == "result" and data.status != "stop":
                    s["done"] += 1
                    s[data.status if data.status in ("ok", "slow") else "bad"] += 1
                    if data.status == "ok":
                        self.good.append((data.speed or 0, data.proxy.as_megabasterd()))
                        s["top"].append({"proxy": data.proxy.label(), "kind": data.proxy.kind or "", "speed": data.speed or 0})
                        s["top"] = sorted(s["top"], key=lambda t: -t["speed"])[:6]
        try:
            eng.run_all(cfg["link"], items, cfg, stop, emit)
        except Exception as ex:  # noqa: BLE001
            emit("fatal", ex)
        if auto and self.good:
            emit("status", "wpisuję do SmartProxy…")
            self.apply()
        with self.lock:
            self.s["phase"] = "przerwane" if stop.is_set() else "koniec"
            self.s["running"] = False

    def state(self):
        with self.lock:
            return json.loads(json.dumps(self.s))

    def apply(self):
        """Wpisuje działające proxy (od najszybszego) do SmartProxy; poprzednia lista idzie do pliku."""
        with self.lock:
            lines = [ln for _v, ln in sorted(self.good, key=lambda g: -g[0])]
        if not lines:
            return {"ok": False, "error": "nie ma jeszcze żadnego działającego proxy"}
        r = self.request("/smartproxy", "POST", "\n".join(lines))
        if r.get("ok"):
            old = (r.get("previous") or "").strip()
            if old:
                try:
                    with open(data_dir() / "smartproxy_poprzednie_listy.txt", "a", encoding="utf-8") as f:
                        f.write("# %s\n%s\n\n" % (time.strftime("%Y-%m-%d %H:%M:%S"), old))
                except OSError:
                    pass
            out = {"ok": True, "added": len(lines), "count": r.get("count", 0)}
        else:
            out = {"ok": False, "error": r.get("error") or "nie udało się"}
        with self.lock:
            self.s["apply"] = out
        return out


def find_tool(name):
    """yt-dlp / ffmpeg: dołączone do programu, z PATH albo z miejsca, gdzie wkłada je winget."""
    own = TOOLS / (name + ".exe")
    if own.exists():
        return str(own)
    p = shutil.which(name)
    if p:
        return p
    root = os.environ.get("LOCALAPPDATA")
    if root:
        link = Path(root, "Microsoft", "WinGet", "Links", name + ".exe")
        if link.exists():
            return str(link)
        for f in Path(root, "Microsoft", "WinGet", "Packages").glob("yt-dlp*/**/%s.exe" % name):
            return str(f)
    return None


_ytdlp = {"at": 0.0, "lock": threading.Lock()}


def update_ytdlp(pause=3600):
    """Strony ciągle się zmieniają, więc dołączony yt-dlp sam się odświeża (z oficjalnych wydań na GitHubie)."""
    exe = TOOLS / "yt-dlp.exe"
    if not exe.exists() or time.time() - _ytdlp["at"] < pause or not _ytdlp["lock"].acquire(blocking=False):
        return
    _ytdlp["at"] = time.time()

    def work():
        try:
            subprocess.run([str(exe), "--ignore-config", "-U"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, creationflags=NO_WINDOW, timeout=300)
        except (OSError, subprocess.SubprocessError):
            pass  # następnym razem
        finally:
            _ytdlp["lock"].release()
    threading.Thread(target=work, daemon=True).start()


class Episodes:
    """Tryb anime: numery odcinków. Najwyższy odcinek w folderze + 1 albo od wybranego numeru, z pominięciem trwających."""
    VIDEO = {"mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "flv", "mpg", "mpeg", "ts", "m2ts", "mts",
             "3gp", "ogv", "divx", "asf"}
    # te same wzory ma mostek (Bridge.java, EPISODE)
    RX = [re.compile(r"s\d{1,2}\s*e(\d{1,4})(?!\d)", re.I),
          re.compile(r"(?<![^\W\d_])(?:odc(?:inek)?|ep(?:isode|izod)?|e)[\s.#-]*(\d{1,4})(?!\d)", re.I),
          re.compile(r"(?:^|\s)-\s*(\d{1,4})(?:v\d)?(?=\s|$)"),
          re.compile(r"^(\d{1,4})$")]

    def __init__(self):
        self.lock = threading.Lock()
        self.busy = {}  # (folder, seria) -> numery nadane trwającym pobieraniom

    @classmethod
    def of(cls, name, series):
        """Numer odcinka z nazwy pliku albo -1."""
        s = re.sub(r"\[[^\]]*\]|\([^)]*\)", " ", os.path.splitext(name)[0].replace("_", " "))
        s = re.sub(r"\s+", " ", s).strip()
        if s.lower().startswith(series.lower()):
            s = s[len(series):].strip()  # liczba w samym tytule serii to nie numer odcinka
        for rx in cls.RX:
            m = rx.search(s)
            if m:
                return int(m.group(1))
        return -1

    @staticmethod
    def names(folder):
        try:
            return os.listdir(folder)
        except OSError:
            return []

    def have(self, folder, series):
        return {self.of(n, series) for n in self.names(folder) if os.path.splitext(n)[1][1:].lower() in self.VIDEO} - {-1}

    def taken(self, folder, series, num):
        stem = ("%s odc. %d." % (series, num)).lower()
        return any(n.lower().startswith(stem) for n in self.names(folder))

    @staticmethod
    def _key(folder, series):
        return os.path.normcase(os.path.normpath(folder)), series.lower()

    def _forget(self, folder, busy):
        """Puste foldery robocze = nic się tu nie pobiera, więc żaden numer nie jest zajęty."""
        if not any(self.names(os.path.join(folder, d)) for d in ("_pobieranie", "_pobieranie_cda")):
            busy.clear()

    def release(self, folder, series, num):
        """Pobieranie skończone albo nieudane: numer nie jest już zajęty przez to zadanie."""
        with self.lock:
            self.busy.get(self._key(folder, series), set()).discard(num)

    def gaps(self, folder, series, start=0, skip=()):
        """Brakujące odcinki między pierwszym a ostatnim w folderze (od wybranego numeru, bez właśnie pobieranych) oraz następny."""
        have = self.have(folder, series)
        mine = {n for n in have if n >= start}
        with self.lock:
            busy = self.busy.setdefault(self._key(folder, series), set())
            self._forget(folder, busy)
            gone = have | busy
        missing = [n for n in range(min(mine), max(mine)) if n not in gone] if mine else []
        return {"missing": missing, "have": sorted(have), "busy": sorted(busy), "next": self.take(folder, series, skip, peek=True, start=start)[0]}

    @classmethod
    def hint(cls, text, series, nums):
        """Który z numerów nums zdradza tytuł filmu ("Kyoufu8 WEB HEVC" -> 8). 0, gdy żaden albo kilka."""
        n = cls.of(text + ".x", series)
        if n in nums:
            return n
        text = re.sub(re.escape(series), " ", text, flags=re.I)
        found = {int(x) for x in re.findall(r"(?<!\d)(\d{1,4})(?![\dpx])", text)} & set(nums)
        return found.pop() if len(found) == 1 else 0

    def take(self, folder, series, skip=(), count=1, peek=False, start=0):
        """Kolejne wolne numery; peek=True tylko podgląda, niczego nie rezerwuje."""
        with self.lock:
            busy = self.busy.setdefault(self._key(folder, series), set())
            self._forget(folder, busy)
            n, over = mega.so.counter(self.have(folder, series), start)
            skip, out = set(skip), []
            while len(out) < count:
                if n not in busy and n not in skip and not self.taken(folder, series, n):
                    out.append(n)
                n = over(n + 1)
            if not peek:
                busy.update(out)
            return out

    def present(self, folder, series, num):
        """Czy film z tym numerem odcinka już tu leży (pod dowolną nazwą)."""
        return self.taken(folder, series, num) or any(
            self.of(n, series) == num for n in self.names(folder) if os.path.splitext(n)[1][1:].lower() in self.VIDEO)

    def reserve(self, folder, series, num):
        with self.lock:
            self.busy.setdefault(self._key(folder, series), set()).add(num)


class Cda:
    """Pobieranie filmów z cda.pl, VK i stron z hosty.py przez yt-dlp: zawsze bez proxy, w wybranej jakości i formacie."""
    MAX = 2  # ile filmów naraz
    HELP = "zainstaluj w PowerShell:  winget install yt-dlp.yt-dlp"

    def __init__(self, browser=None):
        self.browser = browser  # LinkServer: droga do Zen
        self.slow_why = lambda _id: ""  # czemu pobiera się wolno (wolno.py)
        self.episodes = Episodes()
        self.lock = threading.RLock()
        self.jobs = []        # czekające i pobierane
        self.finished = []    # ostatnio zakończone (dla panelu)
        self.seq = 0
        self.done = 0
        self.paused = False
        self.closing = False
        self.path = data_dir() / "cda_kolejka.json"
        try:  # niedokończone z poprzedniego razu
            for j in json.loads(self.path.read_text(encoding="utf-8")):
                self._add(j["id"], j["url"], j["dir"], j.get("series") or "", int(j.get("num") or 0),
                          hosty.clean_stream(j.get("stream")), j.get("title") or "", j.get("fmt"), j.get("quality"))
                if j.get("series"):
                    self.episodes.reserve(j["dir"], j["series"], int(j["num"]))
        except Exception:  # noqa: BLE001
            pass
        self._pump()

    @staticmethod
    def parse(url):
        """Link -> (id, adres dla yt-dlp) albo None. Id z VK zaczyna się od "vk", z CDA od cyfry, reszta np. "dood-kod"."""
        url = html.unescape(url.strip())
        m = re.search(r"cda\.pl/(?:video|[0-9]+x[0-9]+)/([0-9][0-9a-z]*)", url, re.I)
        if m:
            return m.group(1).lower(), "https://www.cda.pl/video/" + m.group(1).lower()
        found = hosty.parse(url)
        if found:  # wielkość liter w kodzie filmu ma znaczenie
            key, code = found[0]["key"], found[1]
            return key + "-" + code, "https://www.youtube.com/watch?v=" + code if key == "yt" else url
        if not re.match(r"https?://(?:[\w-]+\.)?(?:vk\.com|vk\.ru|vkvideo\.ru)/", url, re.I):
            return None
        if re.search(r"/video_ext\.php\?", url, re.I):
            # osadzony player: yt-dlp go nie czyta, więc idę na zwykłą stronę tego samego filmu
            oid, num = re.search(r"[?&]oid=(-?\d+)", url), re.search(r"[?&]id=(\d+)", url)
            vid = "%s_%s" % (oid.group(1), num.group(1)) if oid and num else ""
        else:
            m = re.search(r"[/=](?:video|clip)(-?\d+_\d+)", url, re.I)
            vid = m.group(1) if m else ""
        if not vid:
            return None
        key = re.search(r"[?&]list=((?:ln-)?[0-9a-z]+)", url, re.I)  # klucz do filmu niepublicznego
        return "vk" + vid, "https://vk.com/video" + vid + ("?list=" + key.group(1) if key else "")

    @staticmethod
    def site(vid):
        return "VK" if vid.startswith("vk") else hosty.site(vid) or "CDA"

    @staticmethod
    def _id(vid, fmt, quality):
        """Ten sam film w innym formacie to osobne zadanie."""
        return vid + ("" if (fmt, quality) == ("mp4", "best") else "~%s-%s" % (fmt, quality))

    def _add(self, vid, url, folder, series="", num=0, stream=None, title="", fmt="mp4", quality="best"):
        vid = vid.partition("~")[0]
        fmt, quality = kw.clean(fmt, quality)
        self.jobs.append({"id": self._id(vid, fmt, quality), "vid": vid, "fmt": fmt, "quality": quality, "conv": None, "left": None, "will": 0, "url": url, "dir": folder, "name": "film z %s %s" % (self.site(vid), re.sub(r"^(vk|[a-z][a-z0-9]*-)", "", vid)), "state": "wait",
                          "parts": {}, "speed": 0.0, "proc": None, "stop": False, "series": series, "num": num, "stream": stream, "title": title})
        if series:
            self.jobs[-1]["name"] = "%s odc. %d" % (series, num)
        elif title:
            self.jobs[-1]["name"] = title
        self.jobs[-1]["named"] = bool(series or title)  # False: jeszcze nie wiem, co to za film

    def _save(self):
        try:
            self.path.write_text(json.dumps([{k: j[k] for k in ("id", "url", "dir", "series", "num", "stream", "title", "fmt", "quality")} for j in self.jobs]), encoding="utf-8")
        except OSError:
            pass

    @staticmethod
    def _tmp(job):
        return Path(job["dir"]) / "_pobieranie_cda" / job["id"]

    def add(self, url, folder, series="", skip=(), stream=None, title="", num=0, start=0, fmt="mp4", quality="best"):
        """num: numer odcinka, gdy link naprawia wcześniejszy, nieudany (0 = następny wolny).
        stream: adres filmu złapany w przeglądarce (z rozszerzenia), title: tytuł karty, gdy strona nie poda własnego."""
        found, stream = self.parse(url), hosty.clean_stream(stream)
        if not found and stream:
            found = hosty.other_id(url, stream["url"]), url
        if not found:
            return {"ok": False, "error": "nie znam tej strony z filmami"}
        vid, page = found
        fmt, quality = kw.clean(fmt, quality)
        jid = self._id(vid, fmt, quality)
        if not find_tool("yt-dlp"):
            return {"ok": False, "error": "brakuje yt-dlp — " + self.HELP}
        if not find_tool("ffmpeg"):
            return {"ok": False, "error": "brakuje ffmpeg (łączy obraz z dźwiękiem) — " + self.HELP}
        if not folder:
            folder = os.path.join(QStandardPaths.writableLocation(QStandardPaths.StandardLocation.DownloadLocation), self.site(vid))
        folder = os.path.normpath(folder)
        if not os.path.isabs(folder):
            return {"ok": False, "error": "folder musi być pełną ścieżką: " + folder}
        try:
            os.makedirs(folder, exist_ok=True)
        except OSError as ex:
            return {"ok": False, "error": "nie mogę utworzyć folderu %s (%s)" % (folder, ex.strerror or ex)}
        with self.lock:
            if not any(j["id"] == jid for j in self.jobs):
                if series and num:
                    if self.episodes.present(folder, series, num):
                        return {"ok": False, "error": "%s odc. %d już jest w folderze, więc nic nie zmieniam" % (series, num), "have": True}
                    self.episodes.reserve(folder, series, num)
                else:
                    num = self.episodes.take(folder, series, skip, start=start)[0] if series else 0
                self._add(vid, page, folder, series, num, stream, re.sub(r"\s+", " ", str(title or "")).strip()[:200], fmt, quality)
                if series:
                    self._tmp(self.jobs[-1]).mkdir(parents=True, exist_ok=True)
                self._save()
            job = next(j for j in self.jobs if j["id"] == jid)
            if stream and job["stream"] != stream:
                job["stream"] = stream  # świeższy adres z przeglądarki
                self._save()
            out = {"ok": True, "id": jid, "dir": job["dir"], "name": job["name"] if job["series"] else "", "num": job["num"]}
        self._pump()
        return out

    def _pump(self):
        with self.lock:
            if self.paused or self.closing:
                return
            free = self.MAX - sum(1 for j in self.jobs if j["state"] == "run")
            for j in self.jobs:
                if free <= 0:
                    break
                if j["state"] == "wait":
                    j.update(state="run", stop=False, speed=0.0)
                    free -= 1
                    threading.Thread(target=self._run, args=(j,), daemon=True).start()

    def _load(self, job, via, lines):
        """Jedno podejście yt-dlp -> (kod wyjścia, gotowy plik). via: film czyta przeglądarka, a ja biorę go od niej."""
        path = None
        tmp = self._tmp(job)
        ready = tmp / "pobrane.txt"  # film już ściągnięty, została sama zamiana formatu
        if ready.exists():
            path = Path(ready.read_text(encoding="utf-8"))
            if path.exists():
                return 0, str(path)
        url, extra, out = job["url"], [], "%(title)s [%(id)s].%(ext)s"
        own = job["vid"].partition("-")[0] in hosty.OWN
        known = None if own else hosty.site(job["vid"])
        if own:
            out = "%(title)s.%(ext)s"
            js = find_tool("deno")  # YouTube bez silnika JavaScript oddaje tylko część jakości
            extra = ["--js-runtimes", "deno:" + js if js else "node", "--match-filters", "!is_live"]
            if job["fmt"] in kw.AUDIO:  # tytuł i wykonawca w pliku, bez opisu i adresu
                extra += ["--embed-metadata", "--no-embed-chapters"]
                for tag in ("comment", "description", "synopsis", "purl"):
                    extra += ["--parse-metadata", ":(?P<meta_%s>)" % tag]
        if known:  # strona, której yt-dlp nie zna: adres filmu biorę sam, tuż przed pobraniem
            if not job["named"] and job["vid"].partition("-")[0] in hosty.SLOW:
                job["title"] = hosty.name_of(job["url"])
                if job["title"]:
                    job["name"], job["named"] = job["title"], True
            film = hosty.resolve_via(job["vid"], job["stream"], self.browser) if via else hosty.resolve(job["vid"], job["stream"])
            url = film["url"]
            title = re.sub(r"\.(mp4|mkv|avi|mov|webm|m4v|ts)$", "", film["title"] or job["title"], flags=re.I)
            if title and not job["series"]:
                job["name"], job["named"] = title, True
            # yt-dlp nie widzi tytułu, więc wpisuję go do nazwy pliku sam
            safe = re.sub(r'[<>:"/\\|?*$\x00-\x1f]+', " ", title)  # "$NAZWA" yt-dlp zamieniłby na zmienną systemu
            safe = re.sub(r"\s+", " ", safe).strip(" .~")[:90].strip(" .") or known
            out = "%s [%s].%%(ext)s" % (safe.replace("%", "%%"), job["vid"].partition("-")[2])
            extra = ["--user-agent", film["ua"] or hosty.UA, "-N", "4",  # film w kawałkach: po 4 naraz
                     "--abort-on-unavailable-fragments"]  # brak kawałka = błąd, a nie dziurawy film
            if via:
                extra += ["--socket-timeout", "130"]  # wolny kawałek z Zen to jeszcze nie błąd
            for name, value in (("Referer", film["referer"]), ("Origin", film["origin"])):
                if value:
                    extra += ["--add-headers", name + ":" + value]
        cmd = [find_tool("yt-dlp") or "yt-dlp", "--ignore-config", "--no-playlist", "--no-warnings", "--encoding", "utf-8",
               "--proxy", "",  # zawsze prosto, bez proxy (także systemowego)
               "--ffmpeg-location", find_tool("ffmpeg") or "ffmpeg",
               *kw.request(job["fmt"], job["quality"]),
               "--windows-filenames", "--trim-filenames", "120", "--no-mtime",
               "-P", str(tmp / "gotowe"), "-P", "temp:" + str(tmp),
               "-o", "film.%(ext)s" if job["series"] else out, *extra,
               "--newline", "--progress", "--progress-template",
               "download:MBP|%(info.format_id)s|%(progress.downloaded_bytes|0)s|"
               "%(progress.total_bytes,progress.total_bytes_estimate|0)s|%(progress.speed|0)s",
               "--print", "before_dl:MBT|%(title)s", "--print", "after_move:MBF|%(filepath)s", "--", url]
        proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW,
                                env=dict(os.environ, PYTHONUTF8="1"))
        self._started(job, proc)
        for line in proc.stdout:
            line = line.strip()
            if line.startswith("MBP|"):
                f = line.split("|")
                try:
                    with self.lock:
                        job["parts"][f[1]] = (int(float(f[2])), int(float(f[3])))
                        job["speed"] = float(f[4])
                except (ValueError, IndexError):
                    pass
            elif line.startswith("MBT|"):
                if not job["series"] and not known:
                    job["name"] = line[4:] or job["name"]
                    job["named"] = job["named"] or bool(line[4:])
            elif line.startswith("MBF|"):
                path = line[4:]
            elif line:
                lines.append(line)
                del lines[:-15]
        code = proc.wait()
        if code == 0 and not path:
            if own:
                raise hosty.HostError("transmisja na żywo jeszcze trwa")
            code = 1
        if code == 0 and not job["stop"]:
            ready.write_text(path, encoding="utf-8")
        return code, path

    def _started(self, job, proc):
        with self.lock:
            job["proc"] = proc
            late = job["stop"]
        if late:  # pauza albo reset w chwili startu
            self._kill(proc)

    def _convert(self, job, path):
        """Pobrany plik -> wybrany format. Zwraca ścieżkę, a None, gdy ktoś w tym czasie wcisnął pauzę."""
        src, ffmpeg = Path(path), find_tool("ffmpeg") or "ffmpeg"
        try:
            video, audio, rate, length = kw.probe(src, find_tool("ffprobe") or "ffprobe")
            args = kw.plan(src.suffix[1:].lower(), job["fmt"], job["quality"], video, audio, rate)
            if args is None:
                return str(src)
            out = self._tmp(job) / "zamiana" / (src.stem + "." + job["fmt"])
            out.parent.mkdir(parents=True, exist_ok=True)
            job["speed"], job["conv"], job["left"], job["will"] = 0.0, 0, None, 0
            code = kw.convert(src, out, args, ffmpeg, length, lambda p: self._started(job, p), lambda n, left, will: job.update(conv=n, left=left, will=will))
            if job["stop"]:
                return None
            if code:
                raise kw.ConvertError("ffmpeg zakończył się błędem")
            return str(out)
        except kw.ConvertError as ex:
            kept = self._deliver(job, src)  # nie wyrzucam tego, co już się pobrało
            raise hosty.HostError("nie udało się zamienić na %s (%s) — zostawiam oryginał: %s" % (job["fmt"], ex, kept)) from ex
        finally:
            job["conv"] = None

    def _deliver(self, job, src):
        """Gotowy plik z folderu roboczego na swoje miejsce; niczego nie nadpisuje."""
        src = Path(src)
        if job["series"]:
            return self._episode(job, src)
        n, dst = 1, Path(job["dir"]) / src.name
        while dst.exists():
            n += 1
            dst = Path(job["dir"]) / ("%s (%d)%s" % (src.stem, n, src.suffix))
        os.rename(src, dst)
        return str(dst)

    def _already(self, job):
        """Film w zwykłej postaci (mp4, najwyższa jakość), który leży już w folderze, a jego nazwa ma kod filmu."""
        if job["series"] or job["id"] != job["vid"] or job["vid"].partition("-")[0] in hosty.OWN:
            return None
        code = job["vid"].partition("-")[2] if hosty.site(job["vid"]) else re.sub("^vk", "", job["vid"])
        end = " [%s].mp4" % code
        return next((os.path.join(job["dir"], n) for n in Episodes.names(job["dir"]) if n.endswith(end)), None)

    def _run(self, job):
        lines, path, reason = [], None, ""
        code = 1
        via = job["vid"].partition("-")[0] in hosty.VIA
        try:
            have = self._already(job)
            code, path = (0, have) if have else self._load(job, via, lines)
            if code and not via and job["stream"] and not job["stop"] and self.browser and self.browser.on() \
                    and re.search(r"HTTP Error (401|403)", "\n".join(lines)):
                # adres działa w przeglądarce, a mnie serwer nie wpuszcza: niech pobierze Zen
                lines.clear()
                via = True
                code, path = self._load(job, True, lines)
            if code == 0 and not have and not job["stop"]:
                path = self._convert(job, path)
                if path:
                    path = self._deliver(job, path)
        except hosty.HostError as ex:
            code, reason = 1, str(ex)
        except Exception as ex:  # noqa: BLE001
            code = 1
            lines.append("ERROR: %s" % ex)
        with self.lock:
            job["proc"] = None
            job["speed"] = 0.0
            if job["stop"]:       # pauza: zostaje w kolejce, .part czeka na wznowienie
                job["state"] = "wait"
            else:
                if job in self.jobs:
                    self.jobs.remove(job)
                    self.seq += 1
                    ok = code == 0
                    error = "" if ok else reason or self.why("\n".join(lines), self.site(job["vid"]), bool(job["stream"]) and job["vid"].partition("-")[0] not in hosty.OWN, via)
                    self.done += ok
                    if job["series"]:
                        self.episodes.release(job["dir"], job["series"], job["num"])
                    self.finished = (self.finished + [{
                        "seq": self.seq, "id": job["id"], "url": job["url"], "name": job["name"], "conv": job["fmt"], "named": job["named"], "ok": ok,
                        "path": path or "", "size": os.path.getsize(path) if path and os.path.exists(path) else 0, "error": error, "retry": self.again(error),
                        "site": self.site(job["vid"])}])[-60:]
                self._save()
        if not job["stop"]:
            self._clean(job)
        self._pump()

    def _episode(self, job, src):
        """Gotowy film z folderu roboczego -> "Seria odc. N"; niczego nie nadpisuje."""
        num = job["num"]
        while self.episodes.taken(job["dir"], job["series"], num):
            num = self.episodes.take(job["dir"], job["series"])[0]
        job["name"] = "%s odc. %d" % (job["series"], num)
        dst = Path(job["dir"]) / (job["name"] + src.suffix)
        os.rename(src, dst)
        return str(dst)

    @staticmethod
    def playlist(url):
        """Playlista z YouTube -> linki do filmów, po kolei."""
        m = re.match(r"https?://(?:(?:www|m|music)\.)?youtube\.com/(?:playlist|embed/videoseries)/?\?(?:\S*&)?list=([\w-]+)", url, re.I)
        if not m:
            return {"ok": False, "error": "to nie jest playlista z YouTube"}
        cmd = [find_tool("yt-dlp") or "yt-dlp", "--ignore-config", "--no-warnings", "--encoding", "utf-8", "--proxy", "", "--flat-playlist",
               "--playlist-end", "1000", "--print", "MBL|%(id)s", "--", "https://www.youtube.com/playlist?list=" + m.group(1)]
        try:
            r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120, creationflags=NO_WINDOW)
        except (OSError, subprocess.SubprocessError):
            return {"ok": False, "error": "nie udało się odczytać playlisty"}
        ids = [x[4:] for x in r.stdout.splitlines() if re.fullmatch(r"MBL\|[\w-]{11}", x)]
        return {"ok": bool(ids), "urls": ["https://www.youtube.com/watch?v=" + i for i in ids], "error": "" if ids else "playlista jest pusta, prywatna albo już jej nie ma"}

    @staticmethod
    def again(error):
        """Co dalej z nieudanym: "zen" – spróbuję sam, gdy Zen działa; "soon" – sam, za chwilę; "play" – film trzeba
        puścić w Zen; "" – ponawianie nic nie da (np. film skasowany)."""
        for rx, what in ((r"włącz przeglądarkę|przez przeglądarkę przerwane", "zen"), (r"problem z połączeniem|chwilowy kłopot|odświeżam yt-dlp", "soon"),
                         (re.escape(hosty.IN_ZEN), "play")):
            if re.search(rx, error):
                return what
        return ""

    @staticmethod
    def why(text, site="CDA", caught=False, via=False):
        if via and re.search(r"HTTP Error (502|503)|fragment \d+ not found", text):
            return "pobieranie przez przeglądarkę przerwane — zostaw ją włączoną"
        if caught and re.search(r"HTTP Error (401|403|404|410)", text):
            return "adres z przeglądarki już wygasł — " + hosty.IN_ZEN
        if site == hosty.OTHER:  # bez nazwy strony
            for rx, msg in ((r"HTTP Error (404|410)|said:.*(removed|disabled|deleted|no longer|not available|unavailable)", "filmu już nie ma na tej stronie"),
                            (r"said:.*private", "film jest prywatny"),
                            (r"said:.*(premium|purchase|paid)", "film jest płatny"),
                            (r"HTTP Error (429|5\d\d)", "strona ma chwilowy kłopot z serwerem"),
                            (r"HTTP Error 403", "strona odmówiła dostępu do filmu"),
                            (r"getaddrinfo|timed out|Connection|Unable to connect", "problem z połączeniem ze stroną")):
                if re.search(rx, text, re.I):
                    return msg
        for rx, msg in ((r"premium" if site == "CDA" else r"(?!)", "film tylko dla CDA Premium"),
                        (r"\[vk\].*(Access (denied|restricted)|private|registered users|log in|No video formats)",
                         "film z VK jest prywatny, ukryty albo tylko dla zalogowanych"),
                        (r"\[vk\].*(removed|deleted|not available)", "filmu już nie ma na VK"),
                        (r"\[youtube\].*not a bot", "YouTube chce potwierdzenia, że to nie bot — spróbuj później"),
                        (r"\[youtube\].*confirm your age", "film tylko dla zalogowanych (ograniczenie wieku)"),
                        (r"\[youtube\].*(members.only|join this channel)", "film tylko dla wspierających kanał"),
                        (r"\[youtube\].*(private video|video is private)", "film jest prywatny"),
                        (r"\[youtube\].*(live event will begin|premieres in)", "film jeszcze nie miał premiery"),
                        (r"\[youtube\].*(unavailable|removed|terminated|no longer available)", "filmu już nie ma na YouTube"),
                        (r"HTTP Error (404|410)", "filmu już nie ma na " + site),
                        (r"HTTP Error (429|5\d\d)", site + " ma chwilowy kłopot z serwerem"),
                        (r"\bDRM\b", "film jest zabezpieczony (DRM), nie da się go pobrać"),
                        (r"geo.?restrict|not available (from|in) your", "film niedostępny w Twoim kraju"),
                        (r"No space left|not enough space", "brak miejsca na dysku"),
                        (r"HTTP Error 403", site + " odmówiło dostępu do filmu"),
                        (r"getaddrinfo|timed out|Connection|Unable to connect", "problem z połączeniem z " + site),
                        (r"Unable to extract|No video formats|Unsupported URL",
                         site + " coś zmieniło — zaktualizuj yt-dlp:  winget upgrade yt-dlp.yt-dlp")):
            if re.search(rx, text, re.I):
                if "winget upgrade" in msg and (TOOLS / "yt-dlp.exe").exists():
                    update_ytdlp()
                    return site + " coś zmieniło — odświeżam yt-dlp"
                return msg
        err = [ln for ln in text.splitlines() if ln.startswith("ERROR")]
        if err and site == hosty.OTHER:
            err[-1] = re.sub(r"^ERROR:\s*(?:\[[^\]]+\]\s*)?(?:[\w-]+:\s+)?(?:\w+ said:\s*)?", "", err[-1])
        return re.sub(r"^ERROR:\s*", "", err[-1])[:200] if err else "yt-dlp zakończył się błędem"

    def _clean(self, job):
        tmp = self._tmp(job)
        shutil.rmtree(tmp, ignore_errors=True)
        try:
            tmp.parent.rmdir()  # tylko gdy pusty
        except OSError:
            pass

    @staticmethod
    def _kill(proc):
        """yt-dlp.exe odpala drugi proces i ffmpeg, więc zamykam całe drzewo."""
        if proc is None or proc.poll() is not None:
            return
        if sys.platform == "win32":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, creationflags=NO_WINDOW)
        else:
            proc.kill()

    def _halt(self):
        with self.lock:
            procs = []
            for j in self.jobs:
                if j["state"] == "run":
                    j["stop"] = True
                    procs.append(j["proc"])
        for p in procs:
            self._kill(p)

    def pause(self, on):
        self.paused = bool(on)
        if on:
            self._halt()
        else:
            self._pump()
        return {"ok": True, "paused": self.paused}

    def reset(self):
        self.paused = True   # nic nowego nie rusza, dopóki sprzątam
        self._halt()
        end = time.time() + 6
        while time.time() < end and any(j["state"] == "run" for j in self.jobs):
            time.sleep(0.1)
        with self.lock:
            old, self.jobs = self.jobs, []
            for j in old:
                if j["series"]:
                    self.episodes.release(j["dir"], j["series"], j["num"])
            self.done = 0
            self._save()
        for j in old:
            self._clean(j)
        self.paused = False
        return {"ok": True, "removed": len(old)}

    def close(self):
        """Wyjście z aplikacji: kolejka jest zapisana, dokończy się przy następnym starcie."""
        self.closing = True
        self._halt()

    def active(self):
        """Co się teraz naprawdę pobiera, dla wolno.py: bez czekających, zamiany formatu i łączenia gotowych części."""
        out = []
        with self.lock:
            for j in self.jobs:
                parts = list(j["parts"].values())
                done, size = sum(p[0] for p in parts), sum(p[1] for p in parts)
                if j["state"] == "run" and not self.paused and j["conv"] is None and done and not 0 < size <= done:
                    out.append({"id": "cda" + j["id"], "done": done})
        return out

    def state(self):
        with self.lock:
            items = []
            for j in self.jobs:
                got = sum(p[0] for p in j["parts"].values())
                size = sum(p[1] for p in j["parts"].values())
                items.append({"id": "cda" + j["id"], "name": j["name"], "named": j["named"], "done": got, "size": size, "speed": j["speed"], "site": self.site(j["vid"]), "conv": j["conv"], "left": j["left"], "will": j["will"], "fmt": j["fmt"], "slow": self.slow_why("cda" + j["id"]),
                              "state": "pause" if self.paused else j["state"]})
            return {"items": items, "finished": list(self.finished), "done": self.done, "paused": self.paused}


class LinkServer:
    """Odbiór linków z rozszerzenia do Zen. Słucha tylko na 127.0.0.1.

    Zwykła strona internetowa tu nie trafi: nagłówka X-MegaBypass przeglądarka nie pozwoli jej wysłać bez zgody
    serwera (a tej nie ma), a do tego sprawdzam, skąd przyszło zapytanie."""

    def __init__(self, backend, settings):
        self.lock = threading.Lock()
        self.waiting = []   # panel zabiera je sam, także te, które przyszły, zanim wstał
        self.backend = backend
        self.settings = settings
        self.http = None
        self.news = threading.Condition(self.lock)
        self.jobs = []      # adresy, które ma otworzyć Zen
        self.asked = {}     # numer -> [zdarzenie, odpowiedź]
        self.number = 0
        self.seen = 0.0     # kiedy rozszerzenie ostatnio pytało o pracę
        self.browsers = {}  # nazwa przeglądarki -> [kiedy ostatnio, wersja rozszerzenia]
        self.key = secrets.token_hex(16)  # bez niego adres /film/ nie działa
        outer = self

        class Handler(BaseHTTPRequestHandler):
            timeout = 10

            def log_message(self, *_a):
                pass

            def reply(self, code, data):
                body = json.dumps(data, ensure_ascii=False).encode("utf-8")
                self.send_response(code)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def allowed(self):
                return (self.headers.get("X-MegaBypass") == "1"
                        and self.headers.get("Host") == "127.0.0.1:%d" % LINK_PORT
                        and re.match(r"(?:(?:moz|chrome)-extension://.*|null)?$", self.headers.get("Origin") or ""))

            def browser(self):
                """Która przeglądarka pyta i jaką ma wersję rozszerzenia ("" = starsza niż 1.4.0, jeszcze się nie przedstawia)."""
                name, ua = self.headers.get("X-Browser") or "", self.headers.get("User-Agent") or ""
                if not re.fullmatch(r"[A-Za-z][A-Za-z .-]{1,19}", name):
                    name = next((n for k, n in (("Edg/", "Edge"), ("OPR/", "Opera"), ("Vivaldi", "Vivaldi"), ("Chrome/", "Chrome"), ("Firefox/", "Firefox / Zen")) if k in ua), "?")
                ver = self.headers.get("X-Version") or ""
                return name, ver if re.fullmatch(r"\d+(\.\d+){1,3}", ver) else ""

            def film(self):
                """yt-dlp czyta stąd film, który kawałek po kawałku pobiera Zen."""
                try:
                    code = self.path.rsplit("/", 1)[1].split(".")[0]
                    url = base64.urlsafe_b64decode(code + "=" * (-len(code) % 4)).decode("utf-8")
                    status, real, kind, body = outer.fetch(url, self.headers.get("Range") or "")
                    if body[:7] == b"#EXTM3U":
                        body, kind = outer.rewrite(body.decode("utf-8", "replace"), real).encode("utf-8"), "application/vnd.apple.mpegurl"
                except (OSError, ValueError, hosty.HostError):
                    status, kind, body = 503, "", b""
                self.send_response(status or 502)
                self.send_header("Content-Type", kind if re.match(r"[\w./+; =-]+$", kind) else "application/octet-stream")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                if self.command != "HEAD":
                    self.wfile.write(body)

            def do_HEAD(self):  # noqa: N802
                self.do_GET()

            def do_GET(self):  # noqa: N802
                if self.path.startswith("/film/%s/" % outer.key) and self.headers.get("Host") == "127.0.0.1:%d" % LINK_PORT:
                    return self.film()
                if self.allowed() and self.path == "/work":
                    who = self.browser()
                    outer.met(*who)
                    out = outer.give()
                    outer.met(*who)
                    return self.reply(200, {"work": out})
                if not self.allowed() or self.path != "/ping":
                    return self.reply(403, {"ok": False})
                return self.reply(200, {"ok": True, "app": APP_NAME})

            def do_POST(self):  # noqa: N802
                try:
                    size = int(self.headers.get("Content-Length") or 0)
                    if self.allowed() and self.path.startswith("/work/") and 0 <= size <= 200_000_000:
                        outer.done(int(self.path[6:]), (int(self.headers.get("X-Status") or 0), unquote(self.headers.get("X-Url") or ""),
                                                        unquote(self.headers.get("X-Type") or ""), self.rfile.read(size)))
                        return self.reply(200, {"ok": True})
                    if not self.allowed() or self.path != "/add" or not 0 < size <= 500_000:
                        return self.reply(403, {"ok": False})
                    items = json.loads(self.rfile.read(size).decode("utf-8"))["items"]
                    return self.reply(200, outer.push(items))
                except (ValueError, KeyError, TypeError, AttributeError):
                    return self.reply(400, {"ok": False, "error": "nie rozumiem tego, co przyszło z rozszerzenia"})

        class Server(ThreadingHTTPServer):
            allow_reuse_address = False  # w Windows pozwoliłoby dwóm programom zająć ten sam port
            daemon_threads = True

            def handle_error(self, *_a):
                pass  # druga strona się rozłączyła (pauza, reset, zamknięty Zen)

        try:
            self.http = Server(("127.0.0.1", LINK_PORT), Handler)
        except OSError:
            backend.emit_event("log", {"type": "warn", "text": "rozszerzenie nie zadziała: port %d jest zajęty" % LINK_PORT})
            return
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def push(self, items):
        s = self.settings.values
        if s.get("anime") and not str(s.get("animeName") or "").strip():
            return {"ok": False, "error": "wpisz najpierw w MegaBypass nazwę serii"}
        out = []
        for it in items[:100]:
            url = str(it.get("url") or "").strip()
            stream = hosty.clean_stream(it.get("stream")) if it.get("stream") else None
            if re.match(r"https?://[^\s\x00-\x1f]+$", url) and len(url) < 4000:
                out.append({"url": url, "stream": stream, "title": str(it.get("title") or "")[:200],
                            "page": str(it.get("page") or "")[:1000], "single": it.get("single") is True})
        if not out:
            return {"ok": False, "error": "nie było w tym żadnego linku"}
        with self.lock:
            self.waiting += out
        self.backend.emit_event("browser", {})
        return {"ok": True, "count": len(out)}

    # ---- czy rozszerzenie jest w przeglądarce
    def met(self, name, version):
        with self.lock:
            self.browsers[name] = [time.time(), version]

    @staticmethod
    def newest():
        """Wersja rozszerzenia, która leży obok programu."""
        try:
            return json.loads((ROOT / "extensions" / "chrome-edge-brave-opera" / "manifest.json").read_text(encoding="utf-8"))["version"]
        except (OSError, ValueError, KeyError):
            return ""

    def extension(self):
        with self.lock:
            now = [(n, v) for n, (seen, v) in sorted(self.browsers.items()) if time.time() - seen < 30]
        if not now:
            return {"on": False, "list": [], "newest": ""}
        new = self.newest()
        num = lambda v: tuple(int(x) for x in v.split(".")) if v else (0,)
        return {"on": True, "newest": new, "list": [{"name": n, "version": v, "old": bool(new) and num(v) < num(new)} for n, v in now]}

    # ---- pobieranie przez przeglądarkę
    def on(self):
        """Czy rozszerzenie (w wersji, która to umie) teraz działa. Pyta o pracę bez przerwy, najdalej co 20 s."""
        return time.time() - self.seen < 30

    def wait_on(self, secs=25):
        end = time.time() + secs  # zaraz po starcie aplikacji Zen odzywa się dopiero po chwili
        while not self.on() and time.time() < end and self.http:
            time.sleep(0.3)
        return self.on()

    def give(self):
        with self.news:
            self.seen = time.time()
            if not self.jobs:
                self.news.wait(20)
            self.seen = time.time()
            out, self.jobs = self.jobs, []
        return out

    def fetch(self, url, span="", timeout=120):
        """Otwiera adres w Zen -> (status, adres po przekierowaniach, typ, treść)."""
        if not self.on():
            raise hosty.HostError("przeglądarka nie odpowiada")
        box = [threading.Event(), None]
        with self.news:
            self.number += 1
            num = self.number
            self.asked[num] = box
            self.jobs.append({"id": num, "url": url, "range": span})
            self.news.notify_all()
        box[0].wait(timeout)
        with self.news:
            self.asked.pop(num, None)
            self.jobs = [j for j in self.jobs if j["id"] != num]
        if box[1] is None:
            raise OSError("przeglądarka nie odpowiedziała na czas")
        return box[1]

    def done(self, num, answer):
        with self.lock:
            box = self.asked.get(num)
        if box:
            box[1] = answer
            box[0].set()

    def page(self, url, _referer="", _data=None, _head=None):
        """To samo co hosty._get, tylko przez Zen."""
        status, real, _kind, body = self.fetch(url)
        if status != 200:
            raise urllib.error.HTTPError(url, status, "przez Zen", None, None)
        return real or url, body.decode("utf-8", "replace")

    def local(self, url):
        return "http://127.0.0.1:%d/film/%s/%s.m3u8" % (LINK_PORT, self.key, base64.urlsafe_b64encode(url.encode("utf-8")).decode().rstrip("="))

    def rewrite(self, text, base):
        """Lista m3u8: każdy adres (jakości, kawałki, klucze) prowadzi z powrotem przez Zen."""
        def one(line):
            s = line.strip()
            if not s:
                return line
            if s.startswith("#"):
                return re.sub(r'URI="([^"]+)"', lambda m: 'URI="%s"' % self.local(urljoin(base, m.group(1))), line)
            return self.local(urljoin(base, s))
        return "\n".join(one(ln) for ln in text.splitlines()) + "\n"

    def take(self):
        with self.lock:
            out, self.waiting = self.waiting, []
        return out

    def close(self):
        if self.http:
            self.http.shutdown()
            self.http.server_close()
            self.http = None


def shell_thumbnail(path, out, size=260):
    """Miniatura z systemu Windows (ta sama, którą pokazuje Eksplorator) -> plik JPG. True, gdy się udało."""
    if sys.platform != "win32":
        return False
    try:
        import ctypes
        from ctypes import wintypes

        class GUID(ctypes.Structure):
            _fields_ = [("d1", wintypes.DWORD), ("d2", wintypes.WORD), ("d3", wintypes.WORD), ("d4", ctypes.c_ubyte * 8)]

        class SIZE(ctypes.Structure):
            _fields_ = [("cx", ctypes.c_long), ("cy", ctypes.c_long)]

        class BITMAP(ctypes.Structure):
            _fields_ = [("bmType", ctypes.c_long), ("bmWidth", ctypes.c_long), ("bmHeight", ctypes.c_long),
                        ("bmWidthBytes", ctypes.c_long), ("bmPlanes", wintypes.WORD),
                        ("bmBitsPixel", wintypes.WORD), ("bmBits", ctypes.c_void_p)]

        class BITMAPINFOHEADER(ctypes.Structure):
            _fields_ = [("biSize", wintypes.DWORD), ("biWidth", ctypes.c_long), ("biHeight", ctypes.c_long),
                        ("biPlanes", wintypes.WORD), ("biBitCount", wintypes.WORD), ("biCompression", wintypes.DWORD),
                        ("biSizeImage", wintypes.DWORD), ("biXPelsPerMeter", ctypes.c_long),
                        ("biYPelsPerMeter", ctypes.c_long), ("biClrUsed", wintypes.DWORD),
                        ("biClrImportant", wintypes.DWORD)]

        shell32, gdi32, user32, ole32 = ctypes.windll.shell32, ctypes.windll.gdi32, ctypes.windll.user32, ctypes.windll.ole32
        ole32.CoInitialize(None)
        # IShellItemImageFactory {bcc18b79-ba16-442f-80c4-8a59c30c463b}
        iid = GUID(0xBCC18B79, 0xBA16, 0x442F, (ctypes.c_ubyte * 8)(0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B))
        factory = ctypes.c_void_p()
        create = shell32.SHCreateItemFromParsingName
        create.argtypes = [wintypes.LPCWSTR, ctypes.c_void_p, ctypes.POINTER(GUID), ctypes.POINTER(ctypes.c_void_p)]
        create.restype = ctypes.c_long
        if create(os.path.normpath(path), None, ctypes.byref(iid), ctypes.byref(factory)) != 0 or not factory.value:
            return False
        vtbl = ctypes.cast(ctypes.cast(factory, ctypes.POINTER(ctypes.c_void_p))[0], ctypes.POINTER(ctypes.c_void_p))
        release = ctypes.WINFUNCTYPE(ctypes.c_ulong, ctypes.c_void_p)(vtbl[2])
        get_image = ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, SIZE, ctypes.c_int,
                                       ctypes.POINTER(wintypes.HBITMAP))(vtbl[3])
        hbmp = wintypes.HBITMAP()
        hr = get_image(factory, SIZE(size, size), 0x1 | 0x8, ctypes.byref(hbmp))  # większy rozmiar OK | tylko miniatura
        release(factory)
        if hr != 0 or not hbmp.value:
            return False
        try:
            bm = BITMAP()
            gdi32.GetObjectW.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p]
            if not gdi32.GetObjectW(hbmp, ctypes.sizeof(bm), ctypes.byref(bm)) or bm.bmWidth <= 0 or bm.bmHeight <= 0:
                return False
            w, h = bm.bmWidth, bm.bmHeight
            hdr = BITMAPINFOHEADER()
            hdr.biSize = ctypes.sizeof(BITMAPINFOHEADER)
            hdr.biWidth, hdr.biHeight, hdr.biPlanes, hdr.biBitCount = w, -h, 1, 32  # ujemna wysokość = od góry
            buf = ctypes.create_string_buffer(w * h * 4)
            user32.GetDC.restype = wintypes.HDC
            hdc = user32.GetDC(None)
            gdi32.GetDIBits.argtypes = [wintypes.HDC, wintypes.HBITMAP, wintypes.UINT, wintypes.UINT,
                                        ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT]
            rows = gdi32.GetDIBits(hdc, hbmp, 0, h, buf, ctypes.byref(hdr), 0)
            user32.ReleaseDC(None, hdc)
            if rows != h:
                return False
            from PySide6.QtGui import QImage
            img = QImage(buf.raw, w, h, w * 4, QImage.Format.Format_RGB32).copy()
            return (not img.isNull()) and img.save(str(out), "JPG", 82)
        finally:
            gdi32.DeleteObject.argtypes = [wintypes.HANDLE]
            gdi32.DeleteObject(hbmp)
    except Exception:  # noqa: BLE001
        return False


class Thumbs(QObject):
    """Miniatury: najpierw systemowa z Windows (dla gotowych plików), potem pierwsza klatka filmu."""
    _fromShell = Signal(int, str, str)  # numer pytania, plik, adres gotowej miniatury

    def __init__(self, backend):
        super().__init__()
        self.backend = backend
        self._fromShell.connect(self._after_shell)
        self.shell = concurrent.futures.ThreadPoolExecutor(1)  # Windows potrafi liczyć miniaturę długo, a okno w tym czasie by stało
        self.queue = []
        self.busy = False
        self.cache = {}
        self.count = 0
        self.current = None
        self.dir = data_dir() / "miniatury"
        shutil.rmtree(self.dir, ignore_errors=True)  # stare miniatury nie zostają na dysku
        self.dir.mkdir(parents=True, exist_ok=True)

    def cleanup(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def _out(self):
        self.count += 1
        if self.count % 200 == 0:  # nie zbieram w nieskończoność
            for old in sorted(self.dir.glob("*.jpg"), key=lambda f: f.stat().st_mtime)[:-40]:
                try:
                    old.unlink()
                except OSError:
                    pass
        return self.dir / ("%d.jpg" % self.count)

    def request(self, rid, path):
        if path in self.cache:
            return self._reply(rid, self.cache[path])
        if not path or not os.path.isfile(path):
            return self._reply(rid, None)
        partial = path.lower().endswith(".mctemp")
        if partial:
            return self._frame(rid, path)
        out = self._out()

        def work():
            try:
                url = QUrl.fromLocalFile(str(out)).toString() if shell_thumbnail(path, out) or self._picture(path, out) else ""
            except Exception:  # noqa: BLE001
                url = ""
            try:
                self._fromShell.emit(rid, path, url)
            except RuntimeError:  # program właśnie się zamyka
                pass
        self.shell.submit(work)
        return None

    @staticmethod
    def _picture(path, out):
        """Zdjęcie w formacie, którego nie pokaże przeglądarka w panelu."""
        try:
            from PySide6.QtGui import QImageReader
            reader = QImageReader(path)
            reader.setAutoTransform(True)
            if reader.canRead():
                img = reader.read()
                return not img.isNull() and img.scaledToWidth(260, Qt.TransformationMode.SmoothTransformation).save(str(out), "JPG", 82)
        except Exception:  # noqa: BLE001
            pass
        return False

    def _after_shell(self, rid, path, url):
        if url:
            self.cache[path] = url
            return self._reply(rid, url)
        return self._frame(rid, path)

    def _frame(self, rid, path):
        if len(self.queue) >= 6:
            return self._reply(rid, None)
        self.queue.append((rid, path))
        self._next()

    def _reply(self, rid, url):
        self.backend.reply.emit(rid, json.dumps({"url": url}))

    def _next(self):
        if self.busy or not self.queue:
            return
        rid, path = self.queue.pop(0)
        try:
            from PySide6.QtMultimedia import QMediaPlayer, QVideoSink
        except Exception:  # noqa: BLE001
            return self._reply(rid, None)
        self.busy = True
        player = QMediaPlayer(self)
        sink = QVideoSink(self)
        player.setVideoSink(sink)
        state = {"done": False}

        def finish(url):
            if state["done"]:
                return
            state["done"] = True
            try:
                player.stop()
            except Exception:  # noqa: BLE001
                pass
            player.deleteLater()
            sink.deleteLater()
            if url and not path.lower().endswith(".mctemp"):
                self.cache[path] = url
            self.busy = False
            self.current = None
            self._reply(rid, url)
            QTimer.singleShot(0, self._next)

        def on_frame(frame):
            if state["done"] or not frame.isValid():
                return
            img = frame.toImage()
            if img.isNull():
                return
            out = self._out()
            img.scaledToWidth(260, Qt.TransformationMode.SmoothTransformation).save(str(out), "JPG", 82)
            finish(QUrl.fromLocalFile(str(out)).toString())

        sink.videoFrameChanged.connect(on_frame)
        player.errorOccurred.connect(lambda *_a: finish(None))
        QTimer.singleShot(3000, lambda: finish(None))
        self.current = (player, sink)
        player.setSource(QUrl.fromLocalFile(path))
        player.play()


class BypassPage(QWebEnginePage):
    """Strona robocza (bypass.city / pasty). Linku mega nie otwieramy – tylko go łapiemy."""
    megaFound = Signal(str)

    def acceptNavigationRequest(self, url, nav_type, is_main_frame):  # noqa: N802
        s = url.toString()
        if is_main_frame and MEGA_RE.match(s):
            self.megaFound.emit(s)
            return False
        return True

    def createWindow(self, _type):  # noqa: N802 – wyskakujące okna (reklamy) są blokowane
        return None

    def javaScriptConsoleMessage(self, *_args):  # noqa: N802
        pass


class Backend(QObject):
    reply = Signal(int, str)
    event = Signal(str)
    updated = Signal()
    _threadDone = Signal(int, str)

    def __init__(self, win):
        super().__init__()
        self.win = win
        self._threadDone.connect(self.reply)

    def emit_event(self, kind, data=None):
        self.event.emit(json.dumps({"kind": kind, "data": data or {}}, ensure_ascii=False))

    @Slot(int, str, str)
    def call(self, rid, method, args_json):
        try:
            args = json.loads(args_json or "{}")
        except Exception:  # noqa: BLE001
            args = {}
        fn = getattr(self, "m_" + method, None)
        if fn is None:
            return self.reply.emit(rid, json.dumps({"__error": "nieznana metoda " + method}))
        try:
            out = fn(rid, args)
        except Exception as ex:  # noqa: BLE001
            out = {"__error": str(ex)}
        if out is not Ellipsis:  # Ellipsis = odpowiedź przyjdzie później
            self.reply.emit(rid, json.dumps(out, ensure_ascii=False))

    def _later(self, rid, work):
        def run():
            try:
                out = work()
            except Exception as ex:  # noqa: BLE001
                out = {"__error": str(ex)}
            self._threadDone.emit(rid, json.dumps(out, ensure_ascii=False))
        threading.Thread(target=run, daemon=True).start()
        return Ellipsis

    # --- metody wołane z panelu -------------------------------------------
    def m_settingsGet(self, _rid, a):
        out = dict(a.get("defaults") or {})
        out.update(self.win.settings.values)
        out["hiddenStart"] = self.win.start_hidden
        out["updatedFrom"] = getattr(self.win, "updated_from", "")
        out["version"] = VERSION
        return out

    def m_settingsSet(self, _rid, a):
        before = dict(self.win.settings.values)
        vals = dict(a.get("values") or {})
        for k in ("hiddenStart", "updatedFrom", "version", "lastVersion"):
            vals.pop(k, None)
        self.win.settings.update(vals)
        now = self.win.settings.values
        self.win.mega.proxy_ok = bool(now.get("smartproxy"))
        if bool(before.get("autostart")) != bool(now.get("autostart")):
            try:
                set_autostart(bool(now.get("autostart")))
            except Exception as ex:  # noqa: BLE001
                self.emit_event("log", {"type": "err", "text": "autostart: %s" % ex})
        return {"ok": True}

    def m_update(self, _rid, a):
        do, up = a.get("do"), self.win.updater
        if do == "check":
            up.check(download=bool(self.win.settings.values.get("update", True)))
        elif do == "install":
            self.win.want_update = True  # sam kliknął: pobierz, jeśli trzeba, i zainstaluj
            if up.state()["state"] == "ready":
                QTimer.singleShot(0, self.win.update_now)
            elif not up.can_install:
                QDesktopServices.openUrl(QUrl("https://github.com/%s/releases/latest" % aktualizacje.REPO))
            else:
                up.check(download=True)
        return up.state()

    def m_lang(self, _rid, a):
        out = tr.choose(a.get("code"))
        self.win.retitle()
        return out

    def m_bridge(self, rid, a):
        return self._later(rid, lambda: self.win.mega.request(a.get("path", "/ping"), a.get("method", "GET"), a.get("body", "")))

    def m_proxyTester(self, _rid, _a):
        return start_proxy_tester()

    def m_cdaAdd(self, rid, a):
        return self._later(rid, lambda: self.win.cda.add(a.get("url", ""), a.get("dir", ""),
                                                          a.get("series", ""), a.get("skip") or (),
                                                          a.get("stream"), a.get("title") or "", int(a.get("num") or 0),
                                                          int(a.get("start") or 0), a.get("fmt"), a.get("quality")))

    def m_ytList(self, rid, a):
        return self._later(rid, lambda: self.win.cda.playlist(str(a.get("url") or "")))

    def m_browserTake(self, _rid, _a):
        return self.win.links.take()

    def m_episodes(self, _rid, a):
        return self.win.cda.episodes.take(a["dir"], a["series"], a.get("skip") or (), int(a.get("count", 1)),
                                          bool(a.get("peek")), int(a.get("start") or 0))

    def m_gaps(self, _rid, a):
        return self.win.cda.episodes.gaps(a["dir"], a["series"], int(a.get("start") or 0), a.get("skip") or ())

    def m_filmHint(self, rid, a):
        """Tytuł filmu (z Zen albo odczytany ze strony) i numer odcinka, na który wskazuje."""
        def work():
            nums = [int(n) for n in a.get("nums") or ()]
            title = str(a.get("title") or "")
            num = Episodes.hint(title, a["series"], nums) if title else 0
            if not num and a.get("url"):
                name = hosty.name_of(a["url"])
                num = Episodes.hint(name, a["series"], nums) if name else 0
                title = name if num or not title else title
            return {"title": title, "num": num}
        return self._later(rid, work)

    def m_notify(self, _rid, a):
        if not self.win.isActiveWindow():  # dymek przy zegarze, bez wyskakiwania z oknem na wierzch
            self.win.tray.showMessage(APP_NAME, str(a.get("text") or "")[:200], QSystemTrayIcon.MessageIcon.Information, 6000)
        return {"ok": True}

    def m_cdaState(self, _rid, _a):
        return dict(self.win.cda.state(), zen=self.win.links.on(), ext=self.win.links.extension())

    def m_news(self, _rid, _a):
        """Listy zmian do okna „Co nowego”."""
        out = {}
        for code, name in (("en", "CHANGELOG.md"), ("pl", "CHANGELOG.pl.md")):
            try:
                out[code] = (BASE / name).read_text(encoding="utf-8")
            except OSError:
                out[code] = ""
        return out

    def m_cdaPause(self, rid, a):
        return self._later(rid, lambda: self.win.cda.pause(bool(a.get("on"))))

    def m_cdaReset(self, rid, _a):
        return self._later(rid, self.win.cda.reset)

    def m_proxyInfo(self, _rid, _a):
        cfg = self.win.proxy.config()
        return {"link": cfg["link"], "proxies": cfg["proxies"], "min_kbs": cfg["min_kbs"]}

    def m_proxySave(self, _rid, a):
        return self.win.proxy.remember(a.get("link", ""), a.get("proxies", ""), a.get("min_kbs", ""))

    def m_proxyFiles(self, _rid, _a):
        paths, _f = QFileDialog.getOpenFileNames(self.win, tr("Listy proxy"), "", "*.txt;;*")
        if not paths:
            return None
        text, errors = self.win.proxy.engine().read_proxy_files(paths)
        return {"text": text, "errors": errors}

    def m_proxyStart(self, _rid, a):
        return self.win.proxy.start(a.get("link", ""), a.get("proxies", ""), a.get("min_kbs", 250), bool(a.get("auto")))

    def m_proxyStop(self, _rid, _a):
        self.win.proxy.stop.set()
        return {"ok": True}

    def m_proxyState(self, _rid, _a):
        return self.win.proxy.state()

    def m_proxyApply(self, rid, _a):
        return self._later(rid, self.win.proxy.apply)

    def m_nav(self, _rid, a):
        self.win.browser.load(QUrl(a["url"]))
        return {"ok": True}

    def m_extract(self, rid, a):
        def got(result):
            # strona oddaje tekst JSON – tak jest pewniej niż zamiana obiektu przez Qt
            try:
                data = json.loads(result) if isinstance(result, str) and result else {}
            except Exception:  # noqa: BLE001
                data = {}
            if not isinstance(data, dict):
                data = {}
            data.setdefault("url", "")
            data.setdefault("urls", [])
            self.reply.emit(rid, json.dumps(data, ensure_ascii=False))
        self.win.page.runJavaScript(a.get("source", "null"), 0, got)
        return Ellipsis

    def m_done(self, _rid, _a):
        self.win.page.setHtml(idle_html(), QUrl("about:blank"))
        return {"ok": True}

    def m_pickFolder(self, _rid, a):
        start = a.get("start") or ""
        d = QFileDialog.getExistingDirectory(self.win, tr("Folder na pobrane pliki"), start if os.path.isdir(start) else "")
        return os.path.normpath(d) if d else None

    def m_openExternal(self, _rid, a):
        QDesktopServices.openUrl(QUrl(a.get("url", "")))
        return {"ok": True}

    def m_extensions(self, _rid, _a):
        QDesktopServices.openUrl(QUrl.fromLocalFile(str(ROOT / "extensions")))
        return {"ok": True}

    def m_thumb(self, rid, a):
        self.win.thumbs.request(rid, a.get("path", ""))
        return Ellipsis

    def m_browser(self, _rid, a):
        if a.get("toggle"):
            self.win.show_browser(not self.win.browser_shown)
        else:
            self.win.show_browser(bool(a.get("show")))
        return {"shown": self.win.browser_shown}

    def m_attention(self, _rid, _a):
        self.win.attention(force=False)
        return {"ok": True}


class MainWindow(QMainWindow):
    def __init__(self, app, start_hidden=False):
        super().__init__()
        self.app = app
        self.settings = Settings()
        self.start_hidden = start_hidden
        self.really_quit = False
        self.tray_hint_shown = False
        self.setWindowTitle(APP_NAME)
        icon = QIcon(str(UI_DIR / "icon128.png"))
        self.setWindowIcon(icon)
        self.resize(1560, 940)
        if self.settings.values.get("win"):  # rozmiar i miejsce okna z ostatniego razu
            self.restoreGeometry(QByteArray.fromBase64(str(self.settings.values["win"]).encode("ascii", "ignore")))

        # --- lewa strona: panel -------------------------------------------
        self.ui = QWebEngineView()
        self.ui.setContextMenuPolicy(Qt.ContextMenuPolicy.NoContextMenu)
        self.ui.page().setBackgroundColor(QColor("#0e0e12"))
        self.backend = Backend(self)
        self.thumbs = Thumbs(self.backend)
        self.proxy = ProxyTester()
        self.mega = mega.Engine(data_dir(), QStandardPaths.writableLocation(QStandardPaths.StandardLocation.DownloadLocation),
                                self.proxy.engine(), Episodes.of, start=False)
        self.mega.names = lambda: mega.so.NAMES.get(tr.code, mega.so.NAMES["en"])
        self.mega.proxy_ok = bool(self.settings.values.get("smartproxy"))
        if not (data_dir() / "smartproxy.txt").exists():
            old = old_proxy_list()
            if old:
                self.mega.set_proxies(old)
        self.mega.run()
        self.proxy.request = self.mega.request
        self.links = LinkServer(self.backend, self.settings)
        self.want_update, self.calm = False, 0
        self.updater = aktualizacje.Updater(VERSION, data_dir() / "aktualizacja", FROZEN and (ROOT / "unins000.exe").exists(), self._update_state)
        self.backend.updated.connect(self._update_ready)
        self.cda = Cda(self.links)
        self.slow = wolno.Slow(lambda: self.mega.active() + self.cda.active()).start()
        self.mega.slow_why = self.cda.slow_why = self.slow.why
        self.channel = QWebChannel(self)
        self.channel.registerObject("backend", self.backend)
        self.ui.page().setWebChannel(self.channel)
        self._inject(self.ui.page().scripts(), "qwebchannel", self._qrc(":/qtwebchannel/qwebchannel.js"))
        self.ui.load(QUrl.fromLocalFile(str(UI_DIR / "panel.html")))

        # --- prawa strona: bypass.city ------------------------------------
        self.profile = QWebEngineProfile("megabypass", self)  # trwały profil: ciasteczka zostają
        self.profile.setHttpUserAgent(re.sub(r"\s?QtWebEngine/\S+", "", self.profile.httpUserAgent()))
        guard = "if(/(^|\\.)(bypass\\.city|adbypass\\.org)$/.test(location.hostname)){%s}"
        for name in ("hook.js", "relay.js"):
            src = (UI_DIR / name).read_text(encoding="utf-8")
            self._inject(self.profile.scripts(), name, guard % src)
        self.page = BypassPage(self.profile, self)
        self.page.megaFound.connect(lambda u: self.backend.emit_event("url", {"url": u}))
        self.page.urlChanged.connect(lambda u: self.backend.emit_event("url", {"url": u.toString()}))
        self.page.loadFinished.connect(lambda _ok: self.backend.emit_event("loaded", {"url": self.page.url().toString()}))
        self.browser = QWebEngineView()
        self.browser.setPage(self.page)
        self.page.setHtml(idle_html(), QUrl("about:blank"))

        head = self.head = QLabel()
        head.setStyleSheet("background:#1a1b1e;color:#9092a0;padding:9px 6px;border-bottom:1px solid #2d2e34;"
                           "font:13px 'Segoe UI';")
        right = QWidget()
        lay = QVBoxLayout(right)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(0)
        lay.addWidget(head)
        lay.addWidget(self.browser, 1)

        split = QSplitter(Qt.Orientation.Horizontal)
        split.addWidget(self.ui)
        split.addWidget(right)
        right.setMinimumWidth(0)
        split.setCollapsible(1, True)
        split.setStyleSheet("QSplitter::handle{background:#2d2e34;width:2px}")
        self.setCentralWidget(split)
        self.split = split
        self.browser_shown = True
        # Podgląd strony jest zwinięty; wysuwa się tylko, gdy captchę trzeba kliknąć.
        # (zwinięty do zera, a nie ukryty – strona musi dalej normalnie działać)
        QTimer.singleShot(0, lambda: self.show_browser(False))

        # zdarzenia ze strony bypass.city (kolejka window.__mbq)
        self.poll = QTimer(self)
        self.poll.setInterval(350)
        self.poll.timeout.connect(self._poll)
        self.poll.start()

        # --- zasobnik -----------------------------------------------------
        self.tray = QSystemTrayIcon(icon, self)
        self.tray.setToolTip(APP_NAME)
        menu = QMenu()
        act_show = self.act_show = QAction(self)
        act_show.triggered.connect(lambda *_a: self.attention(True))
        act_quit = self.act_quit = QAction(self)
        act_quit.triggered.connect(self.quit)
        menu.addAction(act_show)
        menu.addSeparator()
        menu.addAction(act_quit)
        self.tray.setContextMenu(menu)
        self.tray.activated.connect(lambda why: self.attention()
                                    if why in (QSystemTrayIcon.ActivationReason.Trigger,
                                               QSystemTrayIcon.ActivationReason.DoubleClick) else None)
        tr.choose(self.settings.values.get("lang"))
        self.retitle()
        self.tray.messageClicked.connect(lambda: self.attention())
        self.tray.show()

        # --- schowek ------------------------------------------------------
        self.last_clip = ""
        app.clipboard().dataChanged.connect(self._clipboard)

        app.aboutToQuit.connect(self._teardown)
        if not start_hidden:
            self.show()

    def retitle(self):
        """Teksty poza panelem w wybranym języku."""
        self.head.setText("  " + tr("bypass.city — tu klikasz captchę"))
        self.act_show.setText(tr("Pokaż MegaBypass"))
        self.act_quit.setText(tr("Zakończ"))

    def _teardown(self):
        # strona musi zniknąć przed profilem, inaczej Qt marudzi przy zamykaniu
        self.poll.stop()
        self.proxy.stop.set()
        self.cda.close()
        self.links.close()
        self.mega.close()
        self.thumbs.cleanup()
        self.browser.setPage(None)
        self.page.deleteLater()

    # ----------------------------------------------------------------------
    @staticmethod
    def _qrc(path):
        f = QFile(path)
        f.open(QIODevice.OpenModeFlag.ReadOnly)
        try:
            return bytes(f.readAll()).decode("utf-8")
        finally:
            f.close()

    @staticmethod
    def _inject(collection, name, source):
        s = QWebEngineScript()
        s.setName(name)
        s.setSourceCode(source)
        s.setInjectionPoint(QWebEngineScript.InjectionPoint.DocumentCreation)
        s.setWorldId(QWebEngineScript.ScriptWorldId.MainWorld)
        s.setRunsOnSubFrames(False)
        collection.insert(s)

    def _poll(self):
        def got(result):
            if not result or result == "[]":
                return
            try:
                for msg in json.loads(result):
                    self.backend.emit_event(msg.get("kind"), msg.get("data"))
            except Exception:  # noqa: BLE001
                pass
        self.page.runJavaScript(
            "(function(){var q=window.__mbq||[];window.__mbq=[];return JSON.stringify(q);})()", 0, got)

    def _clipboard(self):
        if not self.settings.values.get("clip"):
            return
        text = self.app.clipboard().text() or ""
        if not text or text == self.last_clip or len(text) > 20000 or "http" not in text:
            return
        self.last_clip = text
        self.backend.emit_event("incoming", {"text": text})

    # --- aktualizacje ---------------------------------------------------
    def start_updates(self):
        """Sprawdza krótko po starcie, potem co 6 godzin. W czasie gry na pełnym ekranie nic nie robi."""
        last = self.settings.values.get("lastVersion")
        if last != VERSION:
            self.settings.update({"lastVersion": VERSION})
        self.updated_from = last if last and last != VERSION else ""
        self.updater.clean()
        self.upd_left = 1
        self.upd_timer = QTimer(self)
        self.upd_timer.timeout.connect(self._update_tick)
        self.upd_timer.start(30000)

    def _update_tick(self):
        if busy_screen():
            self.calm = 0
            return
        self.upd_left -= 1
        if self.upd_left <= 0:
            self.upd_left = 720
            self.updater.check(download=bool(self.settings.values.get("update", True)))
        # sam instaluję dopiero po 3 minutach spokoju: okno schowane i nic się nie pobiera
        if not self.settings.values.get("update", True) or not self.updater.may_auto() or self.isVisible() or not self.idle():
            self.calm = 0
            return

        def got(panel_busy):
            self.calm = 0 if panel_busy is not False else self.calm + 1
            if self.calm >= 6 and not self.isVisible() and self.idle():
                self.update_now()
        self.ui.page().runJavaScript("typeof running === 'undefined' || !!running", 0, got)

    def idle(self):
        return not self.mega.busy() and not self.cda.state()["items"] and not self.proxy.state().get("running")

    def _update_state(self, state):  # z wątku
        if state["state"] in ("latest", "error"):
            self.want_update = False  # nie ma czego instalować: następna wersja nie może zamknąć programu bez pytania
        self.backend.emit_event("update", state)
        if state["state"] == "ready":
            self.backend.updated.emit()

    def _update_ready(self):
        if self.want_update:
            self.update_now()

    def update_now(self):
        if self.really_quit:
            return
        self.want_update = False
        try:
            self.updater.launch(hidden=not self.isVisible(), extra=["/DIR=%s" % ROOT])
        except OSError as ex:
            self.updater._set(state="error", error=str(ex))
            return
        self.quit()

    def show_browser(self, on):
        if on == self.browser_shown:
            return
        self.browser_shown = on
        total = max(self.split.width(), 900)
        side = min(720, max(520, total // 2))
        self.split.setSizes([total - side, side] if on else [total, 0])

    def attention(self, force=True):
        """force=True: użytkownik sam chce okno (klik w zasobniku). force=False: aplikacja prosi
        o uwagę (captcha) – wtedy NIE wyskakuje na wierzch i nie zabiera fokusu grze, tylko miga
        na pasku zadań."""
        if force:
            self.setWindowState(self.windowState() & ~Qt.WindowState.WindowMinimized)
            self.show()
            self.raise_()
            self.activateWindow()
            return
        if not self.isVisible():
            self.showMinimized()  # pojawia się na pasku zadań, bez wchodzenia na ekran
        self.app.alert(self, 0)
        self.tray.showMessage(APP_NAME, tr("Captcha do kliknięcia — otwórz MegaBypass."),
                              QSystemTrayIcon.MessageIcon.Information, 5000)

    def quit(self):
        """Najpierw panel oddaje linki, kolejkę i ustawienia, dopiero potem wszystko się zamyka."""
        if self.really_quit:
            return
        self.really_quit = True
        self.settings.update({"win": bytes(self.saveGeometry().toBase64()).decode("ascii")})
        left = {"yes": True}

        def finish(result=None):
            if not left["yes"]:
                return
            left["yes"] = False
            try:
                state = json.loads(result) if result else {}
                if state.get("settings"):
                    self.backend.m_settingsSet(0, {"values": state["settings"]})
                if state.get("proxy"):
                    self.backend.m_proxySave(0, state["proxy"])
            except Exception:  # noqa: BLE001
                pass
            self._quit_now()

        QTimer.singleShot(1500, finish)  # panel nie odpowiada: zostaje to, co zapisał na bieżąco
        self.ui.page().runJavaScript("typeof exitState === 'function' ? exitState() : ''", 0, finish)

    def _quit_now(self):
        self.tray.hide()
        self.mega.close()
        self.app.quit()

    def closeEvent(self, ev):  # noqa: N802
        if self.really_quit:
            ev.accept()
            return
        ev.ignore()
        if not self.settings.values.get("tray", True):
            self.quit()
            return
        self.hide()
        if not self.tray_hint_shown:
            self.tray_hint_shown = True
            self.tray.showMessage(APP_NAME, tr("Działam dalej w tle. Ikona jest przy zegarze."),
                                  QSystemTrayIcon.MessageIcon.Information, 3500)


def dark_palette(app):
    app.setStyle("Fusion")
    p = QPalette()
    for role, col in ((QPalette.ColorRole.Window, "#1a1b1e"), (QPalette.ColorRole.WindowText, "#ededf0"),
                      (QPalette.ColorRole.Base, "#111214"), (QPalette.ColorRole.AlternateBase, "#212226"),
                      (QPalette.ColorRole.Text, "#ededf0"), (QPalette.ColorRole.Button, "#212226"),
                      (QPalette.ColorRole.ButtonText, "#ededf0"), (QPalette.ColorRole.Highlight, "#8b5cf6"),
                      (QPalette.ColorRole.HighlightedText, "#ffffff"), (QPalette.ColorRole.ToolTipBase, "#212226"),
                      (QPalette.ColorRole.ToolTipText, "#ededf0")):
        p.setColor(role, QColor(col))
    app.setPalette(p)


def build(argv):
    if sys.platform == "win32":
        try:
            import ctypes
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(APP_ID)
        except Exception:  # noqa: BLE001
            pass
    app = QApplication(argv)
    app.setApplicationName(APP_ID)
    app.setOrganizationName("Sowka")
    app.setQuitOnLastWindowClosed(False)
    dark_palette(app)
    return app


def selftest(out):
    """Sprawdzenie gotowego .exe (installer/check.py): osobne dane, bez okna i bez sieci. Wynik trafia do pliku."""
    import tempfile
    global data_dir, LINK_PORT
    tmp = Path(tempfile.mkdtemp())
    data_dir, LINK_PORT = (lambda: tmp), 0
    QStandardPaths.setTestModeEnabled(True)
    (tmp / "ustawienia.json").write_text('{"lang": "de", "bypass": false}', encoding="utf-8")
    app = build(["selftest"])
    app.setApplicationName("MegaBypassTest")
    win = MainWindow(app, start_hidden=True)
    r = {"version": VERSION, "frozen": FROZEN}

    def tool(name, arg):
        try:
            return subprocess.run([find_tool(name) or name, arg], capture_output=True, text=True, timeout=60,
                                  creationflags=NO_WINDOW).stdout.splitlines()[0]
        except (OSError, IndexError, subprocess.SubprocessError):
            return ""

    def finish(text):
        r["panel"] = text
        r["engine"] = win.mega.request("/ping").get("ok")
        r["mac"] = mega.split_key(bytes(range(32)))[0].hex()
        r["ytdlp"], r["ffmpeg"], r["ffprobe"] = tool("yt-dlp", "--version"), tool("ffmpeg", "-version"), tool("ffprobe", "-version")
        r["deno"] = tool("deno", "--version")
        r["tools_inside"] = all((TOOLS / (n + ".exe")).exists() for n in ("yt-dlp", "ffmpeg", "ffprobe", "deno"))
        r["news"] = (BASE / "CHANGELOG.md").exists() and (BASE / "CHANGELOG.pl.md").exists()
        r["extensions"] = (ROOT / "extensions" / "firefox-zen" / "MegaBypass.xpi").exists()
        r["tester"] = bool(win.proxy.engine().tk)
        r["ok"] = bool(text == "Einstellungen" and r["engine"] and r["ytdlp"] and r["ffmpeg"] and r["ffprobe"] and r["deno"] and r["tools_inside"]
                       and r["extensions"] and r["news"] and r["tester"])
        Path(out).write_text(json.dumps(r, ensure_ascii=False), encoding="utf-8")
        app.quit()

    ready = "typeof restored !== 'undefined' && restored ? document.querySelector('[data-tab=settings]').textContent.trim() : ''"
    left = {"n": 60}

    def look():
        def got(text):
            left["n"] -= 1
            if text or not left["n"]:
                timer.stop()
                finish(text)
        win.ui.page().runJavaScript(ready, 0, got)
    timer = QTimer()
    timer.timeout.connect(look)
    timer.start(1000)
    code = app.exec()
    os._exit(code)


def main():
    if "--tester" in sys.argv:
        QApplication.setApplicationName(APP_ID)  # od nazwy zależy folder z danymi
        QApplication.setOrganizationName("Sowka")
        mod = ProxyTester().engine()
        sys.argv = [sys.argv[0]] + [a for a in sys.argv[1:] if a != "--tester"]
        return mod.main()
    if "--selftest" in sys.argv:
        return selftest(sys.argv[sys.argv.index("--selftest") + 1])
    app = build(sys.argv)

    # jedna kopia naraz: druga tylko pokazuje okno pierwszej
    sock = QLocalSocket()
    sock.connectToServer(APP_ID)
    if sock.waitForConnected(300):
        sock.write(b"show")
        sock.waitForBytesWritten(300)
        return 0
    QLocalServer.removeServer(APP_ID)
    server = QLocalServer()
    server.listen(APP_ID)

    win = MainWindow(app, start_hidden="--tray" in sys.argv)
    update_ytdlp()
    win.start_updates()
    if win.settings.values.get("autostart"):
        try:
            set_autostart(True)  # program mógł zmienić miejsce, np. po instalacji .exe
        except OSError:
            pass
    server.newConnection.connect(lambda: (server.nextPendingConnection(), win.attention()))
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
