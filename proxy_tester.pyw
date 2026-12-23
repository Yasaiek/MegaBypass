#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Tester proxy MEGA
=================
Sprawdza listę proxy pod kątem MEGA:
  1. czy przez proxy da się dogadać z API MEGA (g.api.mega.co.nz),
  2. czy proxy w ogóle pobiera dane z serwerów plików MEGA,
  3. z jaką prędkością pobiera (prawdziwy kawałek prawdziwego pliku).

Potrzebny jest dowolny PUBLICZNY link MEGA (plik albo folder) jako plik testowy.
Nic nie jest zapisywane na dysk - pobrane bajty są od razu wyrzucane.

Sama biblioteka standardowa Pythona (bez pip install). Obsługa: HTTP, SOCKS5, SOCKS4.
"""

import base64
import hashlib
import http.client
import json
import os
import queue
import random
import re
import socket
import ssl
import sys
import threading
import time
import urllib.parse
import urllib.request

try:
    import tkinter as tk
    from tkinter import ttk, filedialog, messagebox, simpledialog
except Exception:  # brak tkintera - sam silnik dalej da się zaimportować
    tk = None

APP_NAME = "Tester proxy MEGA"
API_URL = "https://g.api.mega.co.nz/cs"
UA = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
CTX = ssl.create_default_context()
PROBE_BYTES = 16 * 1024          # mały kawałek: "czy w ogóle pobiera"
CFG_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                        "proxy_tester_config.json")

DEFAULTS = {
    "link": "", "proxies": "", "kind": "Auto",
    "threads": 20, "timeout": 10, "seconds": 8, "max_mb": 8,
    "min_kbs": 250, "speed_slots": 3,
    "ssl": False, "baseline": True, "api": True, "fmt": "MegaBasterd",
}

MEGA_ERRORS = {
    -2: "złe argumenty", -3: "serwer zajęty (EAGAIN)", -4: "rate limit",
    -6: "za dużo połączeń z tego IP", -9: "plik/folder nie istnieje",
    -11: "brak dostępu", -14: "zły klucz", -16: "link zablokowany",
    -17: "limit transferu (EOVERQUOTA)", -18: "plik chwilowo niedostępny",
}


# ───────────────────────────── wyjątki ─────────────────────────────

class ProxyDead(Exception):
    """Nie da się nawet połączyć (TCP) z proxy."""


class ProxyFail(Exception):
    """Proxy odpowiada, ale odrzuca / psuje połączenie (handshake, CONNECT, SSL)."""

    def __init__(self, msg, spoke=False):
        super().__init__(msg)
        self.spoke = spoke          # True: to na pewno proxy tego typu, tylko odmawia


class MegaError(Exception):
    pass


def describe(e):
    if isinstance(e, (ProxyDead, ProxyFail, MegaError)):
        return str(e)
    if isinstance(e, (socket.timeout, TimeoutError)):
        return "timeout"
    if isinstance(e, ssl.SSLCertVerificationError):
        return "zły certyfikat (proxy podmienia SSL)"
    if isinstance(e, ssl.SSLError):
        return "błąd SSL"
    if isinstance(e, http.client.RemoteDisconnected):
        return "proxy zerwało połączenie"
    if isinstance(e, http.client.HTTPException):
        return "śmieci zamiast odpowiedzi HTTP"
    if isinstance(e, ConnectionResetError):
        return "połączenie zresetowane"
    if isinstance(e, OSError):
        return e.strerror or str(e) or "błąd sieci"
    return "%s: %s" % (type(e).__name__, e)


# ───────────────────────────── proxy ─────────────────────────────

class Proxy:
    __slots__ = ("kind", "host", "port", "user", "password", "source")

    def __init__(self, kind, host, port, user=None, password=None, source=""):
        self.kind = kind            # "http" | "socks5" | "socks4" | None (auto)
        self.host = host
        self.port = port
        self.user = user
        self.password = password
        self.source = source        # z którego pliku przyszło (do kolumny "Plik")

    def with_kind(self, kind):
        return Proxy(kind, self.host, self.port, self.user, self.password, self.source)

    def key(self):
        return (self.kind, self.host.lower(), self.port, self.user)

    def label(self):
        return "%s:%d" % (self.host, self.port)

    # formaty zapisu
    def as_megabasterd(self):
        s = ("*" if (self.kind or "").startswith("socks") else "") + self.label()
        if self.user:
            b = lambda t: base64.b64encode((t or "").encode()).decode()
            s += "@%s:%s" % (b(self.user), b(self.password))
        return s

    def as_plain(self):
        s = self.label()
        if self.user:
            s += ":%s:%s" % (self.user, self.password or "")
        return s

    def as_url(self):
        auth = ""
        if self.user:
            q = lambda t: urllib.parse.quote(t or "", safe="")
            auth = "%s:%s@" % (q(self.user), q(self.password))
        return "%s://%s%s" % (self.kind or "http", auth, self.label())


_HOSTPORT = re.compile(r"^([A-Za-z0-9._-]+):(\d{1,5})$")
_IPPORT = re.compile(r"^\d{1,3}(\.\d{1,3}){3}:\d{1,5}$")
_SCHEMES = {"http": "http", "https": "http", "socks": "socks5", "socks5": "socks5",
            "socks5h": "socks5", "socks4": "socks4", "socks4a": "socks4"}


def _b64try(t):
    try:
        return base64.b64decode(t + "=" * (-len(t) % 4), validate=True).decode("utf-8")
    except Exception:
        return t


def parse_proxy(line, default_kind=None):
    """Jedna linia -> Proxy albo None. Rozumie m.in.:
       ip:port | ip:port:user:pass | user:pass@ip:port | typ://... | ip port
       oraz format MegaBasterd:  [*]ip:port[@user_b64:pass_b64]   (* = SOCKS)"""
    s = line.strip().lstrip("\ufeff")
    if not s or s[0] in "#;" or s.startswith("//"):
        return None
    kind = default_kind
    if s.startswith("*"):
        kind, s = "socks5", s[1:].strip()
    m = re.match(r"^([A-Za-z0-9]+)://(.*)$", s)
    if m:
        kind = _SCHEMES.get(m.group(1).lower())
        if not kind:
            return None
        s = m.group(2)
    s = s.rstrip("/")
    m = re.match(r"^(\d{1,3}(?:\.\d{1,3}){3})[\s,;|]+(\d{2,5})(?:\D.*)?$", s)
    if m:                               # "ip port" skopiowane z tabelki
        s = m.group(1) + ":" + m.group(2)
    else:
        s = s.split()[0] if s.split() else ""
    user = password = None
    if "@" in s:
        left, right = s.rsplit("@", 1)
        if _HOSTPORT.match(right) and not (_IPPORT.match(left) and not _IPPORT.match(right)):
            hp, creds, b64 = right, left, False
        elif _HOSTPORT.match(left):     # MegaBasterd: ip:port@b64:b64
            hp, creds, b64 = left, right, True
        else:
            return None
        user, _, password = creds.partition(":")
        if b64:
            user, password = _b64try(user), _b64try(password)
    else:
        parts = s.split(":")
        if len(parts) == 2:
            hp = s
        elif len(parts) == 4 and parts[1].isdigit():
            hp, user, password = parts[0] + ":" + parts[1], parts[2], parts[3]
        elif len(parts) == 4 and parts[3].isdigit():
            hp, user, password = parts[2] + ":" + parts[3], parts[0], parts[1]
        else:
            return None
    m = _HOSTPORT.match(hp)
    if not m or not (0 < int(m.group(2)) < 65536):
        return None
    return Proxy(kind, m.group(1), int(m.group(2)), user or None, password or None)


_SRC_LINE = re.compile(r"^#\s*plik:\s*(.*)$", re.I)


def parse_proxy_list(text, default_kind=None):
    """-> (lista Proxy bez duplikatów, ile linii nieczytelnych).
       Linia "# plik: nazwa.txt" oznacza, że kolejne proxy pochodzą z tego pliku."""
    out, seen, bad, src = [], set(), 0, ""
    for line in text.splitlines():
        line = line.strip()
        m = _SRC_LINE.match(line)
        if m:
            src = m.group(1).strip()
            continue
        if not line or line[0] in "#;":
            continue
        p = parse_proxy(line, default_kind)
        if p is None:
            bad += 1
        elif p.key() not in seen:
            seen.add(p.key())
            p.source = src
            out.append(p)
    return out, bad


def read_proxy_files(paths):
    """Kilka plików .txt -> jeden tekst z nagłówkami "# plik: ...". Zwraca (tekst, błędy)."""
    chunks, errors = [], []
    for path in paths:
        try:
            with open(path, encoding="utf-8", errors="replace") as f:
                body = f.read().strip()
        except OSError as e:
            errors.append("%s (%s)" % (os.path.basename(path), e.strerror or e))
            continue
        chunks.append("# plik: %s\n%s" % (os.path.basename(path), body))
    return "\n\n".join(chunks), errors


# ───────────────────────────── gniazda / tunele ─────────────────────────────

def _tcp(host, port, timeout):
    try:
        return socket.create_connection((host, port), timeout=timeout)
    except (socket.timeout, TimeoutError):
        raise ProxyDead("nie odpowiada (timeout)")
    except ConnectionRefusedError:
        raise ProxyDead("odmowa połączenia")
    except OSError as e:
        raise ProxyDead("brak połączenia (%s)" % (e.strerror or e))


def _recv_exact(sock, n):
    buf = b""
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            raise ProxyFail("proxy zerwało połączenie")
        buf += chunk
    return buf


def _http_connect(sock, proxy, host, port):
    req = "CONNECT %s:%d HTTP/1.1\r\nHost: %s:%d\r\n" % (host, port, host, port)
    if proxy.user:
        req += "Proxy-Authorization: %s\r\n" % _basic(proxy)
    sock.sendall((req + "\r\n").encode())
    head = b""
    while b"\r\n\r\n" not in head:
        c = sock.recv(1)
        if not c:
            raise ProxyFail("proxy zerwało połączenie przy CONNECT")
        head += c
        if len(head) > 16384:
            raise ProxyFail("zła odpowiedź na CONNECT")
    m = re.match(rb"HTTP/\d\.\d\s+(\d{3})", head)
    if not m:
        raise ProxyFail("to nie jest proxy HTTP")
    code = int(m.group(1))
    if code == 407:
        raise ProxyFail("proxy wymaga logowania (407)", True)
    if code != 200:
        raise ProxyFail("proxy odrzuca CONNECT (%d)" % code, True)


def _socks5(sock, proxy, host, port):
    methods = b"\x00\x02" if proxy.user else b"\x00"
    sock.sendall(b"\x05" + bytes([len(methods)]) + methods)
    ver, method = _recv_exact(sock, 2)
    if ver != 5:
        raise ProxyFail("to nie jest SOCKS5")
    if method == 2:
        u = (proxy.user or "").encode()[:255]
        p = (proxy.password or "").encode()[:255]
        sock.sendall(b"\x01" + bytes([len(u)]) + u + bytes([len(p)]) + p)
        if _recv_exact(sock, 2)[1] != 0:
            raise ProxyFail("SOCKS5: zły login/hasło", True)
    elif method != 0:
        raise ProxyFail("SOCKS5: wymaga logowania", True)
    h = host.encode("idna")
    sock.sendall(b"\x05\x01\x00\x03" + bytes([len(h)]) + h + port.to_bytes(2, "big"))
    rep = _recv_exact(sock, 4)
    if rep[1] != 0:
        raise ProxyFail("SOCKS5 odmawia połączenia (kod %d)" % rep[1], True)
    if rep[3] == 1:
        _recv_exact(sock, 6)
    elif rep[3] == 4:
        _recv_exact(sock, 18)
    elif rep[3] == 3:
        _recv_exact(sock, _recv_exact(sock, 1)[0] + 2)


_dns_cache = {}


def _socks4(sock, proxy, host, port):
    ip = _dns_cache.get(host)
    if ip is None:
        try:
            ip = _dns_cache[host] = socket.gethostbyname(host)
        except OSError:
            raise ProxyFail("DNS: nie znam %s" % host)
    sock.sendall(b"\x04\x01" + port.to_bytes(2, "big") + socket.inet_aton(ip)
                 + (proxy.user or "").encode() + b"\x00")
    rep = _recv_exact(sock, 8)
    if rep[0] != 0 or rep[1] != 0x5A:
        raise ProxyFail("SOCKS4 odmawia połączenia")


def _basic(proxy):
    raw = "%s:%s" % (proxy.user or "", proxy.password or "")
    return "Basic " + base64.b64encode(raw.encode()).decode()


def open_socket(proxy, host, port, timeout, tunnel):
    """Gniazdo do host:port - bezpośrednio albo przez proxy."""
    if proxy is None:
        return _tcp(host, port, timeout)
    sock = _tcp(proxy.host, proxy.port, timeout)
    try:
        if proxy.kind == "socks5":
            _socks5(sock, proxy, host, port)
        elif proxy.kind == "socks4":
            _socks4(sock, proxy, host, port)
        elif tunnel:
            _http_connect(sock, proxy, host, port)
        return sock
    except ProxyFail:
        sock.close()
        raise
    except Exception as e:
        sock.close()
        raise ProxyFail("handshake: " + describe(e))


class _Conn(http.client.HTTPConnection):
    """http.client na gotowym (już stunelowanym) gnieździe."""

    def __init__(self, host, port, sock, timeout):
        super().__init__(host, port, timeout=timeout)
        self.sock = sock


def open_conn(proxy, url, timeout):
    """-> (conn, target, headers, raw_socket)"""
    u = urllib.parse.urlsplit(url)
    https = u.scheme == "https"
    host = u.hostname
    port = u.port or (443 if https else 80)
    path = (u.path or "/") + ("?" + u.query if u.query else "")
    headers = {"Host": host if port in (80, 443) else "%s:%d" % (host, port),
               "User-Agent": UA, "Accept": "*/*", "Connection": "close"}
    sock = open_socket(proxy, host, port, timeout, tunnel=https)
    if https:
        try:
            sock = CTX.wrap_socket(sock, server_hostname=host)
        except Exception as e:
            sock.close()
            raise ProxyFail(describe(e))
    target = path
    if proxy is not None and proxy.kind == "http" and not https:
        target = url                     # zwykłe HTTP przez proxy: pełny URL
        if proxy.user:
            headers["Proxy-Authorization"] = _basic(proxy)
    return _Conn(host, port, sock, timeout), target, headers, sock


# ───────────────────────────── MEGA ─────────────────────────────

_hc_lock = threading.Lock()


def solve_hashcash(challenge, budget=25.0, stop=None):
    """MEGA czasem odpowiada 402 + X-Hashcash (proof-of-work). Zwraca nagłówek z rozwiązaniem
       albo None, gdy się nie udało w zadanym czasie."""
    try:
        ver, easiness, _ts, token = challenge.strip().split(":")
        if ver != "1":
            return None
        easiness = int(easiness)
        tok = base64.urlsafe_b64decode(token + "=" * (-len(token) % 4))
    except Exception:
        return None
    if len(tok) != 48:
        return None
    threshold = (((easiness & 63) << 1) + 1) << ((easiness >> 6) * 7 + 3)
    with _hc_lock:                       # jedno liczenie naraz - to żre CPU
        buf = bytearray(4) + tok * 262144
        t0, n = time.monotonic(), 0
        while time.monotonic() - t0 < budget:
            if stop is not None and stop.is_set():
                return None
            n += 1
            buf[0:4] = n.to_bytes(4, "big")
            if int.from_bytes(hashlib.sha256(buf).digest()[:4], "big") <= threshold:
                pref = base64.urlsafe_b64encode(bytes(buf[:4])).decode().rstrip("=")
                return "1:%s:%s" % (token, pref)
    return None


def api_request(proxy, payload, params, timeout, stop=None, limit=None):
    """Jedno zapytanie do API MEGA (opcjonalnie przez proxy). Zwraca pierwszy element odpowiedzi."""
    url = "%s?id=%d%s" % (API_URL, random.randint(1, 2 ** 31 - 1), params)
    body = json.dumps(payload, separators=(",", ":")).encode()
    stamp = None
    for attempt in (0, 1):
        conn, target, headers, raw = open_conn(proxy, url, timeout)
        try:
            headers["Content-Type"] = "application/json"
            if stamp:
                headers["X-Hashcash"] = stamp
            conn.request("POST", target, body=body, headers=headers)
            r = conn.getresponse()
            if r.status == 402 and r.getheader("X-Hashcash") and attempt == 0:
                stamp = solve_hashcash(r.getheader("X-Hashcash"), stop=stop)
                if not stamp:
                    raise MegaError("MEGA żąda hashcash (402) - nie udało się policzyć")
                continue
            if r.status == 407:
                raise ProxyFail("proxy wymaga logowania (407)")
            if r.status != 200:
                raise MegaError("API: HTTP %d" % r.status)
            data = r.read(limit) if limit else r.read()
        finally:
            conn.close()
            try:
                raw.close()
            except OSError:
                pass
        try:
            j = json.loads(data.decode("utf-8", "replace"))
        except ValueError:
            raise MegaError("API: odpowiedź to nie JSON (proxy podmienia treść?)")
        if isinstance(j, list) and j:
            j = j[0]
        if isinstance(j, int):
            raise MegaError("API: %s" % MEGA_ERRORS.get(j, "błąd %d" % j))
        if not isinstance(j, dict):
            raise MegaError("API: dziwna odpowiedź")
        return j
    raise MegaError("API: brak odpowiedzi")


def parse_mega_link(link):
    """-> ("file", handle, None) | ("folder", handle, node|None)"""
    link = link.strip()
    m = re.search(r"/folder/([\w-]{8})(?:#[\w-]*)?(?:/file/([\w-]{8}))?", link)
    if m:
        return "folder", m.group(1), m.group(2)
    m = re.search(r"/file/([\w-]{8})", link)
    if m:
        return "file", m.group(1), None
    m = re.search(r"#F!([\w-]{8})", link)
    if m:
        return "folder", m.group(1), None
    m = re.search(r"#!([\w-]{8})", link)
    if m:
        return "file", m.group(1), None
    raise MegaError("To nie wygląda na link MEGA (plik albo folder).")


class Target:
    def __init__(self, payload, params, size, url):
        self.payload, self.params, self.size, self.url = payload, params, size, url


def prepare_target(link, cfg, stop=None):
    """Bez proxy: ustala plik testowy, jego rozmiar i adres pobierania."""
    kind, handle, node = parse_mega_link(link)
    timeout = max(cfg["timeout"], 15)
    params = ""
    if kind == "folder":
        params = "&n=" + handle
        res = api_request(None, [{"a": "f", "c": 1, "r": 1, "ca": 1}], params, timeout, stop)
        files = [n for n in res.get("f", []) if n.get("t") == 0 and n.get("s", 0) > 0]
        if node:
            files = [n for n in files if n.get("h") == node]
        if not files:
            raise MegaError("W tym folderze nie ma żadnego pliku do testu.")
        payload = {"a": "g", "g": 1, "n": max(files, key=lambda n: n["s"])["h"]}
    else:
        payload = {"a": "g", "g": 1, "p": handle}
    if cfg.get("ssl"):
        payload["ssl"] = 2
    g = api_request(None, [payload], params, timeout, stop)
    if not g.get("g"):
        err = g.get("e")
        raise MegaError("MEGA nie dała adresu pobierania (%s)."
                        % MEGA_ERRORS.get(err, "błąd %s" % err))
    return Target(payload, params, int(g.get("s", 0)), g["g"])


def fetch_range(proxy, url, start, end, timeout, max_seconds, stop):
    """Pobiera bajty start..end pliku (dane lecą do kosza). Zwraca słownik z pomiarem."""
    t0 = time.monotonic()
    conn, target, headers, raw = open_conn(proxy, "%s/%d-%d" % (url, start, end), timeout)
    try:
        conn.request("GET", target, headers=headers)
        r = conn.getresponse()
        out = {"status": r.status, "ttfb": time.monotonic() - t0, "got": 0, "elapsed": 0.0,
               "expected": end - start + 1, "stalled": False, "broken": None,
               "ctype": (r.getheader("Content-Type") or "").lower(),
               "time_left": r.getheader("X-MEGA-Time-Left")}
        if r.status not in (200, 206):
            return out
        t1 = time.monotonic()
        deadline = t1 + max_seconds
        while out["got"] < out["expected"]:
            if stop is not None and stop.is_set():
                break
            left = deadline - time.monotonic()
            if left <= 0:
                break
            try:
                raw.settimeout(max(0.2, min(timeout, left)))
            except OSError:
                pass
            try:
                chunk = r.read1(65536)
            except (socket.timeout, TimeoutError):
                out["stalled"] = time.monotonic() < deadline - 0.1
                break
            except Exception as e:
                out["broken"] = describe(e)
                break
            if not chunk:
                break
            out["got"] += len(chunk)
        out["elapsed"] = time.monotonic() - t1
        return out
    finally:
        conn.close()
        try:
            raw.close()
        except OSError:
            pass


# ───────────────────────────── test jednego proxy ─────────────────────────────

class Result:
    def __init__(self, proxy):
        self.proxy = proxy
        self.api_ms = None
        self.api_err = None
        self.ttfb_ms = None
        self.speed = None           # bajty/s
        self.got = 0
        self.status = "dead"        # ok | slow | limit | error | dead | stop
        self.note = ""
        self.tcp_dead = False
        self.spoke = False          # proxy mówi tym protokołem (do trybu Auto)


def _test_kind(proxy, target, cfg, stop, sem):
    res = Result(proxy)
    timeout = cfg["timeout"]
    url = target.url

    # 1) API MEGA przez proxy
    if proxy is not None and cfg["api"]:
        t = time.monotonic()
        try:
            g = api_request(proxy, [target.payload], target.params, timeout, stop, limit=1 << 20)
            res.spoke = True
            if g.get("g"):
                url = g["g"]
                res.api_ms = (time.monotonic() - t) * 1000
            else:
                res.api_err = MEGA_ERRORS.get(g.get("e"), "brak adresu")
        except ProxyDead as e:
            res.tcp_dead, res.note = True, str(e)
            return res
        except MegaError as e:
            res.spoke = True
            res.api_err = str(e).replace("API: ", "")
        except ProxyFail as e:
            res.spoke = e.spoke
            if proxy.kind != "http":        # SOCKS: pobieranie padłoby identycznie
                res.note = str(e)
                return res
            res.api_err = str(e)
        except Exception as e:
            res.api_err = describe(e)
    if stop.is_set():
        res.status = "stop"
        return res

    def api_note(text):
        parts = [text] if text else []
        if res.api_err and res.api_err not in text:
            parts.append("API przez proxy: ✗ " + res.api_err)
        return "  ·  ".join(parts)

    # 2) czy w ogóle pobiera - mały kawałek
    probe = max(1, min(target.size, PROBE_BYTES))
    try:
        p = fetch_range(proxy, url, 0, probe - 1, timeout, timeout, stop)
    except ProxyDead as e:
        res.tcp_dead, res.note = True, str(e)
        return res
    except Exception as e:
        if res.api_ms is not None:
            res.status, res.note = "error", "API działa, ale pobieranie nie: " + describe(e)
        else:
            res.note = api_note(describe(e))
        return res
    res.spoke = True
    res.ttfb_ms = p["ttfb"] * 1000
    if p["status"] == 509:
        res.status = "limit"
        left = p["time_left"]
        res.note = api_note("limit transferu na tym IP"
                            + (" (reset za %s s)" % left if left and left.isdigit() else ""))
        return res
    if p["status"] not in (200, 206):
        extra = {407: " - proxy wymaga logowania", 403: " - proxy blokuje MEGA",
                 404: " - proxy nie przepuszcza", 502: " - proxy nie łączy się z MEGA",
                 503: " - proxy przeciążone"}.get(p["status"], "")
        res.status, res.note = "error", api_note("HTTP %d%s" % (p["status"], extra))
        return res
    if "text/html" in p["ctype"]:
        res.status, res.note = "error", api_note("proxy podmienia treść (strona HTML zamiast pliku)")
        return res
    if p["got"] < p["expected"]:
        res.status = "error"
        res.note = api_note("urwane pobieranie (%d z %d B)%s" % (
            p["got"], p["expected"], " - " + p["broken"] if p["broken"] else ""))
        return res
    res.got = p["got"]

    # 3) prędkość - większy kawałek, ograniczona liczba testów naraz
    want = min(target.size, int(cfg["max_mb"] * 1024 * 1024))
    if want <= probe * 4:
        res.status, res.note = "ok", api_note("pobiera (plik testowy za mały na pomiar prędkości)")
        return res
    while not sem.acquire(timeout=0.25):
        if stop.is_set():
            res.status = "stop"
            return res
    try:
        if stop.is_set():
            res.status = "stop"
            return res
        s = fetch_range(proxy, url, 0, want - 1, timeout, cfg["seconds"], stop)
    except Exception as e:
        res.status, res.note = "error", api_note("pierwszy kawałek OK, potem: " + describe(e))
        return res
    finally:
        sem.release()
    if s["status"] == 509:
        res.status, res.note = "limit", api_note("limit transferu na tym IP")
        return res
    if s["status"] not in (200, 206) or s["got"] == 0:
        res.status = "error"
        res.note = api_note("pierwszy kawałek OK, potem HTTP %d / 0 bajtów" % s["status"])
        return res
    res.got = s["got"]
    res.speed = s["got"] / max(s["elapsed"], 0.05)
    notes = []
    if s["stalled"]:
        notes.append("pobieranie stanęło w trakcie")
    if s["broken"]:
        notes.append("zerwane w trakcie (%s)" % s["broken"])
    if res.speed >= cfg["min_kbs"] * 1024 and not s["broken"]:
        res.status = "ok"
    else:
        res.status = "slow"
    res.note = api_note(", ".join(notes))
    return res


def sniff_kinds(proxy, timeout):
    """Tryb Auto: wysyła powitanie SOCKS5 i patrzy, co odpowie. Zwraca typy do sprawdzenia
       (od najbardziej prawdopodobnego). ProxyDead, gdy port w ogóle nie odpowiada."""
    sock = _tcp(proxy.host, proxy.port, timeout)
    try:
        sock.settimeout(min(timeout, 4))
        sock.sendall(b"\x05\x01\x00")
        reply = sock.recv(64)
    except OSError:
        reply = b""
    finally:
        sock.close()
    if reply[:1] == b"\x05":
        return ("socks5",)
    if reply[:4] == b"HTTP" or reply[:1] == b"<":
        return ("http",)
    return ("http", "socks4", "socks5")


def test_proxy(proxy, target, cfg, stop, sem):
    if proxy is None or proxy.kind:
        return _test_kind(proxy, target, cfg, stop, sem)
    try:
        kinds = sniff_kinds(proxy, cfg["timeout"])
    except ProxyDead as e:
        last = Result(proxy)
        last.tcp_dead, last.note = True, str(e)
        return last
    last = None
    for kind in kinds:                                  # tryb Auto
        last = _test_kind(proxy.with_kind(kind), target, cfg, stop, sem)
        if last.tcp_dead or last.spoke or stop.is_set():
            return last
    if len(kinds) == 1:
        return last
    last.proxy = proxy
    last.note = "nie gada ani po HTTP, ani po SOCKS (%s)" % (last.note or "brak odpowiedzi")
    return last


def run_all(link, proxies, cfg, stop, emit):
    """Wątek sterujący. emit(typ, dane) -> do GUI."""
    try:
        emit("status", "Pytam MEGA o plik testowy…")
        target = prepare_target(link, cfg, stop)
    except Exception as e:
        emit("fatal", describe(e))
        return
    emit("target", target.size)
    sem = threading.Semaphore(max(1, cfg["speed_slots"]))

    def safe(p):
        try:
            return test_proxy(p, target, cfg, stop, sem)
        except Exception as e:
            r = Result(p)
            r.status, r.note = "error", describe(e)
            return r

    if cfg["baseline"] and not stop.is_set():
        emit("status", "Test bez proxy (dla porównania)…")
        emit("result", safe(None))
    jobs = queue.Queue()
    for p in proxies:
        jobs.put(p)

    def worker():
        while not stop.is_set():
            try:
                p = jobs.get_nowait()
            except queue.Empty:
                return
            emit("result", safe(p))

    emit("status", "Testuję proxy…")
    threads = [threading.Thread(target=worker, daemon=True)
               for _ in range(max(1, min(cfg["threads"], len(proxies))))]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    emit("done", None)


# ───────────────────────────── formatowanie ─────────────────────────────

def fmt_speed(bps):
    if bps is None:
        return "–"
    kb = bps / 1024
    return "%.2f MB/s" % (kb / 1024) if kb >= 1024 else "%.0f KB/s" % kb


def fmt_size(n):
    if not n:
        return "–"
    if n >= 1 << 30:
        return "%.2f GB" % (n / (1 << 30))
    if n >= 1 << 20:
        return "%.1f MB" % (n / (1 << 20))
    return "%.0f KB" % (n / 1024)


STATUS = {  # status -> (napis, kolejność, kolor)
    "ok": ("OK", 0, "#4cc38a"),
    "slow": ("WOLNE", 1, "#e5c07b"),
    "limit": ("LIMIT 509", 2, "#e0915a"),
    "error": ("BŁĄD", 3, "#e06c75"),
    "dead": ("MARTWE", 4, "#7d8590"),
    "stop": ("PRZERWANE", 5, "#7d8590"),
}


# ───────────────────────────── GUI ─────────────────────────────

BG, PANEL, FIELD, FG, DIM, ACCENT = "#17181c", "#1f2127", "#272a31", "#e6e8ec", "#8b919c", "#5b8def"

COLS = [("proxy", "Proxy", 160, "w"), ("src", "Plik", 110, "w"), ("kind", "Typ", 74, "center"),
        ("api", "API", 62, "e"), ("ttfb", "Start", 62, "e"),
        ("speed", "Prędkość", 92, "e"), ("got", "Pobrano", 74, "e"),
        ("status", "Wynik", 88, "center"), ("note", "Uwagi", 240, "w")]


class App:
    def __init__(self, root):
        self.root = root
        self.q = queue.Queue()
        self.stop = threading.Event()
        self.running = False
        self.rows = {}              # iid -> (Result, klucze sortowania)
        self.total = 0
        self.sort_col, self.sort_rev = None, False
        self.cfg = dict(DEFAULTS)
        self._load_cfg()
        self._style()
        self._build()
        root.protocol("WM_DELETE_WINDOW", self._close)
        root.after(100, self._poll)

    # ── konfiguracja ──
    def _load_cfg(self):
        try:
            with open(CFG_PATH, encoding="utf-8") as f:
                data = json.load(f)
            for k in DEFAULTS:
                if k in data and isinstance(data[k], type(DEFAULTS[k])):
                    self.cfg[k] = data[k]
        except Exception:
            pass

    def _save_cfg(self):
        try:
            with open(CFG_PATH, "w", encoding="utf-8") as f:
                json.dump(self._read_cfg(strict=False), f, ensure_ascii=False, indent=1)
        except Exception:
            pass

    def _read_cfg(self, strict=True):
        c = {"link": self.v_link.get().strip(),
             "proxies": self.txt.get("1.0", "end").strip(),
             "kind": self.v_kind.get(), "fmt": self.v_fmt.get(),
             "ssl": bool(self.v_ssl.get()), "baseline": bool(self.v_base.get()),
             "api": bool(self.v_api.get())}
        limits = {"threads": (1, 200), "timeout": (2, 120), "seconds": (2, 120),
                  "max_mb": (1, 500), "min_kbs": (1, 1000000), "speed_slots": (1, 50)}
        for k, (lo, hi) in limits.items():
            try:
                c[k] = max(lo, min(hi, int(float(self.v_num[k].get().replace(",", ".")))))
            except ValueError:
                if strict:
                    raise ValueError(k)
                c[k] = DEFAULTS[k]
        return c

    # ── wygląd ──
    def _style(self):
        self.root.configure(bg=BG)
        st = ttk.Style()
        st.theme_use("clam")
        st.configure(".", background=BG, foreground=FG, fieldbackground=FIELD,
                     bordercolor=PANEL, lightcolor=PANEL, darkcolor=PANEL,
                     troughcolor=PANEL, focuscolor=ACCENT, font=("Segoe UI", 10))
        st.configure("TLabel", background=BG, foreground=FG)
        st.configure("Dim.TLabel", foreground=DIM)
        st.configure("TFrame", background=BG)
        st.configure("TCheckbutton", background=BG, foreground=FG)
        st.map("TCheckbutton", background=[("active", BG)],
               indicatorcolor=[("selected", ACCENT), ("!selected", FIELD)])
        st.configure("TButton", background=FIELD, foreground=FG, padding=(12, 6), borderwidth=0)
        st.map("TButton", background=[("disabled", PANEL), ("active", "#343842")],
               foreground=[("disabled", "#5a606b")])
        st.configure("Go.TButton", background=ACCENT, foreground="#ffffff",
                     font=("Segoe UI", 10, "bold"))
        st.map("Go.TButton", background=[("disabled", PANEL), ("active", "#7aa4f5")])
        st.configure("TEntry", fieldbackground=FIELD, foreground=FG, insertcolor=FG,
                     bordercolor="#343842", padding=4)
        st.configure("TCombobox", fieldbackground=FIELD, background=FIELD, foreground=FG,
                     arrowcolor=FG, bordercolor="#343842", padding=3)
        st.map("TCombobox", fieldbackground=[("readonly", FIELD)],
               foreground=[("readonly", FG)], selectbackground=[("readonly", FIELD)],
               selectforeground=[("readonly", FG)])
        st.configure("Treeview", background=PANEL, fieldbackground=PANEL, foreground=FG,
                     rowheight=26, borderwidth=0)
        st.map("Treeview", background=[("selected", "#33415c")],
               foreground=[("selected", "#ffffff")])
        st.configure("Treeview.Heading", background=FIELD, foreground=FG, relief="flat",
                     padding=(6, 5), font=("Segoe UI", 9, "bold"))
        st.map("Treeview.Heading", background=[("active", "#343842")])
        st.configure("Horizontal.TProgressbar", background=ACCENT, troughcolor=PANEL,
                     bordercolor=PANEL, lightcolor=ACCENT, darkcolor=ACCENT)
        for sbn in ("TScrollbar", "Vertical.TScrollbar"):
            st.configure(sbn, background="#3a3e48", troughcolor=PANEL, arrowcolor=DIM,
                         bordercolor=PANEL, lightcolor="#3a3e48", darkcolor="#3a3e48",
                         gripcount=0, arrowsize=13)
            st.map(sbn, background=[("active", "#4a4f5c"), ("disabled", PANEL)])
        self.root.option_add("*TCombobox*Listbox.background", FIELD)
        self.root.option_add("*TCombobox*Listbox.foreground", FG)
        self.root.option_add("*TCombobox*Listbox.selectBackground", ACCENT)

    def _build(self):
        r = self.root
        r.title(APP_NAME)
        r.geometry("1340x740")
        r.minsize(980, 560)
        pad = dict(padx=12)

        # link testowy
        top = ttk.Frame(r)
        top.pack(fill="x", pady=(12, 6), **pad)
        ttk.Label(top, text="Link testowy MEGA").pack(side="left")
        self.v_link = tk.StringVar(value=self.cfg["link"])
        ttk.Entry(top, textvariable=self.v_link).pack(side="left", fill="x", expand=True, padx=(10, 0))
        ttk.Label(r, style="Dim.TLabel",
                  text="Dowolny publiczny plik albo folder (z folderu bierze największy plik). "
                       "Najlepiej coś ≥ 20 MB. Nic nie ląduje na dysku.").pack(anchor="w", **pad)

        # ustawienia
        s = ttk.Frame(r)
        s.pack(fill="x", pady=(10, 4), **pad)
        self.v_kind = tk.StringVar(value=self.cfg["kind"])
        ttk.Label(s, text="Typ proxy").pack(side="left")
        ttk.Combobox(s, textvariable=self.v_kind, state="readonly", width=8,
                     values=["Auto", "HTTP", "SOCKS5", "SOCKS4"]).pack(side="left", padx=(6, 16))
        self.v_num = {}
        for key, label, w in (("threads", "Wątki", 4), ("timeout", "Timeout (s)", 4),
                              ("seconds", "Test prędkości (s)", 4), ("max_mb", "maks. MB", 4),
                              ("speed_slots", "Testów prędkości naraz", 3),
                              ("min_kbs", "OK od (KB/s)", 6)):
            ttk.Label(s, text=label).pack(side="left")
            v = tk.StringVar(value=str(self.cfg[key]))
            self.v_num[key] = v
            ttk.Entry(s, textvariable=v, width=w, justify="center").pack(side="left", padx=(6, 16))

        s2 = ttk.Frame(r)
        s2.pack(fill="x", pady=(2, 8), **pad)
        self.v_api = tk.IntVar(value=int(self.cfg["api"]))
        self.v_base = tk.IntVar(value=int(self.cfg["baseline"]))
        self.v_ssl = tk.IntVar(value=int(self.cfg["ssl"]))
        ttk.Checkbutton(s2, text="Sprawdzaj też API MEGA przez proxy",
                        variable=self.v_api).pack(side="left", padx=(0, 18))
        ttk.Checkbutton(s2, text="Najpierw test bez proxy (porównanie)",
                        variable=self.v_base).pack(side="left", padx=(0, 18))
        ttk.Checkbutton(s2, text="Pobieranie po HTTPS (jak „Force SSL”)",
                        variable=self.v_ssl).pack(side="left")

        # środek: lista proxy | wyniki
        mid = ttk.Frame(r)
        mid.pack(fill="both", expand=True, **pad)
        left = ttk.Frame(mid, width=310)
        left.pack(side="left", fill="y")
        left.pack_propagate(False)
        head = ttk.Frame(left)
        head.pack(fill="x")
        ttk.Label(head, text="Lista proxy").pack(side="left")
        self.l_count = ttk.Label(head, text="", style="Dim.TLabel")
        self.l_count.pack(side="right")
        ttk.Label(left, style="Dim.TLabel", wraplength=280, justify="left",
                  text="„Z plików” bierze kilka .txt naraz (duplikaty wylatują). Formaty: "
                       "ip:port · ip:port:login:hasło · login:hasło@ip:port · socks5://ip:port · "
                       "MegaBasterd (*ip:port)").pack(side="bottom", anchor="w", pady=(6, 0))
        lb = ttk.Frame(left)
        lb.pack(side="bottom", fill="x")
        for i, (text, cmd) in enumerate((("Z plików…", self._load_file), ("Z URL…", self._load_url),
                                         ("Wklej", self._paste), ("Wyczyść", self._clear))):
            ttk.Button(lb, text=text, command=cmd, padding=(6, 5)).grid(
                row=i // 2, column=i % 2, sticky="ew", padx=(0, 4), pady=(0, 4))
            lb.columnconfigure(i % 2, weight=1, uniform="b")
        box = ttk.Frame(left)
        box.pack(fill="both", expand=True, pady=(4, 6))
        self.txt = tk.Text(box, bg=PANEL, fg=FG, insertbackground=FG, relief="flat", wrap="none",
                           font=("Consolas", 10), undo=True, highlightthickness=1, width=10,
                           highlightbackground="#343842", highlightcolor=ACCENT, padx=6, pady=6)
        sb = ttk.Scrollbar(box, orient="vertical", command=self.txt.yview)
        self.txt.configure(yscrollcommand=sb.set)
        sb.pack(side="right", fill="y")
        self.txt.pack(side="left", fill="both", expand=True)
        self.txt.insert("1.0", self.cfg["proxies"])
        self.txt.bind("<<Modified>>", self._txt_changed)

        right = ttk.Frame(mid)
        right.pack(side="left", fill="both", expand=True, padx=(12, 0))
        self.tree = ttk.Treeview(right, columns=[c[0] for c in COLS], show="headings",
                                 selectmode="extended")
        for cid, title, width, anchor in COLS:
            self.tree.heading(cid, text=title, command=lambda c=cid: self._sort(c))
            self.tree.column(cid, width=width, anchor=anchor, stretch=(cid == "note"),
                             minwidth=50)
        for name, (_, _, color) in STATUS.items():
            self.tree.tag_configure(name, foreground=color)
        self.tree.tag_configure("base", background="#23262e")
        self.tree.bind("<<TreeviewSelect>>", self._row_selected)
        tsb = ttk.Scrollbar(right, orient="vertical", command=self.tree.yview)
        self.tree.configure(yscrollcommand=tsb.set)
        tsb.pack(side="right", fill="y")
        self.tree.pack(side="left", fill="both", expand=True)

        # dół
        bot = ttk.Frame(r)
        bot.pack(fill="x", pady=(10, 4), **pad)
        self.b_start = ttk.Button(bot, text="▶  Start", style="Go.TButton", command=self._start)
        self.b_start.pack(side="left")
        self.b_stop = ttk.Button(bot, text="■  Stop", command=self._stop, state="disabled")
        self.b_stop.pack(side="left", padx=(8, 24))
        self.b_save = ttk.Button(bot, text="Zapisz działające", command=self._save_ok)
        self.b_save.pack(side="left")
        self.b_copy = ttk.Button(bot, text="Kopiuj działające", command=self._copy_ok)
        self.b_copy.pack(side="left", padx=8)
        ttk.Label(bot, text="format").pack(side="left", padx=(8, 6))
        self.v_fmt = tk.StringVar(value=self.cfg["fmt"])
        ttk.Combobox(bot, textvariable=self.v_fmt, state="readonly", width=13,
                     values=["MegaBasterd", "ip:port", "typ://ip:port"]).pack(side="left")
        self.v_slow = tk.IntVar(value=0)
        ttk.Checkbutton(bot, text="też WOLNE", variable=self.v_slow).pack(side="left", padx=12)

        self.pb = ttk.Progressbar(r, mode="determinate")
        self.pb.pack(fill="x", pady=(6, 4), **pad)
        self.l_status = ttk.Label(r, text="Wklej link i listę proxy, potem Start.",
                                  style="Dim.TLabel")
        self.l_status.pack(anchor="w", pady=(0, 10), **pad)
        self._txt_changed()

    # ── lista proxy ──
    def _default_kind(self):
        return {"HTTP": "http", "SOCKS5": "socks5", "SOCKS4": "socks4"}.get(self.v_kind.get())

    def _txt_changed(self, _=None):
        self.txt.edit_modified(False)
        proxies, bad = parse_proxy_list(self.txt.get("1.0", "end"), None)
        files = len({p.source for p in proxies if p.source})
        self.l_count.configure(text="%d szt.%s%s" % (
            len(proxies), "  ·  %d plik." % files if files else "",
            "  ·  %d złych linii" % bad if bad else ""))

    def _append(self, text):
        cur = self.txt.get("1.0", "end").strip()
        self.txt.delete("1.0", "end")
        self.txt.insert("1.0", (cur + "\n" if cur else "") + text.strip() + "\n")

    def _load_file(self):
        paths = filedialog.askopenfilenames(
            title="Listy proxy - można zaznaczyć kilka plików naraz",
            filetypes=[("Tekst", "*.txt *.lst *.csv"), ("Wszystko", "*.*")])
        if paths:
            self.load_paths(list(paths))

    def load_paths(self, paths, replace=False):
        text, errors = read_proxy_files(paths)
        if replace:
            self.txt.delete("1.0", "end")
        if text:
            self._append(text)
        self.l_status.configure(text="Wczytano plików: %d z %d." % (len(paths) - len(errors), len(paths)))
        if errors:
            messagebox.showerror(APP_NAME, "Nie udało się otworzyć:\n" + "\n".join(errors))

    def _load_url(self):
        url = simpledialog.askstring(APP_NAME, "Adres listy proxy (zwykły tekst, jedno proxy na linię):",
                                     parent=self.root)
        if not url:
            return
        url = url.strip()
        if not re.match(r"^https?://", url):
            url = "http://" + url
        self.l_status.configure(text="Pobieram listę…")

        def work():
            try:
                req = urllib.request.Request(url, headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=20) as resp:
                    self.q.put(("list", resp.read(8 << 20).decode("utf-8", "replace")))
            except Exception as e:
                self.q.put(("listerr", describe(e)))

        threading.Thread(target=work, daemon=True).start()

    def _paste(self):
        try:
            self._append(self.root.clipboard_get())
        except tk.TclError:
            pass

    def _clear(self):
        self.txt.delete("1.0", "end")

    # ── start / stop ──
    def _start(self):
        if self.running:
            return
        try:
            cfg = self._read_cfg()
        except ValueError:
            messagebox.showerror(APP_NAME, "W ustawieniach jest coś, co nie jest liczbą.")
            return
        try:
            parse_mega_link(cfg["link"])
        except MegaError as e:
            messagebox.showerror(APP_NAME, str(e))
            return
        proxies, _ = parse_proxy_list(cfg["proxies"], self._default_kind())
        if not proxies and not cfg["baseline"]:
            messagebox.showerror(APP_NAME, "Lista proxy jest pusta.")
            return
        self._save_cfg()
        self.tree.delete(*self.tree.get_children())
        self.rows.clear()
        self.total = len(proxies) + (1 if cfg["baseline"] else 0)
        self.done = 0
        self.counts = dict.fromkeys(STATUS, 0)
        self.pb.configure(maximum=max(1, self.total), value=0)
        self.stop.clear()
        self.running = True
        self.phase = ""
        self.b_start.configure(state="disabled")
        self.b_stop.configure(state="normal")
        threading.Thread(target=run_all, daemon=True,
                         args=(cfg["link"], proxies, cfg, self.stop,
                               lambda kind, data: self.q.put((kind, data)))).start()

    def _stop(self):
        self.stop.set()
        self.b_stop.configure(state="disabled")
        self.l_status.configure(text="Zatrzymuję…")

    def _finish(self, text=None):
        self.running = False
        self.b_start.configure(state="normal")
        self.b_stop.configure(state="disabled")
        if text:
            self.l_status.configure(text=text)

    # ── zdarzenia z wątków ──
    def _poll(self):
        try:
            for _ in range(200):
                kind, data = self.q.get_nowait()
                if kind == "status":
                    self.phase = data
                    self._summary()
                elif kind == "target":
                    self.target_size = data
                    if data < 2 << 20:
                        self.phase = "Uwaga: plik testowy ma tylko %s - pomiar prędkości będzie mało dokładny." % fmt_size(data)
                elif kind == "result":
                    self._add_row(data)
                elif kind == "fatal":
                    self._finish("Nie wystartowało: " + data)
                    messagebox.showerror(APP_NAME, "Nie udało się przygotować testu:\n\n%s\n\n"
                                         "Sprawdź link i czy MEGA działa bez proxy." % data)
                elif kind == "done":
                    self.sort_col, self.sort_rev = None, False
                    self._resort()
                    self.phase = "Przerwane." if self.stop.is_set() else "Gotowe."
                    self._finish()
                    self._summary()
                elif kind == "list":
                    self._append(data)
                    self.l_status.configure(text="Lista wczytana.")
                elif kind == "listerr":
                    self.l_status.configure(text="Nie udało się pobrać listy: " + data)
        except queue.Empty:
            pass
        self.root.after(100, self._poll)

    def _summary(self):
        c = getattr(self, "counts", None)
        if not c:
            self.l_status.configure(text=self.phase)
            return
        self.l_status.configure(text="%s   %d / %d   ·   OK %d   ·   wolne %d   ·   limit %d   ·   "
                                "błąd %d   ·   martwe %d" % (
                                    self.phase, self.done, self.total, c["ok"], c["slow"],
                                    c["limit"], c["error"], c["dead"]))

    def _add_row(self, res):
        base = res.proxy is None
        if res.status == "stop":
            return
        label, rank, _ = STATUS[res.status]
        ms = lambda v: "–" if v is None else "%.0f ms" % v
        api = ms(res.api_ms) if res.api_ms is not None else ("✗" if res.api_err else "–")
        values = ("BEZ PROXY" if base else res.proxy.label(),
                  "" if base else res.proxy.source,
                  "–" if base else (res.proxy.kind or "?").upper(),
                  api, ms(res.ttfb_ms), fmt_speed(res.speed),
                  fmt_size(res.got) if res.got else "–", label, res.note)
        iid = self.tree.insert("", 0 if base else "end", values=values,
                               tags=(res.status,) + (("base",) if base else ()))
        self.rows[iid] = (res, {
            "proxy": values[0], "src": values[1].lower(), "kind": values[2],
            "api": res.api_ms if res.api_ms is not None else 1e12,
            "ttfb": res.ttfb_ms if res.ttfb_ms is not None else 1e12,
            "speed": -(res.speed or 0), "got": -res.got, "status": rank, "note": res.note})
        self.done += 1
        self.counts[res.status] += 1
        self.pb.configure(value=self.done)
        self._summary()

    def _row_selected(self, _=None):
        sel = self.tree.selection()             # pełna treść uwag zaznaczonego wiersza
        if len(sel) == 1 and sel[0] in self.rows:
            res = self.rows[sel[0]][0]
            name = "bez proxy" if res.proxy is None else res.proxy.label()
            self.l_status.configure(text="%s  →  %s%s" % (
                name, STATUS[res.status][0], "  ·  " + res.note if res.note else ""))

    # ── sortowanie ──
    def _sort(self, col):
        self.sort_rev = (not self.sort_rev) if self.sort_col == col else False
        self.sort_col = col
        self._resort()

    def _resort(self):
        def key(iid):
            res, k = self.rows[iid]
            if self.sort_col:
                return (k[self.sort_col],)
            return (k["status"], k["speed"], k["ttfb"])
        items = sorted(self.rows, key=key, reverse=self.sort_rev if self.sort_col else False)
        base = [i for i in items if self.rows[i][0].proxy is None]
        for pos, iid in enumerate(base + [i for i in items if i not in base]):
            self.tree.move(iid, "", pos)

    # ── eksport ──
    def _good(self):
        want = ("ok", "slow") if self.v_slow.get() else ("ok",)
        good = [r for r, _ in self.rows.values() if r.proxy is not None and r.status in want]
        good.sort(key=lambda r: -(r.speed or 0))
        fmt = self.v_fmt.get()
        f = {"MegaBasterd": Proxy.as_megabasterd, "ip:port": Proxy.as_plain}.get(fmt, Proxy.as_url)
        return [f(r.proxy) for r in good]

    def _save_ok(self):
        lines = self._good()
        if not lines:
            messagebox.showinfo(APP_NAME, "Nie ma (jeszcze) żadnego działającego proxy.")
            return
        path = filedialog.asksaveasfilename(title="Zapisz działające proxy", defaultextension=".txt",
                                            initialfile="proxy_dzialajace.txt",
                                            filetypes=[("Tekst", "*.txt")])
        if not path:
            return
        try:
            with open(path, "w", encoding="utf-8") as f:
                f.write("\n".join(lines) + "\n")
            self.l_status.configure(text="Zapisano %d proxy (od najszybszego): %s" % (len(lines), path))
        except OSError as e:
            messagebox.showerror(APP_NAME, "Nie mogę zapisać:\n%s" % e)

    def _copy_ok(self):
        lines = self._good()
        if not lines:
            messagebox.showinfo(APP_NAME, "Nie ma (jeszcze) żadnego działającego proxy.")
            return
        self.root.clipboard_clear()
        self.root.clipboard_append("\n".join(lines))
        self.l_status.configure(text="Skopiowano %d proxy (od najszybszego)." % len(lines))

    def _close(self):
        self.stop.set()
        self._save_cfg()
        self.root.destroy()


def main():
    if tk is None:
        print("Brak tkintera w tym Pythonie - zainstaluj Pythona z python.org (z zaznaczonym tcl/tk).")
        return 1
    try:                                    # ostre czcionki na Windows przy skalowaniu
        import ctypes
        ctypes.windll.shcore.SetProcessDpiAwareness(1)
    except Exception:
        pass
    root = tk.Tk()
    app = App(root)
    dropped = [a for a in sys.argv[1:] if os.path.isfile(a)]
    if dropped:                             # pliki przeciągnięte na ikonę programu
        app.load_paths(dropped, replace=True)
    root.mainloop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
