# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – czemu pobieranie jest wolne: przez internet czy przez stronę.

Gdy coś idzie wolno przez dłuższą chwilę, pobieram mały kawałek z szybkiego serwera testowego i porównuję.
Test idzie szybko = internet ma zapas, więc ogranicza strona. Test też się wlecze = wolny jest internet.
"""
import collections
import threading
import time
import urllib.request

SLOW = 1.5 * 1024 * 1024   # poniżej tylu bajtów na sekundę mówię, że jest wolno
FINE = 2.0 * 1024 * 1024   # dopiero powyżej przestaję (żeby napis nie migał)
WAIT = 20                  # tyle sekund musi iść wolno, zanim zacznę sprawdzać
AGAIN = 300                # ponowny test najwcześniej po tylu sekundach
SIZE = 6_000_000           # test pobiera najwyżej tyle bajtów...
LIMIT = 4.0                # ...i trwa najwyżej tyle sekund
SERVERS = ("https://speed.cloudflare.com/__down?bytes=%d" % SIZE, "https://proof.ovh.net/files/10Mb.dat")

CHECKING = "wolno, sprawdzam dlaczego…"
UNKNOWN = "wolno, ale nie udało się sprawdzić dlaczego"
_open = urllib.request.build_opener(urllib.request.ProxyHandler({})).open  # prosto, tak jak pobieranie


def size(b):
    return "%.1f MB/s" % (b / 1048576) if b >= 1048576 else "%d KB/s" % round(b / 1024)


def measure(servers=SERVERS):
    """Prędkość łącza w tej chwili (bajty na sekundę) albo None, gdy żaden serwer nie odpowiada."""
    for url in servers:
        try:
            with _open(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=6) as r:
                start, got, first, before = time.monotonic(), 0, None, 0
                while got < SIZE and time.monotonic() - start < LIMIT:
                    part = r.read(32768)
                    if not part:
                        break
                    got += len(part)
                    if first is None and got >= 262144:  # rozpędzanie połączenia nie wlicza się do wyniku
                        first, before = time.monotonic(), got
                now = time.monotonic()
                if first is not None and now - first > 0.02 and got - before >= 262144:
                    return (got - before) / (now - first)
                if got:
                    return got / max(now - start, 0.001)
        except (OSError, ValueError):
            continue
    return None


def verdict(speed, total, free, proxy=False):
    """speed: ta pozycja, total: wszystko, co pobiera program, free: wynik testu puszczonego obok."""
    if free is None:
        return UNKNOWN
    if free >= max(2.5 * speed, 512 * 1024):  # obok zmieściło się dużo więcej, więc to nie łącze
        return ("wolno przez proxy — Twój internet ma jeszcze zapas ok. {0}" if proxy else
                "wolno przez stronę — Twój internet ma jeszcze zapas ok. {0}").replace("{0}", size(free))
    if total - speed > max(1.5 * speed, 512 * 1024):
        return "łącze zajmują inne pobierania — razem idzie ok. " + size(total)
    return "wolno przez internet — Twoje łącze daje teraz ok. " + size(max(total, free))


class Slow:
    """active() -> [{"id", "group", "done", "proxy"}] dla tego, co się teraz pobiera. Pliki z jednej grupy (mega) liczę razem.
    Wynik w texts: {id: powód}; w grupie ma go tylko pierwszy plik."""

    def __init__(self, active, test=measure, clock=time.monotonic):
        self.active, self.test, self.clock = active, test, clock
        self.marks = {}   # id -> ostatnie pomiary (czas, pobrane bajty)
        self.since = {}   # grupa -> od kiedy coś pobiera
        self.texts, self.was = {}, set()
        self.free, self.at = None, None
        self.stop = threading.Event()

    def start(self):
        threading.Thread(target=self._loop, daemon=True).start()
        return self

    def why(self, key):
        return self.texts.get(key, "")

    def _loop(self):
        while not self.stop.wait(2):
            try:
                self.step()
            except Exception:  # noqa: BLE001 – podpowiedź nie może niczego zepsuć
                self.texts = {}

    def step(self):
        now, live = self.clock(), list(self.active())
        ids, first, speed, proxy = {i["id"] for i in live}, {}, {}, {}
        self.marks = {k: v for k, v in self.marks.items() if k in ids}
        for i in live:
            m, g = self.marks.setdefault(i["id"], collections.deque()), i.get("group") or i["id"]
            m.append((now, i["done"]))
            while now - m[0][0] > WAIT + 4:
                m.popleft()
            first.setdefault(g, i["id"])
            proxy[g] = bool(i.get("proxy"))
            took = now - m[0][0]
            speed[g] = speed.get(g, 0.0) + (max(0, m[-1][1] - m[0][1]) / took if took > 0 else 0.0)
        self.since = {g: self.since.get(g, now) for g in first}
        slow = [g for g in first if now - self.since[g] >= WAIT and speed[g] < (FINE if g in self.was else SLOW)]
        fresh, self.was = set(slow) - self.was, set(slow)
        if not slow:
            self.texts = {}
            return
        if self.at is None or now - self.at >= (60 if fresh else AGAIN):
            self.texts = {first[g]: CHECKING if g in fresh else self.texts.get(first[g], CHECKING) for g in slow}
            self.free, self.at = self.test(), now
        total = sum(speed.values())
        self.texts = {first[g]: verdict(speed[g], total, self.free, proxy[g]) for g in slow}
