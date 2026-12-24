//! Drobiazgi wspólne dla całego programu: wzorce, ścieżki, zapis plików, uruchamianie narzędzi.
use base64::{alphabet, engine::{general_purpose::{GeneralPurpose, GeneralPurposeConfig}, DecodePaddingMode}, Engine as _};
use fancy_regex::{Captures, Regex};
use serde_json::Value;
use std::{collections::HashMap, io, os::windows::process::CommandExt, path::Path, process::{Command, Stdio}, sync::{Arc, Mutex, MutexGuard, OnceLock}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub type J = Value;
pub const NO_WINDOW: u32 = 0x0800_0000;
pub const LOW: u32 = 0x0000_4000; // niższy priorytet, żeby nie zacinać gier

/// Zamek, którego nie psuje błąd w innym wątku.
pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ------------------------------------------------------------------ wzorce
pub fn rx(p: &str) -> Arc<Regex> {
    static ALL: OnceLock<Mutex<HashMap<String, Arc<Regex>>>> = OnceLock::new();
    let mut all = lock(ALL.get_or_init(Default::default));
    if let Some(r) = all.get(p) {
        return r.clone();
    }
    let r = Arc::new(Regex::new(p).unwrap_or_else(|e| panic!("zły wzorzec {p}: {e}")));
    all.insert(p.to_string(), r.clone());
    r
}
pub fn hit(p: &str, s: &str) -> bool {
    rx(p).is_match(s).unwrap_or(false)
}
/// Grupy pierwszego trafienia (niedopasowana = pusty tekst).
pub fn cap(p: &str, s: &str) -> Option<Vec<String>> {
    rx(p).captures(s).ok().flatten().map(|c| groups(&c))
}
fn groups(c: &Captures) -> Vec<String> {
    (0..c.len()).map(|i| c.get(i).map_or(String::new(), |m| m.as_str().to_string())).collect()
}
pub fn all(p: &str, s: &str) -> Vec<Vec<String>> {
    rx(p).captures_iter(s).flatten().map(|c| groups(&c)).collect()
}
pub fn sub(p: &str, s: &str, with: &str) -> String {
    rx(p).replace_all(s, with).into_owned()
}
pub fn sub_fn(p: &str, s: &str, f: impl Fn(&[String]) -> String) -> String {
    rx(p).replace_all(s, |c: &Captures| f(&groups(c))).into_owned()
}
pub fn escape(s: &str) -> String {
    fancy_regex::escape(s).into_owned()
}

// ------------------------------------------------------------------ base64, liczby, czas
fn b64(url: bool) -> &'static GeneralPurpose {
    static STD: OnceLock<GeneralPurpose> = OnceLock::new();
    static URL: OnceLock<GeneralPurpose> = OnceLock::new();
    let cfg = GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true);
    if url { URL.get_or_init(|| GeneralPurpose::new(&alphabet::URL_SAFE, cfg)) } else { STD.get_or_init(|| GeneralPurpose::new(&alphabet::STANDARD, cfg)) }
}
pub fn b64_enc(d: &[u8]) -> String { b64(false).encode(d) }
pub fn b64_url(d: &[u8]) -> String { b64(true).encode(d).trim_end_matches('=').to_string() }
/// Rozumie oba alfabety i brakujące "=".
pub fn b64_dec(s: &str) -> Option<Vec<u8>> {
    let s: String = s.trim().trim_end_matches('=').chars().map(|c| match c { '+' => '-', '/' => '_', c => c }).collect();
    b64(true).decode(s).ok()
}
pub fn hex(d: &[u8]) -> String { d.iter().map(|b| format!("{b:02x}")).collect() }
pub fn unix() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
pub fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
/// Ułamek od 0 do 1.
pub fn chance() -> f64 { (random() >> 11) as f64 / (1u64 << 53) as f64 }
pub fn secs(s: f64) -> Duration { Duration::from_secs_f64(s.max(0.0)) }
pub fn nap(s: f64) { std::thread::sleep(secs(s)) }
/// Data i godzina tutejsza: rok, miesiąc, dzień, godzina, minuta, sekunda.
pub fn local_time() -> [u16; 6] {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
}
/// Tyle, ile napisał użytkownik: "250", "250,5" -> liczba całkowita.
pub fn loose_int(v: &J) -> Option<i64> {
    match v {
        J::Number(n) => n.as_f64().map(|f| f as i64),
        J::String(s) => s.trim().replace(',', ".").parse::<f64>().ok().filter(|f| f.is_finite()).map(|f| f as i64),
        _ => None,
    }
}
pub fn fmt(n: f64, per: &str) -> String {
    let mut n = n;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if n < 1000.0 || u == "TB" {
            return if u == "B" { format!("{} B{per}", n as i64) } else { format!("{n:.1} {u}{per}") };
        }
        n /= 1024.0;
    }
    String::new()
}

// ------------------------------------------------------------------ JSON
pub fn js<'a>(v: &'a J, k: &str) -> &'a str { v.get(k).and_then(J::as_str).unwrap_or("") }
pub fn ji(v: &J, k: &str) -> i64 { v.get(k).and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)).or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))).unwrap_or(0) }
pub fn jb(v: &J, k: &str) -> bool {
    match v.get(k) { Some(J::Bool(b)) => *b, Some(J::Number(n)) => n.as_f64() != Some(0.0), Some(J::String(s)) => !s.is_empty(), Some(J::Null) | None => false, Some(_) => true }
}
pub fn jlist<'a>(v: &'a J, k: &str) -> &'a [J] { v.get(k).and_then(J::as_array).map_or(&[], |a| a.as_slice()) }
pub fn jnums(v: &J, k: &str) -> Vec<i64> { jlist(v, k).iter().filter_map(loose_int).collect() }

// ------------------------------------------------------------------ pliki i ścieżki
/// Najpierw obok, potem podmiana: przerwany zapis nie zniszczy starego pliku.
pub fn save(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}
pub fn load_json(path: &Path) -> Option<J> {
    let t = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()
}
pub fn base_name(p: &str) -> &str { p.rsplit(['\\', '/']).next().unwrap_or(p) }
pub fn dir_name(p: &str) -> &str {
    let Some(i) = p.rfind(['\\', '/']) else { return "" };
    if i == 2 && p.as_bytes()[1] == b':' { &p[..3] } else { &p[..i] }
}
/// "folder/plik.txt" -> ("folder/plik", ".txt"); kropka na początku nazwy to jeszcze nie rozszerzenie.
pub fn split_ext(p: &str) -> (&str, &str) {
    let start = p.len() - base_name(p).len();
    let name = &p[start..];
    match name.rfind('.') {
        Some(i) if name[..i].chars().any(|c| c != '.') => (&p[..start + i], &p[start + i..]),
        _ => (p, ""),
    }
}
pub fn ext_of(p: &str) -> String { split_ext(p).1.trim_start_matches('.').to_lowercase() }
pub fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else if a.ends_with(['\\', '/']) { format!("{a}{b}") } else { format!("{a}\\{b}") }
}
pub fn is_abs(p: &str) -> bool { Path::new(p).is_absolute() }
/// Jak os.path.normpath: bez "." i "..", z odwrotnymi ukośnikami.
pub fn norm(p: &str) -> String {
    if p.is_empty() { return ".".into() }
    let p = p.replace('/', "\\");
    let (root, rest) = if p.starts_with("\\\\") {
        let mut it = p[2..].splitn(3, '\\');
        let r = format!("\\\\{}\\{}\\", it.next().unwrap_or(""), it.next().unwrap_or(""));
        (r, it.next().unwrap_or("").to_string())
    } else if p.len() >= 2 && p.as_bytes()[1] == b':' {
        let abs = p[2..].starts_with('\\');
        (format!("{}{}", &p[..2], if abs { "\\" } else { "" }), p[2..].trim_start_matches('\\').to_string())
    } else if let Some(r) = p.strip_prefix('\\') { ("\\".into(), r.to_string()) } else { (String::new(), p) };
    let mut out: Vec<&str> = vec![];
    for x in rest.split('\\') {
        match x {
            "" | "." => {}
            ".." if out.last().is_some_and(|l| *l != "..") => { out.pop(); }
            ".." if !root.is_empty() => {}
            x => out.push(x),
        }
    }
    let s = format!("{root}{}", out.join("\\"));
    if s.is_empty() { ".".into() } else { s }
}
/// Klucz do porównywania ścieżek (Windows nie rozróżnia wielkości liter).
pub fn path_key(p: &str) -> String {
    let full = std::path::absolute(p).map_or_else(|_| p.to_string(), |x| x.to_string_lossy().into_owned());
    norm(&full).to_lowercase()
}
pub fn names(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_or(vec![], |d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort();
    v
}
pub fn exists(p: &str) -> bool { std::fs::symlink_metadata(p).is_ok() }
pub fn is_file(p: &str) -> bool { Path::new(p).is_file() }
pub fn is_dir(p: &str) -> bool { Path::new(p).is_dir() }
pub fn file_size(p: &str) -> u64 { std::fs::metadata(p).map_or(0, |m| m.len()) }
/// Opis błędu systemu bez dopisku "(os error 5)".
pub fn io_text(e: &io::Error) -> String { sub(r"\s*\(os error -?\d+\)$", &e.to_string(), "").trim_end_matches('.').to_string() }

// ------------------------------------------------------------------ narzędzia
pub fn hidden(exe: &str) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(NO_WINDOW).stdin(Stdio::null());
    c
}
/// Uruchamia narzędzie i oddaje (kod, wyjście, błędy); po czasie je ubija.
pub fn run(mut c: Command, timeout: f64) -> io::Result<(i32, String, String)> {
    use std::io::Read;
    let mut p = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let read = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || { let mut b = vec![]; if let Some(mut r) = r { let _ = r.read_to_end(&mut b); } String::from_utf8_lossy(&b).into_owned() });
    let out = read(p.stdout.take().map(|x| Box::new(x) as _));
    let err = read(p.stderr.take().map(|x| Box::new(x) as _));
    let end = Instant::now() + secs(timeout);
    let code = loop {
        if let Some(s) = p.try_wait()? { break s.code().unwrap_or(1) }
        if Instant::now() > end {
            kill_tree(p.id());
            let _ = p.kill();
            let _ = p.wait();
            return Err(io::Error::new(io::ErrorKind::TimedOut, "timeout"));
        }
        nap(0.02);
    };
    Ok((code, out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}
/// yt-dlp.exe odpala drugi proces i ffmpeg, więc zamykam całe drzewo.
pub fn kill_tree(pid: u32) {
    let _ = hidden("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
pub fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().spawn(f);
}
