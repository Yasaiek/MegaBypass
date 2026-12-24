# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – własny silnik pobierania z mega.nz.

Pisany w Pythonie, wzorowany na rozwiązaniach MegaBasterd (tonikelope, GPL-3.0): podział pliku na kawałki,
ponawianie, limit transferu, SmartProxy i końcowe sprawdzenie, czy plik jest cały.

Plik idzie w kilku połączeniach naraz prosto na swoje miejsce w  nazwa.mctemp ; obok leży  nazwa.mctemp.chunk
z informacją, czego jeszcze brakuje, więc po przerwie pobieranie rusza od tego samego miejsca.
"""
import base64
import collections
import json
import os
import random
import re
import shutil
import socket
import threading
import time
import urllib.parse
import urllib.request
from pathlib import Path

from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

import sortowanie as so

FILES = 4            # duże pliki naraz
FILES_SMALL = 8      # razem z małymi
SMALL = 8 << 20
SLOTS = 6            # połączenia na plik
BLOCK = 8 << 20      # kawałek dla jednego połączenia
STALL = 600          # tyle sekund bez postępu (gdy internet działa) = nieudane podejście
DEAD = {-9, -11, -14, -16}
UNITS = ("B", "KB", "MB", "GB", "TB")


class Stop(Exception):
    """Zamykanie, reset albo usunięcie zadania."""


class ApiError(Exception):
    def __init__(self, code, text=""):
        super().__init__(text or "mega: błąd %s" % code)
        self.code = code


class Damaged(Exception):
    pass


class NoSpace(Exception):
    pass


# ------------------------------------------------------------------ linki, klucze, nazwy
def b64d(s):
    return base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))


def xor(a, b):
    return bytes(x ^ y for x, y in zip(a, b))


def parse_link(link):
    """-> {"folder": bool, "id", "key", "sub", "node"}; ValueError z opisem, gdy link jest zły."""
    s = re.sub(r"(?i)(mega(?:\.co)?\.nz/)embed/(?=[\w-]{8}#)", r"\1file/", urllib.parse.unquote(link.strip()))
    m = re.search(r"mega(?:\.co)?\.nz/(?:embed/?)?(folder|file)/([\w-]{8})(?:#([\w-]+))?(?:/(folder|file)/([\w-]{8}))?", s, re.I)
    if m:
        folder, hid, key, what, inner = m.group(1).lower() == "folder", m.group(2), m.group(3), m.group(4), m.group(5)
        what = (what or "").lower()
    else:
        m = re.search(r"mega(?:\.co)?\.nz/(?:embed/?)?#(F?)!([\w-]{8})(?:!([\w-]+))?(?:([!?])([\w-]{8}))?", s, re.I)
        if not m:
            raise ValueError("to nie jest link do pliku ani folderu mega")
        folder, hid, key, inner = bool(m.group(1)), m.group(2), m.group(3), m.group(5)
        what = {"!": "folder", "?": "file"}.get(m.group(4), "")
    need = 22 if folder else 43
    if not key:
        raise ValueError("link nie ma klucza (części po #), więc nie da się go odszyfrować")
    if len(key) < need:
        raise ValueError("klucz w linku jest ucięty — skopiuj cały link")
    return {"folder": folder, "id": hid, "key": key[:need], "sub": inner if folder and what == "folder" else "",
            "node": inner if folder and what == "file" else ""}


def aes_ecb(key, data):
    d = Cipher(algorithms.AES(key), modes.ECB()).decryptor()
    return d.update(data) + d.finalize()


def attr_name(text, key):
    """Nazwa z zaszyfrowanych atrybutów albo None, gdy klucz nie pasuje."""
    try:
        raw = b64d(text)
        d = Cipher(algorithms.AES(key), modes.CBC(bytes(16))).decryptor()
        raw = d.update(raw[:len(raw) // 16 * 16])
        if not raw.startswith(b"MEGA{"):
            return None
        obj, _ = json.JSONDecoder(strict=False).raw_decode(raw[4:].decode("utf-8", "replace").rstrip("\0"))
        return str(obj.get("n") or "") or None
    except (ValueError, TypeError, AttributeError):
        return None


def split_key(key):
    """Klucz pliku (32 bajty) -> (klucz AES, nonce, suma kontrolna)."""
    return xor(key[:16], key[16:]), key[16:24], key[24:32]


def clean(name):
    """Jedna część ścieżki: bezpieczna dla Windows i bez wychodzenia z folderu."""
    s = re.sub(r'[<>:"/\\|?*\x00-\x1f\x7f]', "_", str(name)).strip().rstrip(". ")
    if not s.strip("."):
        s = "_"
    if re.match(r"(?i)(con|prn|aux|nul|com\d|lpt\d)(\.|$)", s):
        s = "_" + s
    if len(s) > 120:
        stem, ext = os.path.splitext(s)
        ext = ext if len(ext) <= 12 else ""
        s = stem[:120 - len(ext)].rstrip(". ") + ext
    return s


def fit(folder, parts, limit=235):
    """Skraca nazwy, żeby cała ścieżka zmieściła się w limicie Windows (razem z .mctemp.chunk)."""
    parts = [clean(p) for p in parts]
    room = limit - len(str(folder)) - len(parts)
    while sum(map(len, parts)) > max(room, 12 * len(parts)):
        i = max(range(len(parts)), key=lambda n: len(parts[n]))
        stem, ext = os.path.splitext(parts[i]) if i == len(parts) - 1 else (parts[i], "")
        if len(stem) <= 8:
            break
        parts[i] = stem[:-max(1, len(stem) // 10)].rstrip(". ") + ext
    return os.path.join(str(folder), *parts)


def fmt(n, per=""):
    n = float(n)
    for u in UNITS:
        if n < 1000 or u == UNITS[-1]:
            return ("%d %s%s" if u == "B" else "%.1f %s%s") % (n, u, per)
        n /= 1024


def file_mac(path, size, key, nonce, tick=lambda n: None):
    """Suma kontrolna mega liczona z gotowego pliku (kawałki 128 KB, 256 KB ... 1 MB)."""
    total, pos, step = bytes(16), 0, 128 << 10
    iv = nonce + nonce
    with open(path, "rb") as f:
        while pos < size:
            data = f.read(min(step, size - pos))
            if not data:
                raise Damaged("plik jest krótszy, niż powinien")
            pos += len(data)
            if len(data) % 16:
                data += bytes(16 - len(data) % 16)
            e = Cipher(algorithms.AES(key), modes.CBC(iv)).encryptor()
            last = e.update(data)[-16:]
            total = Cipher(algorithms.AES(key), modes.ECB()).encryptor().update(xor(total, last))
            step = min(step + (128 << 10), 1 << 20)
            tick(pos)
    return xor(total[:4], total[4:8]) + xor(total[8:12], total[12:])


# ------------------------------------------------------------------ zadania
class File:
    __slots__ = ("id", "job", "rel", "size", "key", "node", "path", "state", "error", "done", "tries", "damaged",
                 "retry_at", "note", "speed", "marks", "cancel", "live")

    def __init__(self, fid, job, rel, size, key, node):
        self.id, self.job, self.rel, self.size, self.key, self.node = fid, job, rel, size, key, node
        self.path = ""
        self.state = "wait"       # wait | run | err (czeka na ponowienie) | done | skip
        self.error = self.note = ""
        self.done = self.tries = self.damaged = 0
        self.retry_at = 0.0
        self.speed = 0.0
        self.marks = collections.deque(maxlen=8)
        self.cancel = threading.Event()
        self.live = False


class Job:
    """Jeden link."""

    def __init__(self, jid, link, base, sort=(), series="", ep=0, skip=(), names=None, formats=(), start=0):
        self.start = int(start or 0)  # seria: od którego odcinka liczyć (0 = następny po ostatnim)
        self.names, self.formats = tuple(names or so.NAMES["pl"]), set(formats)  # nazwy folderów; formaty do usunięcia (puste = wszystko poza zdjęciami i filmami)
        self.id, self.link, self.base = jid, link, str(base)
        self.sort = [o for o in so.OPTIONS if o in sort]  # co zrobić z plikami po pobraniu; puste = zostają tak, jak w mega
        self.folders, self.split, self.rename, self.clean = (o in self.sort for o in so.OPTIONS)
        self.series, self.ep, self.skip = series, int(ep or 0), sorted(set(skip))
        self.staging = os.path.join(self.base, so.STAGING, jid) if sort or series else ""
        self.files, self.ready, self.state, self.error = [], False, "run", ""
        self.number = self.photos = self.videos = self.removed = self.dead = self.first = self.last = 0
        self.missing, self.busy, self.ended, self.retry_at, self.tries = set(), False, 0.0, 0.0, 0
        self.lock = threading.RLock()

    def pack(self):
        return {"id": self.id, "link": self.link, "base": self.base, "sort": self.sort, "names": list(self.names), "formats": sorted(self.formats), "series": self.series, "ep": self.ep,
                "skip": self.skip, "start": self.start, "ready": self.ready, "number": self.number, "photos": self.photos, "videos": self.videos,
                "removed": self.removed, "dead": self.dead, "missing": sorted(self.missing),
                "files": [[f.rel, f.size, base64.b64encode(f.key).decode(), f.node, f.path, f.state if f.state in ("done", "skip") else "wait"]
                          for f in self.files]}


class Transfer:
    """Stan jednego pobieranego pliku, wspólny dla jego połączeń."""

    def __init__(self, f):
        self.f = f
        self.key, self.nonce, self.mac = split_key(f.key)
        self.part = f.path + ".mctemp"
        self.side = self.part + ".chunk"
        self.lock = threading.Lock()
        self.api_lock = threading.Lock()
        self.urls = {}
        self.fail = None
        self.moved = time.monotonic()   # ostatni postęp
        self.segs = []                  # [pozycja, koniec, czy ktoś się tym zajmuje]

    def load(self):
        size = self.f.size
        try:
            d = json.loads(Path(self.side).read_text(encoding="utf-8"))
            segs = [[int(a), int(b), False] for a, b in d["left"]]
            good = (d["size"] == size and d["key"] == self.f.key.hex() and os.path.getsize(self.part) == size
                    and all(0 <= a <= b < size for a, b, _ in segs))
        except (OSError, ValueError, KeyError, TypeError):
            good, segs = False, []
        if not good:
            with open(self.part, "wb") as out:
                out.truncate(size)
            segs = [[a, min(a + BLOCK, size) - 1, False] for a in range(0, size, BLOCK)]
        self.segs = segs
        self.f.done = size - sum(b - a + 1 for a, b, _ in segs)
        self.save()

    def save(self):
        with self.lock:
            left = [[a, b] for a, b, _ in self.segs if a <= b]
        tmp = self.side + ".tmp"
        try:
            with open(tmp, "w", encoding="utf-8") as out:
                json.dump({"size": self.f.size, "key": self.f.key.hex(), "left": left}, out)
            os.replace(tmp, self.side)
        except OSError:
            pass  # następny zapis za chwilę; bez niego najwyżej kawałek pobierze się drugi raz

    def take(self):
        """Wolny kawałek; gdy ich brak – połowa największego, który ktoś jeszcze pobiera."""
        with self.lock:
            for s in self.segs:
                if not s[2] and s[0] <= s[1]:
                    s[2] = True
                    return s
            big = max((s for s in self.segs if s[0] <= s[1]), key=lambda s: s[1] - s[0], default=None)
            if big and big[1] - big[0] > (2 << 20):
                mid = (big[0] + big[1]) // 2 // 16 * 16
                new = [mid, big[1], True]
                big[1] = mid - 1
                self.segs.append(new)
                return new
        return None

    def left(self):
        with self.lock:
            self.segs = [s for s in self.segs if s[0] <= s[1] or s[2]]
            return sum(max(0, s[1] - s[0] + 1) for s in self.segs)


# ------------------------------------------------------------------ silnik
class Engine:
    API = "https://g.api.mega.co.nz/cs"

    def __init__(self, data, default_dir, net, episode_of, start=True):
        self.data, self.default_dir, self.net, self.episode_of = Path(data), str(default_dir), net, episode_of
        self.lock = threading.RLock()
        self.jobs = []
        self.stopping = threading.Event()
        self.resume = threading.Event()
        self.resume.set()
        self.seq = int(time.time() * 1000) % 1_000_000_000
        self.api_seq = random.randint(1, 2 ** 31 - 1)
        self.stats = dict.fromkeys(("done", "photos", "videos", "mp4"), 0)
        self.skipped = {"total": 0, "dead": 0, "reason": ""}
        self.notices, self.recent = collections.deque(maxlen=40), collections.deque(maxlen=16)
        self.notice_seq = self.recent_seq = 0
        self.bytes = 0
        self.marks = collections.deque(maxlen=8)
        self.speed = 0.0
        self.progress_at = time.monotonic()
        self.quota_until = self.quota_probe = 0.0
        self.offline = False
        self.dirty = False
        self.proxies, self.banned, self.proxy_text, self.proxy_at = [], {}, "", 0.0
        self.names = lambda: so.NAMES["pl"]  # foldery na zdjęcia i filmy w języku programu
        self.slow_why = lambda _id: ""  # czemu pobiera się wolno (wolno.py)
        self.proxy_ok = False   # SmartProxy działa tylko, gdy użytkownik je włączył
        self._load_proxies()
        self._load()
        if start:
            self.run()

    def run(self):
        threading.Thread(target=self._plan, name="mega-plan", daemon=True).start()

    # ---- zapis
    def _state_file(self):
        return self.data / "mega_kolejka.json"

    def _load(self):
        try:
            rows = json.loads(self._state_file().read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return
        for r in rows if isinstance(rows, list) else ():
            try:
                j = Job(r["id"], r["link"], r["base"], r["sort"], r["series"], r["ep"], r["skip"], r.get("names"), r.get("formats") or (), r.get("start") or 0)
                j.ready, j.number, j.missing = r["ready"], r["number"], set(r["missing"])
                j.photos, j.videos, j.removed, j.dead = r["photos"], r["videos"], r["removed"], r["dead"]
                for rel, size, key, node, path, state in r["files"]:
                    f = File(self._id(), j, rel, size, base64.b64decode(key), node)
                    f.path, f.state = path, state
                    f.done = size if state == "done" else 0
                    j.files.append(f)
                self.jobs.append(j)
            except (KeyError, TypeError, ValueError):
                continue

    def save(self):
        with self.lock:
            self.dirty = False
            rows = [j.pack() for j in self.jobs if j.state == "run"]
        tmp = self._state_file().with_suffix(".tmp")
        try:
            tmp.write_text(json.dumps(rows, ensure_ascii=False), encoding="utf-8")
            os.replace(tmp, self._state_file())
        except OSError:
            self.dirty = True

    def _id(self):
        with self.lock:
            self.seq += 1
            return self.seq

    def note(self, kind, text):
        with self.lock:
            self.notice_seq += 1
            self.notices.append({"seq": self.notice_seq, "kind": kind, "text": text})

    def _moved(self, path):
        kind = so.kind_of(str(path))
        if kind:
            with self.lock:
                self.recent_seq += 1
                self.recent.append({"seq": self.recent_seq, "file": str(path), "kind": kind})

    # ---- rozmowa z mega
    def _api_once(self, payload, params, proxy, timeout):
        with self.lock:
            self.api_seq += 1
            url = "%s?id=%d%s" % (self.API, self.api_seq, params)
        body = json.dumps([payload], separators=(",", ":")).encode()
        stamp = None
        for _ in range(2):
            conn, target, headers, raw = self.net.open_conn(proxy, url, timeout)
            try:
                headers["Content-Type"] = "application/json"
                if stamp:
                    headers["X-Hashcash"] = stamp
                conn.request("POST", target, body=body, headers=headers)
                r = conn.getresponse()
                if r.status == 402 and r.getheader("X-Hashcash") and not stamp:
                    stamp = self.net.solve_hashcash(r.getheader("X-Hashcash"), stop=self.stopping)
                    if stamp:
                        continue
                if r.status != 200:
                    raise OSError("mega: HTTP %d" % r.status)
                data = r.read()
            finally:
                conn.close()
                raw.close()
            j = json.loads(data.decode("utf-8", "replace"))
            j = j[0] if isinstance(j, list) and j else j
            if isinstance(j, int):
                raise ApiError(j)
            if isinstance(j, dict) and isinstance(j.get("err"), int):
                raise ApiError(j["err"])
            if not isinstance(j, dict):
                raise OSError("mega: niezrozumiała odpowiedź")
            return j
        raise OSError("mega: brak odpowiedzi")

    def api(self, payload, params="", proxy=None, alive=lambda: None, timeout=30, tries=6):
        """Pytanie do mega; chwilowe kłopoty (serwer zajęty, brak sieci) ponawia z coraz dłuższą przerwą."""
        n = 0
        while True:
            alive()
            try:
                return self._api_once(payload, params, proxy, timeout)
            except ApiError as ex:
                if ex.code not in (-1, -3, -4, -6) or n >= tries:
                    raise
            except (OSError, ValueError, self.net.ProxyDead, self.net.ProxyFail) as ex:
                if proxy is not None or n >= tries:
                    raise OSError(self.net.describe(ex)) from ex
            except Exception as ex:  # http.client: śmieci albo zerwane połączenie
                if proxy is not None or n >= tries:
                    raise OSError(self.net.describe(ex)) from ex
            self._nap(min(30, 2 ** n) * random.uniform(0.7, 1.3), alive)
            n += 1

    def _nap(self, secs, alive=lambda: None):
        end = time.monotonic() + secs
        while time.monotonic() < end:
            alive()
            if self.stopping.wait(min(0.5, max(0.01, end - time.monotonic()))):
                raise Stop

    def _online(self):
        """Czy w ogóle jest internet: ktoś inny pobiera albo da się połączyć z mega."""
        if time.monotonic() - self.progress_at < 60:
            return True
        host = urllib.parse.urlsplit(self.API)
        try:
            socket.create_connection((host.hostname, host.port or 443), timeout=10).close()
            return True
        except OSError:
            return False

    # ---- link -> lista plików
    def _resolve(self, job):
        def alive():
            if self.stopping.is_set() or job.state != "run":
                raise Stop
        try:
            info = parse_link(job.link)
            if info["folder"]:
                items = self._folder(info, alive)
            else:
                key = b64d(info["key"])
                r = self.api({"a": "g", "p": info["id"]}, alive=alive)
                if r.get("e"):
                    raise ApiError(r["e"])
                name = attr_name(r.get("at"), split_key(key)[0])
                if name is None:
                    raise ApiError(-14)
                items = [([name], int(r.get("s") or 0), key, "")]
            with self.lock:
                alive()
                root = job.staging or job.base
                os.makedirs(root, exist_ok=True)
                taken = {os.path.normcase(f.path) for j in self.jobs if j.state == "run" for f in j.files if f.state != "skip"}
                for parts, size, key, node in items:
                    if not job.series and so.unwanted(job, parts[-1]):  # i tak do usunięcia: szkoda na to limitu transferu
                        job.removed += 1
                        continue
                    f = File(self._id(), job, "/".join(clean(p) for p in parts), size, key, node)
                    f.path = self._place(root, parts, size, taken)
                    taken.add(os.path.normcase(f.path))
                    job.files.append(f)
                job.ready = True
                job.error = ""
                self.dirty = True
        except Stop:
            pass
        except ValueError as ex:
            self._dead(job, str(ex))
        except ApiError as ex:
            if ex.code in (-18, -17, -1, -3, -4, -6) and job.tries < 20:
                job.tries += 1
                job.error = "mega chwilowo nie oddaje tego linku — spróbuję jeszcze raz"
                job.retry_at = time.monotonic() + min(600, 30 * job.tries)
            else:
                self._dead(job, self.api_text(ex.code, info["folder"]))
        except OSError as ex:
            # brak sieci albo dysku: link czeka, aż wróci
            job.tries += 1
            job.error = "czekam: %s" % (self.net.describe(ex))
            job.retry_at = time.monotonic() + min(120, 10 * job.tries)
        finally:
            job.busy = False

    @staticmethod
    def api_text(code, folder=False):
        what = "folder" if folder else "plik"
        if code in (-9, -11, -16):
            return "%s został usunięty albo zablokowany na mega" % what
        if code == -14:
            return "zły klucz w linku — skopiuj cały link jeszcze raz"
        if code == 2:
            return "folder jest pusty albo nie da się go odczytać"
        if code == -18:
            return "%s chwilowo niedostępny — spróbuj później" % what
        if code == -17:
            return "limit transferu mega wyczerpany"
        return "mega nie oddało tego linku (błąd %s)" % code

    def _folder(self, info, alive):
        r = self.api({"a": "f", "c": 1, "r": 1, "ca": 1}, "&n=" + info["id"], alive=alive, timeout=90)
        master = b64d(info["key"])
        nodes, order = {}, []
        for n in r.get("f") or ():
            if n.get("t") not in (0, 1) or not n.get("k"):
                continue
            for part in str(n["k"]).split("/"):  # bywa kilka kluczy; pasuje ten, który odszyfruje nazwę
                try:
                    raw = b64d(part.split(":")[-1])
                    if len(raw) not in (16, 32):
                        continue
                    key = aes_ecb(master, raw)
                except ValueError:
                    continue
                name = attr_name(n.get("a"), split_key(key)[0] if len(key) == 32 else key)
                if name is not None and (len(key) == 32) == (n["t"] == 0):
                    nodes[n["h"]] = dict(name=name, key=key, parent=n.get("p"), file=n["t"] == 0, size=int(n.get("s") or 0))
                    order.append(n["h"])
                    break
        if not r.get("f"):
            raise ApiError(2)
        if not nodes:
            raise ApiError(-14)
        if info["node"]:
            order = [h for h in order if h == info["node"]]
        out = []
        for h in order:
            n = nodes[h]
            if not n["file"]:
                continue
            chain, p, seen = [], n["parent"], {h}
            hit = not info["sub"]
            while p in nodes and p not in seen:
                seen.add(p)
                chain.append(nodes[p]["name"])
                if p == info["sub"]:
                    hit = True
                    break
                p = nodes[p]["parent"]
            if hit:
                out.append(([] if info["node"] else chain[::-1]) + [n["name"]])
                out[-1] = (out[-1], n["size"], n["key"], h)
        if not out:
            raise ApiError(-9 if info["node"] or info["sub"] else 2)
        return out

    @staticmethod
    def _place(root, parts, size, taken):
        """Ścieżka pliku; dwa pliki o tej samej nazwie w jednym folderze mega dostają (2), (3)..."""
        path = fit(root, parts)
        stem, ext = os.path.splitext(path)
        k = 1
        while True:
            p = path if k == 1 else "%s (%d)%s" % (stem, k, ext)
            free = os.path.normcase(p) not in taken
            if free and (not os.path.exists(p) or (os.path.isfile(p) and os.path.getsize(p) == size)):
                return p
            k += 1

    def _dead(self, job, why):
        with self.lock:
            if job.state != "run":
                return
            job.state, job.error, job.ended, self.dirty = "dead", why, time.monotonic(), True
        if job.staging:
            so.delete_tree(job.staging)
            so.rmdir(os.path.dirname(job.staging))

    # ---- główna pętla
    def _plan(self):
        saved = 0.0
        while not self.stopping.wait(0.3):
            try:
                self._step()
            except Exception as ex:  # noqa: BLE001 – pętla nie może się zatrzymać przez jeden zły link
                self.note("err", "wewnętrzny błąd: %s" % ex)
                self.stopping.wait(5)
            if self.dirty and time.monotonic() - saved > 2:
                saved = time.monotonic()
                self.save()

    def _spawn(self, work, *args):
        threading.Thread(target=work, args=args, daemon=True).start()

    def _step(self):
        now = time.monotonic()
        with self.lock:
            self.marks.append((now, self.bytes))
            t0, b0 = self.marks[0]
            self.speed = (self.bytes - b0) / (now - t0) if now - t0 > 0.5 else self.speed
            self.jobs = [j for j in self.jobs if j.state == "run" or now - j.ended < 900]
            jobs = [j for j in self.jobs if j.state == "run"]
        for f in (f for j in jobs for f in j.files if f.live):
            f.marks.append((now, f.done))
            t0, b0 = f.marks[0]
            f.speed = max(0.0, (f.done - b0) / (now - t0)) if now - t0 > 0.5 else f.speed
        if self.proxy_ok and "#" in self.proxy_text and now - self.proxy_at > 3600:
            self.proxy_at = now
            self._spawn(self._refresh_lists)
        if sum(j.busy for j in jobs if not j.ready) < 3:
            for j in jobs:
                if not j.ready and not j.busy and now >= j.retry_at:
                    j.busy = True
                    self._spawn(self._resolve, j)
                    break
        if self.resume.is_set():
            live = [f for j in jobs for f in j.files if f.live]
            big, count = sum(f.size > SMALL for f in live), len(live)
            for f in (f for j in jobs if j.ready for f in j.files):
                if count >= FILES_SMALL:
                    break
                if f.live or not (f.state == "wait" or f.state == "err" and now >= f.retry_at):
                    continue
                if f.size > SMALL and big >= FILES:
                    continue
                f.live, f.state, f.error, f.note = True, "run", "", ""
                f.marks.clear()
                count += 1
                big += f.size > SMALL
                self._spawn(self._file, f)
        for j in jobs:
            if j.ready and not j.busy and all(f.state in ("done", "skip") and not f.live for f in j.files):
                j.busy = True
                self._spawn(self._finish, j)

    def _finish(self, job):
        try:
            if job.series:
                busy = [j.ep for j in self.jobs if j is not job and j.state == "run" and j.ep and j.base == job.base
                        and j.series.lower() == job.series.lower()]
                with so._lock:
                    so.finish_series(job, self.episode_of, busy, self._moved)
            elif job.sort:
                root = so.mega_root(job.staging)
                so.clear_link(job, job.staging, root, job.clean and not job.formats and root != Path(job.staging), False, self._numbers, self._moved)
                so.rmdir(os.path.dirname(job.staging))
            with self.lock:
                if job.files and all(f.state == "skip" for f in job.files) and job.dead:
                    job.state, job.error = "dead", "pliki z tego linku są usunięte albo zablokowane na mega"
                else:
                    job.state = "sorted" if job.staging else "done"
        except Exception as ex:  # noqa: BLE001
            job.state, job.error = "err", self.net.describe(ex)
        finally:
            job.ended, job.busy, self.dirty = time.monotonic(), False, True

    def _numbers(self, base):
        """Numery folderów nadane już innym linkom w tym samym miejscu (folder może jeszcze nie istnieć)."""
        key = os.path.normcase(os.path.abspath(str(base)))
        with self.lock:
            return [j.number for j in self.jobs if j.number and os.path.normcase(os.path.abspath(j.base)) == key]

    # ---- jeden plik
    def _file(self, f):
        try:
            self._download(f)
            f.state, f.done, f.error = "done", f.size, ""
            kind = so.kind_of(f.path)
            with self.lock:
                self.stats["done"] += 1
                if kind:
                    self.stats[kind + "s"] += 1
                self.stats["mp4"] += so.ext_of(f.path) == "mp4"
                self.dirty = True
            if f.job.sort and not f.job.series:
                with f.job.lock:
                    new = so.sort_file(f.job, Path(f.path), False, self._numbers)
                if new:
                    self._moved(new)
            elif not f.job.staging:
                self._moved(f.path)
        except Stop:
            if f.state == "run":
                f.state = "wait"
        except NoSpace:
            f.state, f.error, f.retry_at = "err", "brak miejsca na dysku", time.monotonic() + 30
            if not any(n["text"].startswith("brak miejsca") for n in list(self.notices)[-3:]):
                self.note("err", "brak miejsca na dysku — zwolnij trochę, a pobieranie ruszy samo")
        except ApiError as ex:
            self._failed(f, self.api_text(ex.code), ex.code in DEAD)
        except Damaged as ex:
            f.damaged += 1
            self._failed(f, "plik przyszedł uszkodzony (%s)" % ex, f.damaged >= 2)
        except Exception as ex:  # noqa: BLE001
            self._failed(f, self.net.describe(ex), False)
        finally:
            f.speed, f.live, f.note = 0.0, False, ""

    def _failed(self, f, why, final):
        f.tries += 1
        f.error = why
        if not final and f.tries < 6:
            f.retry_at = time.monotonic() + (15, 30, 60, 120, 300)[f.tries - 1]
            f.state = "err"
            return
        dead = why == self.api_text(-9)
        for p in (f.path + ".mctemp", f.path + ".mctemp.chunk"):
            try:
                os.remove(p)
            except OSError:
                pass
        with self.lock:
            f.state = "skip"
            f.job.missing.add(f.path)
            f.job.dead += dead
            self.skipped["total"] += 1
            self.skipped["dead"] += dead
            self.skipped["reason"] = why
            self.dirty = True

    def _alive(self, f):
        if self.stopping.is_set() or f.cancel.is_set():
            raise Stop

    def _download(self, f):
        self._alive(f)
        os.makedirs(os.path.dirname(f.path), exist_ok=True)
        if os.path.isfile(f.path) and os.path.getsize(f.path) == f.size:
            return  # już tu jest (np. pobrany tuż przed zamknięciem programu)
        t = Transfer(f)
        have = os.path.getsize(t.part) if os.path.exists(t.part) else 0
        if shutil.disk_usage(os.path.dirname(f.path)).free < f.size - have + (50 << 20):
            raise NoSpace
        t.load()
        if f.size:
            workers = [threading.Thread(target=self._worker, args=(t,), daemon=True)
                       for _ in range(max(1, min(SLOTS, (t.left() + BLOCK - 1) // BLOCK)))]
            for w in workers:
                w.start()
            saved = 0.0
            while any(w.is_alive() for w in workers):
                workers[0].join(0.25) if workers[0].is_alive() else time.sleep(0.25)
                now = time.monotonic()
                if now - saved > 2:
                    saved = now
                    t.save()
                if not self.resume.is_set() or self.quota_until > now:
                    t.moved = now
                if now - t.moved > STALL and not t.fail:
                    if self._online():
                        t.fail = OSError("brak postępu od %d minut" % (STALL // 60))
                    else:
                        t.moved, f.note = now, "brak internetu"
            t.save()
            self._alive(f)
            if t.fail:
                raise t.fail
            if t.left():
                raise OSError("połączenia się skończyły, a pliku brakuje kawałka")
        f.note = "sprawdzam plik"
        if file_mac(t.part, f.size, t.key, t.nonce, lambda _n: self._alive(f)) != t.mac:
            for p in (t.part, t.side):
                so.patient(lambda p=p: os.remove(p))
            f.done = 0
            raise Damaged("suma kontrolna się nie zgadza")
        so.move(t.part, f.path)
        try:
            os.remove(t.side)
        except OSError:
            pass

    def _worker(self, t):
        f, seg, shy, n = t.f, None, set(), 0
        try:
            while not t.fail:
                self._alive(f)
                if not self.resume.is_set():
                    self.resume.wait(0.3)
                    continue
                if seg is None or seg[0] > seg[1]:
                    if seg is not None:
                        seg[2] = False
                    seg = t.take()
                    if seg is None:
                        return
                proxy = None
                try:
                    proxy = self._route(f, shy)
                    if proxy is Ellipsis:      # limit bez proxy: czekam
                        self._nap(2, lambda: self._alive(f))
                        continue
                    before = seg[0]
                    self._fetch(t, seg, proxy)
                    n = 0 if seg[0] > before else n
                    shy.clear()
                    continue
                except ApiError as ex:
                    if ex.code == -17:
                        self._quota(proxy, 0)
                        continue
                    if ex.code in DEAD or n >= 6:
                        t.fail = ex
                        return
                except OSError as ex:
                    if getattr(ex, "errno", 0) == 28 or getattr(ex, "winerror", 0) in (39, 112):
                        raise NoSpace from ex
                    if isinstance(ex, (PermissionError, FileNotFoundError)):
                        raise
                    if proxy is not None:
                        shy.add(proxy.key())
                        if not isinstance(ex, TimeoutError):
                            self.banned[proxy.key()] = time.monotonic() + 300
                        continue
                except (self.net.ProxyDead, self.net.ProxyFail):
                    if proxy is not None:
                        self.banned[proxy.key()] = time.monotonic() + 300
                        continue
                except Stop:
                    raise
                except Exception:  # noqa: BLE001 – http.client: urwana odpowiedź itp.
                    if proxy is not None:
                        self.banned[proxy.key()] = time.monotonic() + 300
                        continue
                n += 1
                self._nap(min(30, 2 ** min(n, 5)) * random.uniform(0.5, 1), lambda: self._alive(f))
        except Stop:
            pass
        except Exception as ex:  # noqa: BLE001
            t.fail = t.fail or ex
        finally:
            if seg is not None:
                seg[2] = False

    def _url(self, t, proxy):
        """Adres pliku. Prosto idzie szyfrowanym połączeniem; przez proxy zwykłym (treść i tak jest zaszyfrowana)."""
        kind = "http" if proxy is not None else "https"
        with t.api_lock:
            if kind not in t.urls:
                job = t.f.job
                ask = {"a": "g", "g": 1}
                if kind == "https":
                    ask["ssl"] = 2
                info = parse_link(job.link)
                if info["folder"]:
                    ask["n"] = t.f.node
                    params = "&n=" + info["id"]
                else:
                    ask["p"] = info["id"]
                    params = ""
                r = self.api(ask, params, alive=lambda: self._alive(t.f))
                if r.get("e"):
                    raise ApiError(r["e"])
                if not str(r.get("g") or "").startswith("http"):
                    raise ApiError(-18)
                if int(r.get("s") or t.f.size) != t.f.size:
                    raise Damaged("mega ma teraz inną wersję tego pliku")
                t.urls[kind] = r["g"]
            return kind, t.urls[kind]

    def _fetch(self, t, seg, proxy):
        f = t.f
        kind, base = self._url(t, proxy)
        pos, end = seg[0], seg[1]
        timeout = 20 if proxy is None else 10
        conn, target, headers, raw = self.net.open_conn(proxy, "%s/%d-%d" % (base, pos, end), timeout)
        try:
            conn.request("GET", target, headers=headers)
            r = conn.getresponse()
            if r.status == 509:
                self._quota(proxy, r.getheader("X-MEGA-Time-Left"))
                return
            if r.status in (403, 404):  # adres wygasł: biorę nowy
                with t.api_lock:
                    if t.urls.get(kind) == base:
                        del t.urls[kind]
            if r.status not in (200, 206):
                raise OSError("mega: HTTP %d" % r.status)
            size = r.getheader("Content-Length")
            if (size and int(size) != end - pos + 1) or "text/html" in (r.getheader("Content-Type") or "").lower():
                raise self.net.ProxyFail("to nie jest treść pliku") if proxy else OSError("mega: nie ta odpowiedź")
            if proxy is None and self.quota_until:
                self._quota_over()
            raw.settimeout(timeout * 2 if proxy is None else timeout)
            dec = Cipher(algorithms.AES(t.key), modes.CTR(t.nonce + (pos // 16).to_bytes(8, "big"))).decryptor()
            dec.update(bytes(pos % 16))
            with open(t.part, "r+b", buffering=0) as out:
                out.seek(pos)
                while True:
                    self._alive(f)
                    if t.fail or not self.resume.is_set():
                        return
                    data = r.read1(65536)
                    if not data:
                        if seg[0] <= seg[1]:
                            raise OSError("połączenie urwane w połowie")
                        return
                    data = dec.update(data)
                    with t.lock:
                        room = seg[1] - seg[0] + 1     # koniec mógł się cofnąć, gdy inny wątek wziął połowę
                    data = data[:room]
                    out.write(data)
                    with t.lock:
                        seg[0] += len(data)
                    with self.lock:
                        f.done += len(data)
                        self.bytes += len(data)
                    t.moved = self.progress_at = time.monotonic()
                    f.note = ""
                    if seg[0] > seg[1]:
                        return
        finally:
            conn.close()
            raw.close()

    # ---- limit transferu i proxy
    def _quota(self, proxy, left):
        try:
            left = int(left or 0)
        except ValueError:
            left = 0
        left = max(60, min(left or 3600, 6 * 3600))
        if proxy is not None:           # limit ma ten adres proxy, nie my
            self.banned[proxy.key()] = time.monotonic() + left
            return
        with self.lock:
            fresh = time.monotonic() >= self.quota_until
            self.quota_until = time.monotonic() + left
            self.quota_probe = time.monotonic()
        if fresh:
            how = "pobieram dalej przez SmartProxy" if self._pool() else "wznowię sam, gdy minie (ok. %d min)" % (left // 60)
            self.note("info", "limit transferu mega wyczerpany — " + how)

    def _quota_over(self):
        with self.lock:
            if not self.quota_until:
                return
            self.quota_until = 0.0
        self.note("info", "limit transferu mega minął — pobieram zwykłym połączeniem")

    def _pool(self):
        return self.proxies if self.proxy_ok else []

    def _route(self, f, shy):
        """None = prosto, proxy = przez nie, Ellipsis = poczekaj (limit, a proxy brak albo wszystkie odpadły)."""
        now = time.monotonic()
        if now >= self.quota_until:
            return None
        pool = self._pool()
        with self.lock:
            # co jakiś czas jedno połączenie sprawdza, czy limit już minął (np. po zmianie IP)
            if now - self.quota_probe > (300 if pool else 60):
                self.quota_probe = now
                return None
        good = [p for p in pool if self.banned.get(p.key(), 0) < now]
        fresh = [p for p in good if p.key() not in shy]
        if not fresh and good:
            shy.clear()
            fresh = good
        if fresh:
            f.note = "przez SmartProxy"
            return random.choice(fresh)
        f.note = "limit mega, wznowię za ok. %d min" % max(1, (self.quota_until - now) // 60)
        return Ellipsis

    def _proxy_file(self):
        return self.data / "smartproxy.txt"

    def _load_proxies(self, extra=()):
        try:
            self.proxy_text = self._proxy_file().read_text(encoding="utf-8")
        except OSError:
            pass
        items, seen = [], set()
        for line in [*self.proxy_text.splitlines(), *extra]:
            p = self.net.parse_proxy(line)
            if p is None:
                continue
            p = p if p.kind else p.with_kind("http")
            if p.key() not in seen:
                seen.add(p.key())
                items.append(p)
        self.proxies = items

    def _refresh_lists(self):
        """Linie "#http..." to adresy list proxy; odświeżam je co godzinę."""
        extra = []
        for line in self.proxy_text.splitlines():
            if re.match(r"#\s*https?://", line):
                try:
                    with urllib.request.urlopen(line.lstrip("# ").strip(), timeout=20) as r:
                        extra += r.read(5_000_000).decode("utf-8", "replace").splitlines()
                except (OSError, ValueError):
                    pass
        self._load_proxies(extra)

    def set_proxies(self, text):
        good = [ln.strip() for ln in text.splitlines() if self.net.parse_proxy(ln)]
        if not good:
            return {"ok": False, "error": "brak poprawnych proxy — lista SmartProxy zostaje bez zmian"}
        old = self.proxy_text
        keep = [ln.strip() for ln in old.splitlines() if ln.strip().startswith("#")]
        try:
            self._proxy_file().write_text("\n".join(keep + list(dict.fromkeys(good))), encoding="utf-8")
        except OSError as ex:
            return {"ok": False, "error": self.net.describe(ex)}
        self.banned.clear()
        self.proxy_at = 0.0
        self._load_proxies()
        return dict(self.proxy_state(), previous=old)

    def proxy_state(self):
        return {"ok": True, "enabled": self.proxy_ok, "count": len(self.proxies)}

    # ---- polecenia z panelu
    def request(self, path, method="GET", body=""):
        """Te same polecenia i odpowiedzi, które panel zna od dawna."""
        u = urllib.parse.urlsplit(path)
        q = dict(urllib.parse.parse_qsl(u.query, keep_blank_values=True))
        f = getattr(self, "r_" + u.path.strip("/"), None)
        return f(q, method, body) if f else {"ok": False, "error": "not found"}

    def busy(self):
        """Czy coś się teraz pobiera (wstrzymane się nie liczy: po ponownym starcie zostaje wstrzymane)."""
        return self.resume.is_set() and any(j.state == "run" for j in list(self.jobs))

    def r_ping(self, _q, _m, _b):
        return {"ok": True, "app": "MegaBypass", "ready": True, "visible": False, "defaultPath": self.default_dir}

    def r_add(self, q, _m, body):
        links = list(dict.fromkeys(re.findall(r"(?:https?://)?mega(?:\.co)?\.nz/(?:(?:embed/?)?(?:#F?!|file/|folder/)|embed/)[^\s\"'<>]+", body, re.I)))
        if not links:
            return {"ok": False, "error": "brak linków mega"}
        base = (q.get("path") or "").strip() or self.default_dir
        series = (q.get("anime") or "").strip()
        if re.search(r'[<>:"/\\|?*\x00-\x1f]', series):
            return {"ok": False, "error": "niedozwolone znaki w nazwie serii"}
        if not os.path.isabs(base):
            return {"ok": False, "error": "folder musi być pełną ścieżką: " + base}
        try:
            os.makedirs(base, exist_ok=True)
        except OSError as ex:
            return {"ok": False, "error": "nie mogę utworzyć folderu %s (%s)" % (base, ex.strerror or ex)}
        ints = lambda s: [int(x) for x in re.findall(r"\d{1,6}", s or "")]  # noqa: E731
        eps, skip = ints(q.get("ep")), ints(q.get("skip"))
        sort = [] if series else [o for o in so.OPTIONS if o in (q.get("sort") or "").split(",")]
        if len(sort) == len(so.OPTIONS):
            try:
                so.migrate_old(base, self._numbers)
            except OSError:
                pass  # stary układ poprawię następnym razem
        ids = []
        with self.lock:
            for i, link in enumerate(links):
                jid = "%s-%d" % (time.strftime("%Y%m%d-%H%M%S"), self._id())
                self.jobs.append(Job(jid, link, os.path.normpath(base), sort, series, eps[i] if i < len(eps) else 0, skip, self.names(), so.formats_of(q.get("del")), (ints(q.get("start")) or [0])[0]))
                ids.append(jid)
        self.save()
        self.resume.set()
        return {"ok": True, "added": len(links), "jobs": ids}

    def r_control(self, q, _m, _b):
        if q.get("do") == "pause":
            self.resume.clear()
        elif q.get("do") == "resume":
            self.resume.set()
        return {"ok": True}

    def active(self):
        """Co się teraz naprawdę pobiera, dla wolno.py."""
        if not self.resume.is_set():
            return []
        proxy = bool(self.proxy_ok and self.quota_until)
        with self.lock:
            return [{"id": f.id, "group": "mega", "done": f.done, "proxy": proxy} for j in self.jobs if j.state == "run" for f in j.files
                    if f.live and not f.note and f.state != "err"]

    def r_downloads(self, _q, _m, _b):
        paused = not self.resume.is_set()
        with self.lock:
            jobs = list(self.jobs)
            files = [f for j in jobs if j.state == "run" for f in j.files]
            live = [f for f in files if f.live or f.state == "err"]
            wait = sum(f.state == "wait" and not f.live for f in files)
            left = sum(f.size - f.done for f in files if f.state not in ("done", "skip"))
            items = [{"id": f.id, "name": os.path.basename(f.path), "size": f.size, "done": f.done,
                      "state": "err" if f.state == "err" else "pause" if paused else "run", "status": f.note,
                      "speed": f.note or fmt(f.speed, "/s"), "path": os.path.dirname(f.path), "file": f.path + ".mctemp", "error": f.error, "slow": self.slow_why(f.id)}
                     for f in live[:12]]
            speed = 0 if paused or not live else self.speed
            eta = ""
            if speed > 1024 and left > 0:
                s = int(left / speed)
                eta = "%d:%02d:%02d" % (s // 3600, s // 60 % 60, s % 60) if s < 360000 else ""
            return {"ok": True, "paused": paused, "speed": fmt(speed, "/s") if speed else "", "eta": eta, "status": "", "items": items,
                    "preparing": sum(j.state == "run" and not j.ready for j in jobs), "waiting": wait, "prepping": 0,
                    "errors": sum(f.state == "err" for f in files), "stats": dict(self.stats), "skipped": dict(self.skipped),
                    "notices": list(self.notices), "recent": list(self.recent),
                    "jobs": [{"id": j.id, "state": j.state, "number": j.number, "photos": j.photos, "videos": j.videos, "removed": j.removed,
                              "series": j.series or None, "from": j.first, "to": j.last, "error": j.error, "name": self._name(j)} for j in jobs]}

    @staticmethod
    def _name(job):
        """Co to za link: nazwa pliku albo głównego folderu."""
        return job.files[0].rel.split("/")[0] if job.files else ""

    def r_smartproxy(self, _q, method, body):
        return self.set_proxies(body) if method == "POST" else self.proxy_state()

    def _busy_dirs(self):
        return [j.staging for j in self.jobs if j.state == "run" and j.staging]

    def r_sortscan(self, q, _m, _b, run=False):
        try:
            return so.manual_sort((q.get("dir") or "").strip(), run, self._busy_dirs(), self._numbers, self.names(), so.formats_of(q.get("del")))
        except OSError as ex:
            return {"ok": False, "error": self.net.describe(ex)}

    def r_sortrun(self, q, m, b):
        return self.r_sortscan(q, m, b, True)

    def r_reset(self, _q, _m, _b):
        """Koniec wszystkiego, co się pobiera. Gotowe odcinki i to, co już rozłożone, zostaje."""
        with self.lock:
            old, self.jobs = [j for j in self.jobs if j.state == "run"], []
            for j in old:
                j.state = "reset"
                for f in j.files:
                    f.cancel.set()
            self.stats = dict.fromkeys(self.stats, 0)
            self.skipped = {"total": 0, "dead": 0, "reason": ""}
        self.save()
        self.resume.set()
        end = time.monotonic() + 15
        while time.monotonic() < end and any(f.live for j in old for f in j.files):
            time.sleep(0.1)
        for j in old:
            if j.series and j.ready:
                try:
                    so.finish_series(j, self.episode_of, [], self._moved)
                except OSError:
                    continue  # gotowy odcinek ważniejszy niż porządek: folder zostaje
            if j.staging:
                so.delete_tree(j.staging)
                so.rmdir(os.path.dirname(j.staging))
            else:
                for f in j.files:
                    for p in (f.path + ".mctemp", f.path + ".mctemp.chunk"):
                        if f.path and os.path.exists(p):
                            try:
                                os.remove(p)
                            except OSError:
                                pass
        return {"ok": True}

    def close(self, wait=4):
        """Wyjście: połączenia stają, a postęp każdego pliku jest zapisany."""
        if self.stopping.is_set():
            return
        self.stopping.set()
        self.resume.set()
        end = time.monotonic() + wait
        while time.monotonic() < end and any(f.live for j in self.jobs for f in j.files):
            time.sleep(0.05)
        self.save()
