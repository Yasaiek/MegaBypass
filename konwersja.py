# -*- coding: utf-8 -*-
"""
MegaBypass by Yasaiek – jakość i format filmów ze stron.

Najpierw proszę yt-dlp o taką wersję, której nie trzeba przerabiać. Gdy się nie da, plik zamienia ffmpeg:
sam obraz i dźwięk przepisuje bez zmian, a przelicza tylko to, czego nowy format nie przyjmie.
"""
import json
import os
import re
import subprocess
import sys
import time

X264 = ["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"]
EVEN = ["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2"]  # te kodeki nie znają nieparzystych wymiarów
AAC = ["-c:a", "aac", "-b:a", "192k"]
# format -> (jaki obraz przyjmie bez zmian, jaki dźwięk, czym przeliczyć obraz, czym dźwięk, dodatki)
VIDEO = {
    "mp4": ({"h264", "hevc", "av1", "vp9", "mpeg4"}, {"aac", "mp3", "opus", "ac3", "eac3"}, EVEN + X264, AAC, ["-movflags", "+faststart"]),
    "mkv": (None, None, [], [], []),  # przyjmuje wszystko
    "webm": ({"vp8", "vp9", "av1"}, {"opus", "vorbis"},
             ["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-deadline", "realtime", "-cpu-used", "5", "-pix_fmt", "yuv420p"],
             ["-c:a", "libopus", "-b:a", "160k"], []),
    "mov": ({"h264", "hevc", "mpeg4", "prores"}, {"aac", "mp3", "pcm_s16le"}, EVEN + X264, AAC, ["-movflags", "+faststart"]),
    "avi": ({"mpeg4"}, {"mp3", "ac3"}, EVEN + ["-c:v", "mpeg4", "-vtag", "xvid", "-q:v", "3"], ["-c:a", "libmp3lame", "-b:a", "192k"], []),
}
# format -> (dźwięk, który przepisuję bez zmian, kodek, ustawienia najlepszej jakości)
AUDIO = {
    "mp3": ("mp3", "libmp3lame", ["-q:a", "0"]),
    "m4a": ("aac", "aac", ["-b:a", "256k"]),
    "opus": ("opus", "libopus", ["-b:a", "192k"]),
    "ogg": ("vorbis", "libvorbis", ["-q:a", "8"]),
    "flac": ("flac", "flac", []),
    "wav": ("pcm_s16le", "pcm_s16le", []),
}
LOSSLESS = {"flac", "wav"}
HEIGHTS = ("2160", "1440", "1080", "720", "480", "360")
RATES = ("320", "192", "128")
QUIET = 0x08000000 | 0x00004000 if sys.platform == "win32" else 0  # bez okna i z niższym priorytetem, żeby nie zacinać gier


class ConvertError(Exception):
    """Powód po polsku, pokazywany w panelu bez zmian."""


def clean(fmt, quality):
    """Wybór z panelu -> (format, jakość); nieznany = mp4 w najwyższej jakości."""
    fmt = fmt if fmt in VIDEO or fmt in AUDIO else "mp4"
    quality = str(quality or "")
    good = () if fmt in LOSSLESS else RATES if fmt in AUDIO else HEIGHTS
    return fmt, quality if quality in good else "best"


def request(fmt, quality):
    """Parametry yt-dlp: która wersja filmu ma być pobrana."""
    if fmt in AUDIO:
        own = {"m4a": "ba[acodec^=mp4a]/", "opus": "ba[acodec=opus]/"}.get(fmt, "")
        return ["-f", own + "ba/b", "-S", "lang,channels:2"]
    order = "lang,res" + (":" + quality if quality != "best" else "")
    if fmt in ("mp4", "mov", "avi"):
        order += ",fps,vcodec:h264,acodec:aac"  # przy tej samej wielkości obrazu wersja, którą odtworzy wszystko
    elif fmt == "webm":
        order += ",fps,vcodec:vp9,acodec:opus"
    return ["-f", "bv*+ba/b", "-S", order, "--merge-output-format", {"mp4": "mp4", "webm": "webm/mkv"}.get(fmt, "mkv")]


def probe(path, ffprobe):
    """-> (kodek obrazu, kodek dźwięku, kb/s dźwięku, długość w sekundach)"""
    out = subprocess.run([ffprobe, "-v", "error", "-show_entries",
                          "stream=codec_type,codec_name,bit_rate:stream_disposition=attached_pic:format=duration,bit_rate", "-of", "json", str(path)],
                         stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace", creationflags=QUIET, timeout=120)
    try:
        info = json.loads(out.stdout)
    except ValueError:
        info = {}
    video = audio = ""
    rate = 0
    for s in info.get("streams") or ():
        if s.get("codec_type") == "video" and not video and not (s.get("disposition") or {}).get("attached_pic"):
            video = s.get("codec_name") or ""
        elif s.get("codec_type") == "audio" and not audio:
            audio = s.get("codec_name") or ""
            rate = int(s.get("bit_rate") or 0)
    form = info.get("format") or {}
    if audio and not video and not rate:
        rate = int(form.get("bit_rate") or 0)
    if not video and not audio:
        raise ConvertError("nie umiem odczytać pobranego pliku")
    return video, audio, rate // 1000, float(form.get("duration") or 0)


def plan(ext, fmt, quality, video, audio, rate):
    """Parametry ffmpeg albo None, gdy plik jest już taki, jak trzeba."""
    if fmt in AUDIO:
        if not audio:
            raise ConvertError("ten film nie ma dźwięku")
        same, codec, best = AUDIO[fmt]
        copy = audio == same and (quality == "best" or 0 < rate <= int(quality) * 1.1)
        if copy and ext == fmt and not video:
            return None
        how = ["-c:a", "copy"] if copy else ["-c:a", codec, *(best if quality == "best" else ["-b:a", quality + "k"])]
        return ["-map", "0:a:0", "-vn", *how, *(["-id3v2_version", "3"] if fmt == "mp3" else []), *(["-movflags", "+faststart"] if fmt == "m4a" else [])]
    videos, audios, encode_v, encode_a, more = VIDEO[fmt]
    keep_v, keep_a = not video or videos is None or video in videos, not audio or audios is None or audio in audios
    if ext == fmt and keep_v and keep_a:
        return None
    out = ["-map", "0:V:0?", "-map", "0:a:0?", *(["-c:v", "copy"] if keep_v else encode_v), *(["-c:a", "copy"] if keep_a else encode_a), *more]
    if keep_v and video == "hevc" and fmt in ("mp4", "mov"):
        out += ["-tag:v", "hvc1"]  # bez tego Apple nie otworzy
    return out


def convert(src, dst, args, ffmpeg, length, started, progress):
    """Zamienia plik. started(proces) pozwala go przerwać, progress(procent, ile sekund zostało, ile bajtów wyjdzie). -> kod wyjścia"""
    proc = subprocess.Popen([ffmpeg, "-y", "-hide_banner", "-nostdin", "-loglevel", "error", "-i", str(src), *args,
                             "-map_metadata", "0", "-progress", "pipe:1", str(dst)],
                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace", creationflags=QUIET)
    started(proc)
    last, begin, size = "", time.monotonic(), 0
    for line in proc.stdout:
        m = re.match(r"(total_size|out_time_us)=(\d+)", line)
        if m and m.group(1) == "total_size":
            size = int(m.group(2))
        elif m and length:
            part = min(1.0, int(m.group(2)) / 1e6 / length)
            sure = part >= 0.03  # na samym początku szacunek jest z sufitu
            progress(min(99, int(part * 100)), round((time.monotonic() - begin) * (1 - part) / part) if sure else None, int(size / part) if sure else 0)
        elif line.strip() and not re.match(r"[a-z0-9_]+=", line):
            last = line.strip()
    code = proc.wait()
    if code and re.search(r"No space left|not enough space", last, re.I):
        raise ConvertError("brak miejsca na dysku")
    return code if os.path.exists(dst) else code or 1
