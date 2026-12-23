# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – układanie pobranych plików z mega.

Zwykły link, każda z czterech rzeczy osobno do wyboru (OPTIONS):
  folders – każdy link do własnego folderu 1, 2, 3...
  split   – w nim (albo wprost) Zdjęcia i Filmy, po angielsku Photos i Videos itd. (NAMES)
  rename  – pliki nazywają się 1, 2, 3...
  clean   – reszta plików (txt, dwie pierwsze plansze png i inne) jest usuwana, a gdy wybrano formaty: tylko te formaty
Bez split i rename zostaje układ podfolderów z mega.
Seria: <folder>/"Seria odc. N.mp4", napisy z nazwą swojego odcinka.
Same operacje na dysku, bez sieci. Niczego gotowego nie nadpisuje.
"""
import os
import re
import shutil
import threading
import time
from pathlib import Path

PHOTOS, VIDEOS, OLD_OTHER, STAGING = "Zdjęcia", "Filmy", "Inne", "_pobieranie"
NAMES = {"pl": (PHOTOS, VIDEOS), "en": ("Photos", "Videos"), "de": ("Fotos", "Videos"), "fr": ("Photos", "Vidéos"), "es": ("Fotos", "Vídeos"),
         "it": ("Foto", "Video"), "pt": ("Fotos", "Vídeos"), "ru": ("Фото", "Видео"), "uk": ("Фото", "Відео"), "tr": ("Fotoğraflar", "Videolar"),
         "ja": ("写真", "動画"), "zh": ("照片", "视频")}
ALL_NAMES = sorted({n for pair in NAMES.values() for n in pair})
PHOTO_EXT = set("jpg jpeg jfif png gif webp bmp tif tiff heic heif avif raw cr2 cr3 nef arw dng orf rw2".split())
VIDEO_EXT = set("mp4 mkv avi mov wmv webm m4v flv mpg mpeg ts m2ts mts 3gp vob ogv divx rmvb asf f4v".split())
SUB_EXT = set("srt ass ssa vtt sub idx sup txt".split())
PROGRAM_EXT = set("exe dll msi sys jar pak vpk gma bsp vmt vtf mdl lua unity3d uasset".split())
TEMP = (".mctemp", ".chunk")
OPTIONS = ("folders", "split", "rename", "clean")

_lock = threading.RLock()   # numery folderów i plików nadaje naraz tylko jeden wątek
_next = {}                  # folder -> następny numer pliku
_migrated = set()


def ext_of(name):
    return os.path.splitext(name)[1][1:].lower()


def is_temp(p):
    return str(p).lower().endswith(TEMP)


def kind_of(name):
    e = ext_of(name)
    return "photo" if e in PHOTO_EXT else "video" if e in VIDEO_EXT else ""


def formats_of(text):
    """"TXT, .url;html" -> {"txt", "url", "html"}"""
    return {x for x in re.split(r"[\s,;.*]+", str(text or "").lower()) if re.fullmatch(r"[a-z0-9_-]{1,12}", x)}


def unwanted(job, name):
    """Czy ten plik jest do usunięcia: wybrane formaty albo, bez wyboru, wszystko poza zdjęciami i filmami."""
    if not job.clean:
        return False
    return ext_of(name) in job.formats if job.formats else not kind_of(name)


def natural(s):
    """Kolejność po ludzku: Odcinek 2 przed Odcinek 10."""
    return [(0, int(x), "") if x.isdigit() else (1, 0, x) for x in re.findall(r"\d+|\D+", s.lower())]


def collect(folder, temp=False):
    out = []
    for root, dirs, files in os.walk(folder):
        dirs.sort()
        out += [Path(root) / f for f in sorted(files) if temp or not is_temp(f)]
    return out


def delete_tree(p):
    shutil.rmtree(p, ignore_errors=True)


def rmdir(p):
    """Usuwa tylko pusty folder."""
    try:
        os.rmdir(p)
    except OSError:
        pass


def patient(work, tries=20):
    """Antywirus, miniatura albo odtwarzacz potrafią na chwilę trzymać plik – wtedy próbuję jeszcze raz."""
    for n in range(tries):
        try:
            return work()
        except FileExistsError:
            raise
        except PermissionError:
            if n == tries - 1:
                raise
            time.sleep(0.25)


def move(src, dst):
    """Przenosi plik; gdy dst już istnieje, rzuca FileExistsError i nic nie rusza."""
    if os.path.lexists(dst):
        raise FileExistsError(str(dst))
    try:
        patient(lambda: os.rename(src, dst))
    except (FileExistsError, PermissionError, FileNotFoundError):
        raise
    except OSError:  # inny dysk
        half = str(dst) + ".mctemp"
        shutil.copy2(src, half)
        os.rename(half, dst)
        patient(lambda: os.remove(src))


# ------------------------------------------------------------------ foldery z numerami
def next_number(base, taken=()):
    nums = [int(d.name) for d in _dirs(base) if re.fullmatch(r"\d{1,9}", d.name)]
    return max([0, *nums, *taken]) + 1


def _dirs(p):
    try:
        return [d for d in os.scandir(p) if d.is_dir()]
    except OSError:
        return []


def _stem_number(name):
    stem = os.path.splitext(name)[0]
    return int(stem) if re.fullmatch(r"\d{1,9}", stem) else -1


def put(src, folder):
    """Plik do folderu pod kolejnym numerem -> nowa ścieżka."""
    os.makedirs(folder, exist_ok=True)
    ext = os.path.splitext(str(src))[1]
    with _lock:
        key = os.path.normcase(os.path.abspath(folder))
        n = _next.get(key) or max([0] + [_stem_number(x) for x in os.listdir(folder)]) + 1
        while True:
            dst = os.path.join(str(folder), "%d%s" % (n, ext))
            n += 1
            try:
                move(src, dst)
                break
            except FileExistsError:
                continue
        _next[key] = n
    return dst


def put_named(src, folder, name=""):
    """Plik do folderu pod własną nazwą; zajęta dostaje (2), (3)... -> nowa ścieżka."""
    os.makedirs(folder, exist_ok=True)
    stem, ext = os.path.splitext(name or os.path.basename(str(src)))
    k = 1
    while True:
        dst = os.path.join(str(folder), stem + (" (%d)" % k if k > 1 else "") + ext)
        try:
            move(src, dst)
            return dst
        except FileExistsError:
            k += 1


def mega_root(staging):
    """Główny folder linku (albo sam roboczy, gdy link był pojedynczym plikiem)."""
    try:
        kids = [k for k in os.scandir(staging)]
    except OSError:
        return Path(staging)
    dirs = [k for k in kids if k.is_dir()]
    if len(dirs) == 1 and not any(k.is_file() and not is_temp(k.name) for k in kids):
        return Path(dirs[0].path)
    return Path(staging)


def sort_file(job, f, last, taken):
    """Zdjęcie/film na swoje miejsce. last=False: o png z głównego folderu zdecyduje dopiero koniec linku.
    job: number, base, staging, photos, videos, names, formats i pola z OPTIONS. taken(base): numery zajęte przez inne linki w tym miejscu. -> nowa ścieżka albo None"""
    kind = kind_of(f.name)
    if unwanted(job, f.name) or not kind and not last:
        return None
    tidy = job.split or job.rename
    root = mega_root(job.staging) if not last or not tidy else None
    if not last and (not tidy or job.clean and not job.formats and ext_of(f.name) == "png" and root != Path(job.staging) and root == f.parent):
        return None  # układ folderów i plansze png ocenię dopiero, gdy jest cały link
    where = str(job.base)
    if job.folders:
        with _lock:
            if not job.number:
                job.number = next_number(job.base, taken(job.base))
        where = os.path.join(where, str(job.number))
    if not tidy:
        base = root if root != Path(job.staging) and job.folders else Path(job.staging)
        where = os.path.join(where, os.path.relpath(f.parent, base))
        where = os.path.normpath(where)
    elif kind and job.split:
        where = os.path.join(where, job.names[kind != "photo"])
    dst = put(f, where) if job.rename and kind else put_named(f, where)
    if not kind:
        return dst
    if kind == "photo":
        job.photos += 1
    else:
        job.videos += 1
    return dst


def clear_link(job, folder, root, png_rule, temp, taken, moved=lambda p: None):
    """Cały folder linku: zdjęcia i filmy na miejsce, reszta (txt, dwie pierwsze plansze png) do usunięcia."""
    files = collect(folder, temp)
    if png_rule:
        for f in [x for x in files if x.parent == root and ext_of(x.name) == "png"][:2]:
            patient(lambda f=f: os.remove(f))
            files.remove(f)
            job.removed += 1
    for f in files:
        dst = None if is_temp(f) else sort_file(job, f, True, taken)
        if dst:
            moved(dst)
        else:
            patient(lambda f=f: os.remove(f))
            job.removed += 1
    delete_tree(folder)


# ------------------------------------------------------------------ seria
def counter(have, start=0):
    """Od którego odcinka liczyć: (pierwszy numer, funkcja przeskakująca nad tym, co już leży w folderze).
    have: numery z folderu; start: od ilu kazał liczyć użytkownik (0 = po prostu następny po ostatnim)."""
    have = [n for n in have if n >= max(start, 0)]
    low, top = min(have, default=0), max(have, default=0)

    def over(n):
        return top + 1 if have and low <= n <= top else n
    return (over(start) if start > 0 else max(top, 0) + 1), over


def finish_series(job, episode_of, busy, moved=lambda p: None):
    """Filmy z linku -> "Seria odc. N", napisy z nazwą swojego odcinka, reszta pod własną nazwą.
    job: base, staging, series, ep, start, skip, missing (ścieżki, których mega nie oddało – ich numery zostają wolne).
    busy: numery nadane innym, trwającym linkom tej serii."""
    base, series = str(job.base), job.series
    gone = {str(p) for p in job.missing}
    videos, rest = [], []
    for f in collect(job.staging, True):
        if is_temp(f):
            gone.add(re.sub(r"(?i)\.mctemp.*$", "", str(f)))
        elif ext_of(f.name) in VIDEO_EXT:
            videos.append(str(f))
        else:
            rest.append(f)
    gone -= set(videos)
    videos += [g for g in gone if ext_of(g) in VIDEO_EXT]
    videos.sort(key=natural)

    def names():
        try:
            return os.listdir(base)
        except OSError:
            return []

    def taken(n):
        stem = ("%s odc. %d." % (series, n)).lower()
        return any(x.lower().startswith(stem) for x in names())

    blocked = (set(job.skip) | set(busy)) - {job.ep}
    n, over = counter([episode_of(x, series) for x in names() if ext_of(x) in VIDEO_EXT], job.start)
    if job.ep:
        n, over = job.ep, lambda x: x
    by_stem = {}
    for v in videos:
        while True:
            n = over(n)
            while n in blocked or taken(n):
                n = over(n + 1)
            if v in gone:
                break
            dst = os.path.join(base, "%s odc. %d%s" % (series, n, os.path.splitext(v)[1]))
            try:
                move(v, dst)
            except FileExistsError:
                n += 1
                continue
            moved(dst)
            by_stem[os.path.splitext(os.path.basename(v))[0].lower()] = n
            job.videos += 1
            job.first = job.first or n
            job.last = n
            break
        n += 1
    for f in rest:
        name = f.name
        if ext_of(name) in SUB_EXT:
            best = max((s for s in by_stem if name.lower().startswith(s + ".")), key=len, default=None)
            if best is not None:
                name = "%s odc. %d%s" % (series, by_stem[best], name[len(best):])
            elif len(by_stem) == 1 and ext_of(name) != "txt":
                name = "%s odc. %d.%s" % (series, job.first, ext_of(name))
        put_named(f, base, name)
    delete_tree(job.staging)
    rmdir(os.path.dirname(str(job.staging)))


# ------------------------------------------------------------------ stary układ i ręczne sortowanie
class _Loose:
    """Udaje link, gdy sortuję folder wskazany ręcznie."""

    def __init__(self, base, staging="", names=NAMES["pl"], formats=()):
        self.names, self.formats = names, set(formats)
        self.base, self.staging, self.number = base, staging, 0
        self.photos = self.videos = self.removed = 0
        self.folders = self.split = self.rename = self.clean = True


def migrate_old(base, taken=lambda base: ()):
    """Układ z pierwszej wersji (Zdjęcia/nazwa, Filmy/nazwa, Inne/nazwa) -> foldery z numerami. Raz na folder."""
    base = Path(base)
    with _lock:
        key = os.path.normcase(os.path.abspath(base))
        if key in _migrated:
            return
        _migrated.add(key)
        for d in _dirs(base):
            if re.fullmatch(r"\d{1,9}", d.name):
                for sub in ALL_NAMES:
                    p = os.path.join(d.path, sub)
                    for x in sorted(os.listdir(p)) if os.path.isdir(p) else ():
                        f = os.path.join(p, x)
                        if os.path.isfile(f) and not is_temp(f) and _stem_number(x) < 0:
                            put(f, p)
        names = sorted({d.name for k in (PHOTOS, VIDEOS) for d in _dirs(base / k)})
        for name in names:
            num = next_number(base, taken(base))
            cut = 0
            for kind, exts in ((PHOTOS, PHOTO_EXT), (VIDEOS, VIDEO_EXT)):
                src = base / kind / name
                for f in collect(src):
                    if kind == PHOTOS and cut < 2 and f.parent == src and ext_of(f.name) == "png":
                        os.remove(f)
                        cut += 1
                    elif ext_of(f.name) in exts:
                        put(f, base / str(num) / kind)
                for root, _d, _f in os.walk(src, topdown=False):
                    rmdir(root)
            delete_tree(base / OLD_OTHER / name)
        if names:
            for k in (PHOTOS, VIDEOS, OLD_OTHER):
                rmdir(base / k)


def manual_sort(path, run, busy=(), taken=lambda base: (), names=NAMES["pl"], formats=()):
    """Każdy podfolder wskazanego folderu to jeden link. run=False tylko liczy. busy: foldery robocze trwających pobrań."""
    if not path:
        return {"ok": False, "error": "nie wybrano folderu"}
    if not os.path.isabs(path) or not os.path.isdir(path):
        return {"ok": False, "error": "nie ma takiego folderu"}
    folder = Path(path).resolve()
    home = Path.home().resolve()
    if folder.parent == folder or folder in (home, home.parent):
        return {"ok": False, "error": "to za szeroki folder (cały dysk albo folder użytkownika) — wybierz folder z pobranymi"}
    for b in (Path(x).resolve() for x in busy):
        inside = folder in b.parents
        if (inside and b.parent.parent != folder) or folder == b or b in folder.parents or folder == b.parent:
            return {"ok": False, "error": "w tym folderze coś się właśnie pobiera — poczekaj do końca"}
    out = dict(links=0, folders=0, photos=0, videos=0, other=0, skipped=0, renamed=0)
    if run:
        _migrated.discard(os.path.normcase(os.path.abspath(folder)))
        migrate_old(folder, taken)
    for d in _dirs(folder):
        if re.fullmatch(r"\d{1,9}", d.name):
            for sub in ALL_NAMES:
                p = os.path.join(d.path, sub)
                out["renamed"] += sum(_stem_number(x) < 0 for x in os.listdir(p)) if os.path.isdir(p) else 0
    loose = []
    for k in sorted(os.scandir(folder), key=lambda e: e.name.lower()):
        if k.is_file():
            if kind_of(k.name) and not is_temp(k.name):
                loose.append(Path(k.path))
            continue
        if re.fullmatch(r"\d{1,9}", k.name) or k.name == STAGING:
            continue
        files = collect(k.path, True)
        kinds = [kind_of(f.name) if not is_temp(f) else "" for f in files]
        if not run and k.name in (PHOTOS, VIDEOS, OLD_OTHER):  # stary układ, przerobi go migrate_old
            if k.name == OLD_OTHER:
                out["other"] += len(files)
            else:
                out["photos"] += kinds.count("photo")
                out["videos"] += kinds.count("video")
                out["links"] += len(_dirs(k.path))
            continue
        if any(ext_of(f.name) in PROGRAM_EXT for f in files) or not any(kinds):
            out["skipped"] += 1
            continue
        out["links"] += 1
        root = mega_root(k.path)
        tmp = _Loose(folder, k.path, names, formats)
        if not run:
            drop = [is_temp(f) or unwanted(tmp, f.name) for f in files]
            png = 0 if formats else min(2, sum(f.parent == root and ext_of(f.name) == "png" for f in files))
            out["photos"] += sum(x == "photo" and not d for x, d in zip(kinds, drop)) - png
            out["videos"] += sum(x == "video" and not d for x, d in zip(kinds, drop))
            out["other"] += sum(drop) + png
            continue
        clear_link(tmp, k.path, root, not formats, True, taken)
        out["photos"] += tmp.photos
        out["videos"] += tmp.videos
        out["other"] += tmp.removed
        out["folders"] += bool(tmp.number)
    if loose:
        out["links"] += 1
        tmp = _Loose(folder, folder, names)  # luzem: tylko zdjęcia i filmy, niczego nie usuwam
        for f in loose:
            if run:
                sort_file(tmp, f, True, taken)
            else:
                out["photos" if kind_of(f.name) == "photo" else "videos"] += 1
        if run:
            out["photos"] += tmp.photos
            out["videos"] += tmp.videos
            out["folders"] += 1
    return dict(ok=True, done=run, **out)
