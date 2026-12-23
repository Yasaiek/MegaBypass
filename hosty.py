# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – strony z filmami, których yt-dlp nie zna.

Dla każdej strony funkcja, która z kodu filmu robi adres dla yt-dlp. Czyta tylko to, co strona
oddaje każdemu bez pytania. Gdy strona chce captchy albo sprawdza przeglądarkę, nic nie obchodzę:
film trzeba puścić w swojej przeglądarce, a adres przekaże rozszerzenie.
Lista stron i wzory linków: MegaBypass/hosty.js.
"""
import base64
import hashlib
import html
import json
import random
import re
import string
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urljoin, urlsplit

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36"
LIST = Path(__file__).resolve().parent / "MegaBypass" / "hosty.js"
OTHER = "Inne"  # film złapany w przeglądarce na stronie spoza listy
IN_ZEN = "puść film w przeglądarce i wyślij go rozszerzeniem"


class HostError(Exception):
    """Powód po polsku, pokazywany w panelu bez zmian."""


class Gone(HostError):
    def __init__(self, name):
        super().__init__("filmu już nie ma na " + name)


def _load():
    text = LIST.read_text(encoding="utf-8")
    rows = json.loads(text[text.index("= [") + 2:text.rindex("]") + 1])
    for r in rows:
        r["rx"] = re.compile(r"https?://(?:www\.)?" + r["re"], re.I)
    return rows


HOSTS = _load()
NAMES = {h["key"]: h["name"] for h in HOSTS}
VIA = {h["key"] for h in HOSTS if h.get("via")}  # serwer wpuszcza tylko przeglądarkę
OWN = {h["key"] for h in HOSTS if h.get("own")}  # yt-dlp czyta tę stronę sam
SLOW = {h["key"] for h in HOSTS if h.get("via") or h.get("play")}  # film dopiero przez Zen, więc nazwę czytam osobno


def parse(url):
    """Link -> (strona z listy, kod filmu) albo None."""
    for h in HOSTS:
        m = h["rx"].match(url)
        if m:
            return h, m.group(1)
    return None


def site(vid):
    """Nazwa strony z id zadania ("dood-abc..."), None gdy to nie stąd."""
    key = vid.partition("-")[0]
    return OTHER if key == "inne" else NAMES.get(key)


def other_id(page, stream):
    """Id filmu spoza listy: strona + ścieżka filmu, bez zmiennego tokenu z adresu."""
    s = urlsplit(stream)
    return "inne-" + hashlib.sha1((page.split("#")[0] + "|" + s.netloc + s.path).encode()).hexdigest()[:12]


def clean_stream(d):
    """Adres filmu przysłany z przeglądarki: tylko http(s) i nagłówki bez znaków sterujących. Zły -> None."""
    if not isinstance(d, dict):
        return None
    out = {k: str(d.get(k) or "").strip() for k in ("url", "referer", "origin", "ua")}
    if not re.match(r"https?://[^\s/]+/\S*$", out["url"]) or any(re.search(r"[\x00-\x1f\x7f]", v) for v in out.values()):
        return None
    if any(len(v) > 8000 for v in out.values()):
        return None
    for k in ("referer", "origin"):
        if not re.match(r"https?://", out[k]):
            out[k] = ""
    return out


# ------------------------------------------------------------------ pobieranie stron
_open = urllib.request.build_opener(urllib.request.ProxyHandler({})).open  # zawsze bez proxy, jak yt-dlp


def _get(url, referer="", data=None, head=None):
    """-> (adres po przekierowaniach, treść)"""
    h = {"User-Agent": UA, "Accept-Language": "pl,en;q=0.8", **(head or {})}
    if referer:
        h["Referer"] = referer
    with _open(urllib.request.Request(url, data=data, headers=h), timeout=25) as r:
        return r.geturl(), r.read(4_000_000).decode("utf-8", "replace")


def _find(rx, text):
    m = re.search(rx, text, re.S | re.I)
    return html.unescape(m.group(1)).strip() if m else ""


def _title(text):
    t = _find(r"<title>([^<]*)</title>", text)
    if not t or t.startswith("Loading"):  # prawdziwy tytuł wstawia dopiero skrypt
        m = re.search(r'document\.title\s*=\s*("(?:[^"\\]|\\.)*")', text)
        try:
            t = json.loads(m.group(1)) if m else ""
        except ValueError:
            t = ""
    return re.sub(r"\s*[-|]\s*(?:Lulustream(?:\.mp4)?|Byse(?: Frontend)?|Filemoon)\s*$|^Byse Frontend$", "", t.replace("_", " "), flags=re.I).strip()


def name_of(url):
    """Sam tytuł filmu ze strony, żeby było wiadomo, co się pobiera (albo co się nie udało). Pusty, gdy go nie ma."""
    try:
        return _title(_get(url)[1])[:200]
    except (OSError, ValueError):
        return ""


def _out(url, title="", referer=""):
    if not re.match(r"https?://", url or ""):
        raise HostError("strona coś zmieniła u siebie — trzeba poprawić MegaBypass (albo " + IN_ZEN + ")")
    return {"url": url, "title": title, "referer": referer, "origin": "", "ua": UA}


def _unpack(text):
    """Skrypty skrócone popularnym packerem (eval(function(p,a,c,k,e,d)...) -> zwykły tekst."""
    out = []
    for m in re.finditer(r"}\('(.*?)',\s*(\d+),\s*(\d+),\s*'(.*?)'\.split\('\|'\)", text, re.S):
        body, base, words = m.group(1).replace("\\'", "'"), int(m.group(2)), m.group(4).split("|")
        digits = string.digits + string.ascii_lowercase + string.ascii_uppercase

        def word(w):
            n = 0
            for c in w.group(0):
                d = digits.find(c)
                if d < 0 or d >= base:
                    return w.group(0)
                n = n * base + d
            return words[n] if n < len(words) and words[n] else w.group(0)
        out.append(re.sub(r"\b\w+\b", word, body))
    return "\n".join(out)


# ------------------------------------------------------------------ poszczególne strony
def vidara(code):
    err = None
    for host in ("https://vidara.to", "https://vidara.so"):
        try:
            _u, text = _get(host + "/api/stream", "%s/e/%s" % (host, code),
                            json.dumps({"filecode": code, "device": "web"}).encode(),
                            {"Content-Type": "application/json", "Origin": host})
            info = json.loads(text)
            return _out(info.get("streaming_url"), info.get("title") or "", host + "/")
        except urllib.error.HTTPError as ex:
            if ex.code == 404:
                raise Gone("Vidara") from ex
            err = err or ex
        except (OSError, HostError) as ex:
            err = err or ex
        except (ValueError, AttributeError):
            err = err or HostError("Vidara coś zmieniła u siebie — trzeba poprawić MegaBypass")
    raise err


def lulu(code, get=_get):
    # lulustream.com samo przekierowuje na aktualny adres odtwarzacza
    url, text = get("https://lulustream.com/e/" + code, "https://lulustream.com/")
    if re.search(r"no longer available|has been deleted|file not found", text, re.I):
        raise Gone("Lulustream")
    if re.search(r"embed restricted", text, re.I):
        raise HostError("ten film działa tylko na stronie, na której jest osadzony — " + IN_ZEN)
    text += _unpack(text)
    return _out(_find(r"sources\s*:\s*\[\s*\{\s*[\"']?file[\"']?\s*:\s*[\"']([^\"']+)", text), _title(text), urljoin(url, "/"))


def streamcash(code):
    url, text = _get("https://streamcash.to/embed/" + code, "https://streamcash.to/")
    try:
        setup = json.loads(base64.b64decode(_find(r"__PCr\s*=\s*[\"']([^\"']+)", text) + "=="))
    except ValueError:
        setup = {}
    return _out(setup.get("src"), re.sub(r"\s*\S\s*StreamCash$", "", _title(text)), urljoin(url, "/"))


def yourupload(code):
    url, text = _get("https://www.yourupload.com/embed/" + code, "https://www.yourupload.com/")
    src = _find(r"file\s*:\s*[\"']([^\"']+)", text)
    if "novideo" in src:  # tak strona oznacza skasowane pliki
        raise Gone("Yourupload")
    return _out(urljoin(url, src) if src else "", _title(text).split("?")[0], url)


def mp4upload(code):
    url, text = _get("https://www.mp4upload.com/embed-%s.html" % code, "https://www.mp4upload.com/")
    if re.search(r"video removed|has left the building|file (was deleted|not found)", text, re.I):
        raise Gone("Mp4upload")
    text += _unpack(text)
    src = _find(r"<video[^>]+src=[\"']([^\"']+)", text) or _find(r"src\(?\s*:?\s*[\"'](https?://[^\"']+\.mp4[^\"']*)", text)
    return _out(src, _title(text), "https://www.mp4upload.com/")


def vidmoly(code):
    url, text = _get("https://vidmoly.org/embed-%s.html" % code, "https://vidmoly.org/")
    src = _find(r"sources\s*:\s*\[\s*\{\s*file\s*:\s*[\"']([^\"']+)", text)
    if not src and re.search(r"turnstile|captcha", text, re.I):
        raise HostError("Vidmoly chce captchy — " + IN_ZEN)
    if not src and re.search(r"not found|deleted|removed|no longer", text, re.I):
        raise Gone("Vidmoly")
    return _out(src, _title(text), urljoin(url, "/"))


def dood(code):
    url, text = _get("https://playmogo.com/e/" + code, "https://playmogo.com/")
    if re.search(r"video not found|file not found|not found \|", text, re.I):
        raise Gone("Dood")
    path = _find(r"[\"'](/pass_md5/[^\"']+)", text)
    if not path:
        raise HostError("Dood nie oddał filmu — " + IN_ZEN)
    base = _get(urljoin(url, path), url, head={"X-Requested-With": "XMLHttpRequest"})[1].strip()
    if not base.startswith("http"):
        raise HostError("Dood nie oddał filmu — " + IN_ZEN)
    if "cloudflarestorage." not in base:
        # to samo dokleja odtwarzacz: 10 losowych znaków, token ze ścieżki i czas
        base += "%s?token=%s&expiry=%d" % ("".join(random.choices(string.ascii_letters + string.digits, k=10)),
                                           path.rsplit("/", 1)[1], int(time.time() * 1000))
    return _out(base, re.sub(r"\s*-\s*DoodStream$", "", _title(text)), urljoin(url, "/"))


def dtube(code):
    _u, text = _get("https://api.d.tube/videos/" + code, "https://play.d.tube/")
    info = json.loads(text)
    src = info.get("video_url") or ""
    # bywa, że podany jest nie ten serwer, na którym film leży
    for nas in dict.fromkeys((urlsplit(src).netloc, "nas1.d.tube", "nas2.d.tube")):
        test = src.replace("//%s/" % urlsplit(src).netloc, "//%s/" % nas)
        try:
            if src and "#EXTM3U" in _get(test, "https://play.d.tube/")[1][:200]:
                src = test
                break
        except OSError:
            pass
    else:
        raise Gone("Dtube")
    return _out(src, info.get("title") or "", "https://play.d.tube/")


RESOLVERS = {f.__name__: f for f in (vidara, lulu, streamcash, yourupload, mp4upload, vidmoly, dood, dtube)}


def resolve_via(vid, stream, browser):
    """Jak resolve, ale stronę i film czyta za mnie przeglądarka (browser = LinkServer). Adres w wyniku jest lokalny."""
    key, _, code = vid.partition("-")
    name = NAMES.get(key, OTHER)
    if browser is None or not browser.wait_on():
        raise HostError("%s wpuszcza tylko przeglądarkę — włącz przeglądarkę z rozszerzeniem MegaBypass" % name)
    film, why = None, None
    if key in VIA:
        try:
            film = RESOLVERS[key](code, browser.page)
            if "#EXTM3U" not in browser.page(film["url"])[1][:200]:
                film = None
        except Gone:
            raise
        except (HostError, OSError, ValueError) as ex:
            film, why = None, ex
    if film is None and stream:
        try:
            if "#EXTM3U" in browser.page(stream["url"])[1][:200]:
                film = dict(stream, title="")
        except OSError as ex:
            why = why or ex
    if film is None:
        if isinstance(why, HostError):
            raise why
        raise HostError("%s nie oddało filmu — %s" % (name, IN_ZEN))
    return dict(film, url=browser.local(film["url"]))


def resolve(vid, stream=None):
    """Id zadania -> {url, title, referer, origin, ua} dla yt-dlp. Adresy szybko wygasają, więc pytam tuż przed pobraniem.

    stream: adres złapany w przeglądarce; jedyna droga dla stron z "play" i spoza listy, dla reszty zapas."""
    key, _, code = vid.partition("-")
    f = RESOLVERS.get(key)
    if f is None:
        if stream:
            return dict(stream, title="")
        raise HostError("%s oddaje film tylko w przeglądarce — %s" % (NAMES.get(key, OTHER), IN_ZEN))
    try:
        try:
            return f(code)
        except urllib.error.HTTPError as ex:
            if ex.code in (404, 410) or key == "dtube" and ex.code == 400:
                raise Gone(NAMES[key]) from ex
            if ex.code in (403, 429, 503):
                raise HostError("%s nie wpuściło aplikacji — %s" % (NAMES[key], IN_ZEN)) from ex
            raise
        except (ValueError, AttributeError) as ex:
            raise HostError("%s coś zmieniło u siebie — trzeba poprawić MegaBypass (albo %s)" % (NAMES[key], IN_ZEN)) from ex
    except (HostError, OSError):
        if stream:
            return dict(stream, title="")
        raise
