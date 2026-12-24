//! Jakość i format filmów ze stron.
//!
//! Najpierw proszę yt-dlp o taką wersję, której nie trzeba przerabiać. Gdy się nie da, plik zamienia ffmpeg:
//! sam obraz i dźwięk przepisuje bez zmian, a przelicza tylko to, czego nowy format nie przyjmie.
use crate::{net::{E, R}, util::*};
use std::{io::{BufRead, BufReader}, os::windows::process::CommandExt, process::Stdio, time::Instant};

const X264: [&str; 10] = ["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"]; // te kodeki nie znają nieparzystych wymiarów
const AAC: [&str; 4] = ["-c:a", "aac", "-b:a", "192k"];
const FAST: [&str; 2] = ["-movflags", "+faststart"];
/// Jaki obraz format przyjmie bez zmian, jaki dźwięk, czym przeliczyć obraz, czym dźwięk, dodatki. Pusta lista = przyjmuje wszystko.
struct V { video: &'static [&'static str], audio: &'static [&'static str], enc_v: &'static [&'static str], enc_a: &'static [&'static str], more: &'static [&'static str] }
fn video(fmt: &str) -> Option<V> {
    Some(match fmt {
        "mp4" => V { video: &["h264", "hevc", "av1", "vp9", "mpeg4"], audio: &["aac", "mp3", "opus", "ac3", "eac3"], enc_v: &X264, enc_a: &AAC, more: &FAST },
        "mkv" => V { video: &[], audio: &[], enc_v: &[], enc_a: &[], more: &[] },
        "webm" => V { video: &["vp8", "vp9", "av1"], audio: &["opus", "vorbis"], enc_v: &["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-deadline", "realtime", "-cpu-used", "5", "-pix_fmt", "yuv420p"], enc_a: &["-c:a", "libopus", "-b:a", "160k"], more: &[] },
        "mov" => V { video: &["h264", "hevc", "mpeg4", "prores"], audio: &["aac", "mp3", "pcm_s16le"], enc_v: &X264, enc_a: &AAC, more: &FAST },
        "avi" => V { video: &["mpeg4"], audio: &["mp3", "ac3"], enc_v: &["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:v", "mpeg4", "-vtag", "xvid", "-q:v", "3"], enc_a: &["-c:a", "libmp3lame", "-b:a", "192k"], more: &[] },
        _ => return None,
    })
}
/// Dźwięk, który przepisuję bez zmian, kodek, ustawienia najlepszej jakości.
fn audio(fmt: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    Some(match fmt { "mp3" => ("mp3", "libmp3lame", &["-q:a", "0"]), "m4a" => ("aac", "aac", &["-b:a", "256k"]), "opus" => ("opus", "libopus", &["-b:a", "192k"]), "ogg" => ("vorbis", "libvorbis", &["-q:a", "8"]), "flac" => ("flac", "flac", &[]), "wav" => ("pcm_s16le", "pcm_s16le", &[]), _ => return None })
}
pub fn is_audio(fmt: &str) -> bool { audio(fmt).is_some() }

/// Wybór z panelu -> (format, jakość); nieznany = mp4 w najwyższej jakości.
pub fn clean(fmt: &str, quality: &str) -> (String, String) {
    let fmt = if video(fmt).is_some() || is_audio(fmt) { fmt } else { "mp4" };
    let good: &[&str] = if matches!(fmt, "flac" | "wav") { &[] } else if is_audio(fmt) { &["320", "192", "128"] } else { &["2160", "1440", "1080", "720", "480", "360"] };
    (fmt.into(), if good.contains(&quality) { quality } else { "best" }.into())
}
/// Parametry yt-dlp: która wersja filmu ma być pobrana.
pub fn request(fmt: &str, quality: &str) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    if is_audio(fmt) {
        return s(&["-f", match fmt { "m4a" => "ba[acodec^=mp4a]/ba/b", "opus" => "ba[acodec=opus]/ba/b", _ => "ba/b" }, "-S", "lang,channels:2"]);
    }
    let mut order = "lang,res".to_string();
    if quality != "best" { order += &format!(":{quality}") }
    // przy tej samej wielkości obrazu wersja, którą odtworzy wszystko
    order += match fmt { "mp4" | "mov" | "avi" => ",fps,vcodec:h264,acodec:aac", "webm" => ",fps,vcodec:vp9,acodec:opus", _ => "" };
    s(&["-f", "bv*+ba/b", "-S", &order, "--merge-output-format", match fmt { "mp4" => "mp4", "webm" => "webm/mkv", _ => "mkv" }])
}
pub struct Info { pub video: String, pub audio: String, pub rate: i64, pub length: f64 }
pub fn probe(path: &str, ffprobe: &str) -> R<Info> {
    let mut c = hidden(ffprobe);
    c.args(["-v", "error", "-show_entries", "stream=codec_type,codec_name,bit_rate:stream_disposition=attached_pic:format=duration,bit_rate", "-of", "json", path]).creation_flags(NO_WINDOW | LOW);
    let i: J = serde_json::from_str(&run(c, 120.0)?.1).unwrap_or_default();
    let (mut v, mut a, mut rate) = (String::new(), String::new(), 0);
    for s in jlist(&i, "streams") {
        match js(s, "codec_type") {
            "video" if v.is_empty() && ji(&s["disposition"], "attached_pic") == 0 => v = js(s, "codec_name").into(),
            "audio" if a.is_empty() => { a = js(s, "codec_name").into(); rate = ji(s, "bit_rate") }
            _ => {}
        }
    }
    if !a.is_empty() && v.is_empty() && rate == 0 { rate = ji(&i["format"], "bit_rate") }
    if v.is_empty() && a.is_empty() { return Err(E::msg("nie umiem odczytać pobranego pliku")) }
    Ok(Info { video: v, audio: a, rate: rate / 1000, length: js(&i["format"], "duration").parse().unwrap_or(0.0) })
}
/// Parametry ffmpeg albo None, gdy plik jest już taki, jak trzeba.
pub fn plan(ext: &str, fmt: &str, quality: &str, i: &Info) -> R<Option<Vec<String>>> {
    let mut out: Vec<String> = vec![];
    let mut add = |v: &[&str]| out.extend(v.iter().map(|s| s.to_string()));
    if let Some((same, codec, best)) = audio(fmt) {
        if i.audio.is_empty() { return Err(E::msg("ten film nie ma dźwięku")) }
        let copy = i.audio == same && (quality == "best" || i.rate > 0 && i.rate as f64 <= quality.parse().unwrap_or(0.0) * 1.1);
        if copy && ext == fmt && i.video.is_empty() { return Ok(None) }
        add(&["-map", "0:a:0", "-vn"]);
        if copy { add(&["-c:a", "copy"]) } else { add(&["-c:a", codec]); if quality == "best" { add(best) } else { add(&["-b:a", &format!("{quality}k")]) } }
        match fmt { "mp3" => add(&["-id3v2_version", "3"]), "m4a" => add(&FAST), _ => {} }
        return Ok(Some(out));
    }
    let v = video(fmt).ok_or_else(|| E::msg("nieznany format"))?;
    let ok = |list: &[&str], x: &str| x.is_empty() || list.is_empty() || list.contains(&x);
    let (keep_v, keep_a) = (ok(v.video, &i.video), ok(v.audio, &i.audio));
    if ext == fmt && keep_v && keep_a { return Ok(None) }
    add(&["-map", "0:V:0?", "-map", "0:a:0?"]);
    add(if keep_v { &["-c:v", "copy"] } else { v.enc_v });
    add(if keep_a { &["-c:a", "copy"] } else { v.enc_a });
    add(v.more);
    if keep_v && i.video == "hevc" && matches!(fmt, "mp4" | "mov") { add(&["-tag:v", "hvc1"]) } // bez tego Apple nie otworzy
    Ok(Some(out))
}
/// Zamienia plik. started(pid) pozwala go przerwać, progress(procent, ile sekund zostało, ile bajtów wyjdzie). -> kod wyjścia
pub fn convert(src: &str, dst: &str, args: &[String], ffmpeg: &str, length: f64, started: &dyn Fn(u32), progress: &dyn Fn(i64, Option<i64>, i64)) -> R<i32> {
    let (r, w) = std::io::pipe()?;
    let mut c = hidden(ffmpeg);
    c.args(["-y", "-hide_banner", "-nostdin", "-loglevel", "error", "-i", src]).args(args).args(["-map_metadata", "0", "-progress", "pipe:1", dst]).creation_flags(NO_WINDOW | LOW).stdout(Stdio::from(w.try_clone()?)).stderr(Stdio::from(w));
    let mut p = c.spawn()?;
    drop(c); // inaczej moja kopia rury nigdy by się nie zamknęła
    started(p.id());
    let (mut last, begin, mut size) = (String::new(), Instant::now(), 0f64);
    for line in lines(r) {
        if let Some(n) = line.strip_prefix("total_size=") { size = n.trim().parse().unwrap_or(size) }
        else if let Some(n) = line.strip_prefix("out_time_us=").and_then(|n| n.trim().parse::<f64>().ok()).filter(|n| length > 0.0 && *n >= 0.0) {
            let part = (n / 1e6 / length).min(1.0);
            let sure = part >= 0.03; // na samym początku szacunek jest z sufitu
            progress(((part * 100.0) as i64).min(99), sure.then(|| (begin.elapsed().as_secs_f64() * (1.0 - part) / part).round() as i64), if sure { (size / part) as i64 } else { 0 });
        } else if !line.trim().is_empty() && !hit(r"^[a-z0-9_]+=", &line) { last = line.trim().into() }
    }
    let code = p.wait()?.code().unwrap_or(1);
    if code != 0 && hit(r"(?i)No space left|not enough space", &last) { return Err(E::msg("brak miejsca na dysku")) }
    Ok(if exists(dst) { code } else if code != 0 { code } else { 1 })
}
/// Linie z programu, także takie z popsutym kodowaniem.
pub fn lines(r: impl std::io::Read) -> impl Iterator<Item = String> {
    let mut r = BufReader::new(r);
    std::iter::from_fn(move || {
        let mut b = vec![];
        match r.read_until(b'\n', &mut b) { Ok(n) if n > 0 => Some(String::from_utf8_lossy(&b).trim_end_matches(['\r', '\n']).to_string()), _ => None }
    })
}
