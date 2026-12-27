//! Aktualizacje z wydań na GitHubie: sprawdzenie, pobranie w tle, suma kontrolna i cicha instalacja.
//! Instalator uruchamia się dopiero, gdy program się zamyka; sam czeka na jego koniec i włącza nową wersję.
use crate::{films::root, net::{self, E, R}, sort::delete_tree, util::*};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{io::Read, os::windows::fs::FileExt, path::{Path, PathBuf}, process::Stdio, sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Arc, Mutex}};

pub const REPO: &str = "Yasaiek/MegaBypass";
const SETUP: &str = "MegaBypass-Setup.exe";
/// To samo bez narzędzi do filmów (yt-dlp, ffmpeg, deno): kilka MB zamiast ponad stu. Tylko gdy te na dysku są takie jak w wydaniu.
const LIGHT: &str = "MegaBypass-Update.exe";
/// Świeżego pliku GitHub nie ma jeszcze blisko użytkownika i jedno połączenie potrafi się wlec, dlatego idzie kilka naraz, po kawałku.
const LINES: usize = 8;
const PIECE: u64 = 2 << 20;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// "v1.10.2" -> [1, 10, 2]; coś innego niż trzy liczby -> None.
pub fn numbers(v: &str) -> Option<[u32; 3]> { cap(r"^v?(\d+)\.(\d+)\.(\d+)$", v.trim()).and_then(|m| Some([m[1].parse().ok()?, m[2].parse().ok()?, m[3].parse().ok()?])) }
#[derive(Clone)]
struct S { state: &'static str, new: String, pct: u64, error: String, file: Option<(PathBuf, String)> }
pub struct Updater { folder: PathBuf, tools: PathBuf, pub can_install: bool, version: String, page: String, api: String, files: String, s: Mutex<S>, busy: AtomicBool, emit: Box<dyn Fn(J) + Send + Sync> }

impl Updater {
    pub fn new(folder: PathBuf, emit: Box<dyn Fn(J) + Send + Sync>) -> Arc<Updater> {
        // do testów: inny numer wersji
        let version = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_VERSION").ok() } else { None }.unwrap_or(VERSION.into());
        let (mut page, mut api, mut files) = (format!("https://github.com/{REPO}/releases/latest"), format!("https://api.github.com/repos/{REPO}/releases/latest"), format!("https://github.com/{REPO}/releases/download/v"));
        // do testów: zmyślone wydania zamiast GitHuba
        let fake = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_RELEASES").ok() } else { None };
        if let Some(u) = &fake { (page, api, files) = (format!("{u}/page"), format!("{u}/api"), format!("{u}/v")) }
        Arc::new(Updater { folder, tools: root().join("tools"), can_install: fake.is_some() || root().join("unins000.exe").is_file(), version, page, api, files, s: Mutex::new(S { state: "idle", new: String::new(), pct: 0, error: String::new(), file: None }), busy: AtomicBool::new(false), emit })
    }
    pub fn state(&self) -> J { let s = lock(&self.s); json!({"state": s.state, "version": self.version, "new": s.new, "pct": s.pct, "error": s.error, "install": self.can_install}) }
    pub fn is(&self) -> &'static str { lock(&self.s).state }
    fn set(&self, f: impl FnOnce(&mut S)) { f(&mut lock(&self.s)); (self.emit)(self.state()) }
    pub fn fail(&self, why: String) { self.set(|s| (s.state, s.error) = ("error", why)) }

    /// Ile razy próbowałem daną wersję: nieudana instalacja nie może wracać w kółko.
    fn tries(&self) -> i64 { load_json(&self.folder.join("proby.json")).filter(|d| js(d, "version") == lock(&self.s).new).map_or(0, |d| ji(&d, "n")) }
    pub fn may_auto(&self) -> bool { self.is() == "ready" && self.tries() < 2 }
    /// Po udanej aktualizacji instalator jest już niepotrzebny.
    pub fn clean(&self) { if matches!(self.is(), "idle" | "latest") { delete_tree(&self.folder.to_string_lossy()) } }

    fn open(&self, url: &str) -> R<net::Resp> { self.open_at(url).map(|x| x.1) }
    fn open_at(&self, url: &str) -> R<(String, net::Resp)> { self.open_part(url, "") }
    fn open_part(&self, url: &str, range: &str) -> R<(String, net::Resp)> {
        let mut h = vec![("User-Agent", "MegaBypass")];
        if !range.is_empty() { h.push(("Range", range)) }
        let (u, r) = net::open(url, &h, None, 30.0)?;
        if cfg!(debug_assertions) && u.starts_with("http://127.0.0.1:") { return Ok((u, r)) }
        let host = net::Url::parse(&u).filter(|u| u.https).map_or(String::new(), |u| u.host.to_lowercase());
        if host == "github.com" || host == "api.github.com" || host.ends_with(".githubusercontent.com") { Ok((u, r)) } else { Err(E::msg(format!("zły adres: {host}"))) }
    }
    /// Numer najnowszego wydania. Zwykła strona przekierowuje na nie i nie ma limitu, a API pozwala tylko
    /// na 60 zapytań na godzinę z całego łącza, więc zostaje na zapas.
    fn latest(&self) -> R<String> {
        if let Some(m) = self.open_at(&self.page).ok().and_then(|(u, _)| cap(r"/releases/tag/(v?\d+\.\d+\.\d+)$", &u)) { return Ok(m[1].clone()) }
        let info: J = serde_json::from_slice(&self.open(&self.api)?.read_all(1 << 20)?)?;
        Ok(js(&info, "tag_name").into())
    }
    /// Lista zmian z GitHuba dla wersji, której jeszcze nie ma na dysku (oba pliki naraz, puste = nie udało się).
    pub fn news(&self) -> J {
        let new = lock(&self.s).new.clone();
        if new.is_empty() { return json!({"en": "", "pl": ""}) }
        let get = |f: &str| self.open(&format!("https://raw.githubusercontent.com/{REPO}/v{new}/{f}")).ok().and_then(|mut r| r.read_all(1 << 20).ok()).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned());
        std::thread::scope(|t| { let pl = t.spawn(|| get("CHANGELOG.pl.md")); json!({"en": get("CHANGELOG.md"), "pl": pl.join().unwrap_or_default()}) })
    }
    /// W tle: sprawdza i, gdy download, od razu pobiera. Drugie wywołanie w trakcie nic nie robi.
    pub fn check(self: &Arc<Self>, download: bool) {
        if self.busy.swap(true, SeqCst) { return }
        let me = self.clone();
        spawn(move || { if let Err(e) = me.work(download) { me.fail(e.text()) } me.busy.store(false, SeqCst) });
    }
    fn work(&self, download: bool) -> R<()> {
        if self.is() != "ready" { self.set(|s| { s.state = "checking"; s.error.clear() }) }
        let newest = match self.latest() {
            Err(_) if self.is() == "ready" => { self.set(|_| {}); return Ok(()) } // GitHub nie odpowiada: zostaje ta, która już czeka
            r => r?,
        };
        let new = numbers(&newest).filter(|n| Some(*n) > numbers(&self.version));
        let Some([a, b, c]) = new else { self.set(|s| { s.state = "latest"; s.new.clear() }); return Ok(()) };
        let name = format!("{a}.{b}.{c}");
        { let s = lock(&self.s); if s.state == "ready" && s.new == name { drop(s); self.set(|_| {}); return Ok(()) } }
        self.set(|s| (s.state, s.new, s.pct) = ("found", name.clone(), 0));
        if download && self.can_install { self.download(&name)? }
        Ok(())
    }
    fn download(&self, name: &str) -> R<()> {
        let base = format!("{}{name}/", self.files);
        let text = String::from_utf8_lossy(&self.open(&format!("{base}SHA256.txt"))?.read_all(4096)?).into_owned();
        let sums = |f: &str| cap(&format!(r"\b([0-9a-fA-F]{{64}})\b\s+\*?{}(?:\s|$)", escape(f)), &text).map(|m| m[1].to_lowercase());
        let light = sums(LIGHT).filter(|_| same_tools(&text, &self.tools));
        let (file, want) = match light { Some(w) => (LIGHT, w), None => (SETUP, sums(SETUP).ok_or_else(|| E::msg("wydanie nie ma sumy kontrolnej"))?) };
        let path = self.folder.join(format!("MegaBypass-{name}.exe"));
        std::fs::create_dir_all(&self.folder)?;
        if sum(&path).ok().as_ref() != Some(&want) {
            let dir = self.folder.to_string_lossy().into_owned();
            for n in names(&dir).iter().filter(|n| n.starts_with("MegaBypass-")) { let _ = std::fs::remove_file(self.folder.join(n)); }
            let part = path.with_extension("part");
            self.fetch(&format!("{base}{file}"), &part)?;
            if sum(&part)? != want { let _ = std::fs::remove_file(&part); return Err(E::msg("zła suma kontrolna")) }
            std::fs::rename(&part, &path)?;
        }
        self.set(|s| { s.state = "ready"; s.pct = 100; s.file = Some((path, want)) });
        Ok(())
    }
    /// Pobiera plik kilkoma połączeniami naraz. Gdy któreś się wlecze albo zerwie, resztę kawałków biorą pozostałe.
    fn fetch(&self, url: &str, to: &Path) -> R<()> {
        // adres po przekierowaniu i rozmiar; dalej wszystkie połączenia idą już wprost do pliku
        let (at, mut first) = self.open_part(url, "bytes=0-0")?;
        let f = std::fs::File::create(to)?;
        let (got, shown) = (AtomicU64::new(0), Mutex::new(u64::MAX));
        let size = cap(r"/(\d+)$", first.header("Content-Range")).and_then(|m| m[1].parse::<u64>().ok()).filter(|_| first.status == 206);
        let total = size.unwrap_or_else(|| first.header("Content-Length").parse().unwrap_or(0));
        if total > 1 << 30 { return Err(E::msg("plik jest za duży")) }
        let tell = || {
            let pct = if total > 0 { (got.load(SeqCst) * 100 / total).min(100) } else { 0 };
            let mut s = lock(&shown);
            if *s == u64::MAX || pct > *s { *s = pct; self.set(|s| (s.state, s.pct) = ("downloading", pct)) }
        };
        tell();
        // zapisuje od podanego miejsca; oddaje, dokąd doszło
        let pour = |r: &mut net::Resp, from: u64, end: u64| -> (u64, R<()>) {
            let (mut at, mut buf) = (from, vec![0; 1 << 16]);
            while at < end {
                let room = buf.len().min((end - at).min(1 << 20) as usize);
                let n = match r.read(&mut buf[..room]) { Ok(0) => break, Ok(n) => n, Err(e) => return (at, Err(e.into())) };
                let mut done = 0;
                while done < n { match f.seek_write(&buf[done..n], at + done as u64) { Ok(k) if k > 0 => done += k, Ok(_) => return (at, Err(E::msg("nie da się zapisać pliku"))), Err(e) => return (at, Err(e.into())) } }
                at += n as u64;
                got.fetch_add(n as u64, SeqCst);
                tell();
            }
            (at, Ok(()))
        };
        let Some(size) = size else { return pour(&mut first, 0, 1 << 30).1 }; // serwer nie dzieli pliku: po staremu, jednym ciągiem
        drop(first);
        let (next, bad) = (AtomicU64::new(0), Mutex::new(None));
        std::thread::scope(|t| for _ in 0..LINES.min(size.div_ceil(PIECE) as usize) {
            t.spawn(|| while lock(&bad).is_none() {
                let from = next.fetch_add(1, SeqCst) * PIECE;
                if from >= size { return }
                let (end, mut at_byte, mut tries) = ((from + PIECE).min(size), from, 0);
                while at_byte < end {
                    let r = self.open_part(&at, &format!("bytes={at_byte}-{}", end - 1)).and_then(|(_, mut r)| {
                        if r.status != 206 { return Err(E::Http(r.status)) }
                        let (now, r) = pour(&mut r, at_byte, end);
                        if now > at_byte { (at_byte, tries) = (now, 0) }
                        r
                    });
                    if at_byte >= end { break }
                    tries += 1;
                    if tries > 5 { lock(&bad).get_or_insert(r.err().unwrap_or_else(|| E::msg("połączenie się zerwało"))); return }
                    nap(0.5 * tries as f64);
                }
            });
        });
        match bad.into_inner().unwrap_or_else(|e| e.into_inner()) { Some(e) => Err(e), None => Ok(()) }
    }
    /// Uruchamia instalator, który poczeka, aż ten program się zamknie. Zaraz potem trzeba zakończyć program.
    pub fn launch(&self, shown: bool) -> R<()> {
        if cfg!(debug_assertions) && std::env::var_os("MEGABYPASS_FAKE_UPDATE").is_some() {
            if self.is() == "ready" { std::fs::write(self.folder.join("proby.json"), json!({"version": lock(&self.s).new, "n": 1}).to_string())? }
            return Ok(());
        }
        let s = lock(&self.s).clone();
        let Some((file, want)) = s.file.filter(|f| s.state == "ready" && sum(&f.0).is_ok_and(|x| x == f.1)) else { return Err(E::msg("instalator jest uszkodzony")) };
        let _ = want;
        std::fs::write(self.folder.join("proby.json"), json!({"version": s.new, "n": self.tries() + 1}).to_string())?;
        let mut c = std::process::Command::new(&file);
        c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER", "/FORCECLOSEAPPLICATIONS"])
            .arg(format!("/waitpid={}", std::process::id())).arg(format!("/relaunch={}", if shown { "show" } else { "tray" }))
            .arg(format!("/LOG={}", self.folder.join("instalacja.log").display())).arg(format!("/DIR={}", root().display()))
            .current_dir(&self.folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        c.spawn()?;
        Ok(())
    }
}
/// Czy narzędzia na dysku są dokładnie takie, jak wypisane w SHA256.txt („suma  tools/plik”).
fn same_tools(text: &str, dir: &Path) -> bool {
    let list: Vec<_> = text.lines().filter_map(|l| cap(r"^([0-9a-fA-F]{64})\s+tools/([\w.-]+)\s*$", l)).collect();
    !list.is_empty() && list.iter().all(|m| dir.join(&m[2]).is_file()) && list.iter().all(|m| sum(&dir.join(&m[2])).is_ok_and(|x| x == m[1].to_lowercase()))
}
fn sum(path: &Path) -> std::io::Result<String> { let mut h = Sha256::new(); std::io::copy(&mut std::fs::File::open(path)?, &mut h)?; Ok(hex(&h.finalize())) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Musi działać także wtedy, gdy API odmawia (403 po 60 zapytaniach na godzinę).
    #[test]
    #[ignore]
    fn latest() {
        let u = Updater::new(std::env::temp_dir().join("mb-latest"), Box::new(|_| {}));
        println!("API: {}", self::Updater::open(&u, &u.api).map_or_else(|e| e.text(), |_| "działa".into()));
        let v = u.latest().map_err(|e| e.text()).unwrap();
        println!("najnowsza: {v}");
        assert!(numbers(&v) >= Some([2, 0, 1]));
    }
    /// Prawdziwy GitHub, więc tylko na żądanie: cargo test news -- --ignored
    #[test]
    #[ignore]
    fn news() {
        let u = Updater::new(std::env::temp_dir().join("mb-news"), Box::new(|_| {}));
        assert_eq!(js(&u.news(), "en"), "");
        lock(&u.s).new = "2.0.0".into();
        let n = u.news();
        assert!(js(&n, "en").contains("## 2.0.0\n- ⚡ **Rewritten") && js(&n, "pl").contains("## 2.0.0\n- ⚡ **Napisany"));
        lock(&u.s).new = "99.0.0".into();
        assert_eq!(js(&u.news(), "pl"), "");
    }

    /// Prawdziwy GitHub: cargo test real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real() {
        let dir = std::env::temp_dir().join("mb-real");
        std::fs::create_dir_all(&dir).unwrap();
        let u = Updater::new(dir.clone(), Box::new(|_| {}));
        let t = std::time::Instant::now();
        let base = format!("{}2.1.0/", u.files);
        u.fetch(&format!("{base}{SETUP}"), &dir.join("x.part")).map_err(|e| e.text()).unwrap();
        println!("{} B w {:.1} s", dir.join("x.part").metadata().unwrap().len(), t.elapsed().as_secs_f64());
        let want = String::from_utf8_lossy(&u.open(&format!("{base}SHA256.txt")).ok().unwrap().read_all(4096).unwrap()).into_owned();
        assert!(want.starts_with(&sum(&dir.join("x.part")).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// Mały serwer: kawałki pliku, pierwsze połączenie się wlecze, co piąte zrywa w połowie. range = false: oddaje tylko całość.
    fn server(files: std::collections::HashMap<String, Vec<u8>>, range: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, log, files) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(vec![])), Arc::new(files));
        let seen = log.clone();
        spawn(move || for (n, c) in l.incoming().flatten().enumerate() {
            let (files, seen) = (files.clone(), seen.clone());
            spawn(move || {
                let mut r = BufReader::new(c.try_clone().unwrap());
                let (mut path, mut part) = (String::new(), None);
                for l in r.by_ref().lines().map_while(Result::ok) {
                    if l.is_empty() { break }
                    if let Some(m) = cap(r"^GET /\S*?([^/\s]+) ", &l) { path = m[1].clone() }
                    if let Some(m) = cap(r"(?i)^range: bytes=(\d+)-(\d+)", &l) { part = Some((m[1].parse::<usize>().unwrap(), m[2].parse::<usize>().unwrap())) }
                }
                let mut c = c;
                lock(&seen).push(path.clone());
                let Some(b) = files.get(&path) else { let _ = c.write_all(b"HTTP/1.1 404 X\r\nContent-Length: 0\r\n\r\n"); return };
                let (head, body) = match part.filter(|_| range) {
                    Some((a, z)) => (format!("206 X\r\nContent-Range: bytes {a}-{z}/{}", b.len()), &b[a..=z]),
                    None => ("200 X".into(), &b[..]),
                };
                let _ = c.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
                if part.is_some() && body.len() > 1 && n % 5 == 4 { let _ = c.write_all(&body[..body.len() / 2]); return }
                if part.is_some() && body.len() > 1 && n == 3 { for p in body.chunks(body.len() / 10 + 1) { if c.write_all(p).is_err() { return } nap(0.2) } return }
                let _ = c.write_all(body);
            });
        });
        (port, log)
    }
    /// Czeka już pobrana wersja, a w międzyczasie wyszła nowsza: instaluje się nowsza.
    #[test]
    fn newest() {
        let dir = std::env::temp_dir().join(format!("mb-newest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let exe = |v: &str| format!("instalator {v}").into_bytes();
        let release = |v: &str| server([("api".to_string(), format!("{{\"tag_name\":\"v{v}\"}}").into_bytes()), ("SHA256.txt".to_string(), format!("{}  {SETUP}\n", hex(&Sha256::digest(exe(v)))).into_bytes()), (SETUP.to_string(), exe(v))].into(), true).0;
        let seen = Arc::new(Mutex::new(vec![]));
        let s = seen.clone();
        let mut u = Arc::into_inner(Updater::new(dir.clone(), Box::new(move |j| lock(&s).push(js(&j, "state").to_string())))).unwrap();
        (u.can_install, u.version, u.tools) = (true, "9.1.0".into(), dir.join("tools"));
        let mut go = |port: u16| {
            (u.page, u.api, u.files) = (format!("http://127.0.0.1:{port}/page"), format!("http://127.0.0.1:{port}/api"), format!("http://127.0.0.1:{port}/v"));
            lock(&seen).clear();
            assert!(u.work(true).is_ok());
            assert_eq!(lock(&seen).last().map(String::as_str), Some("ready"), "okno musi usłyszeć, że można instalować");
            let s = lock(&u.s).clone();
            (s.new, std::fs::read(s.file.unwrap().0).unwrap())
        };
        assert_eq!(go(release("9.2.0")), ("9.2.0".into(), exe("9.2.0")));
        let port = release("9.3.0");
        assert_eq!(go(port), ("9.3.0".into(), exe("9.3.0")));
        assert_eq!(go(port).0, "9.3.0"); // ta sama: nie pobiera drugi raz, ale daje znać
        assert_eq!(go(1), ("9.3.0".into(), exe("9.3.0"))); // GitHub nie odpowiada
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn downloading() {
        let dir = std::env::temp_dir().join(format!("mb-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tools")).unwrap();
        let (big, small, tool): (Vec<u8>, Vec<u8>, _) = ((0..(23u32 << 20) + 77).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect(), vec![7; 3 << 20], b"narzedzie".to_vec());
        let h = |b: &[u8]| hex(&Sha256::digest(b));
        let list = format!("{}  {SETUP}\r\n{}  {LIGHT}\r\n{}  tools/yt-dlp.exe\r\n", h(&big), h(&small), h(&tool));
        let run = |range: bool, list: &str, name: &str| {
            let (port, log) = server([("SHA256.txt".to_string(), list.as_bytes().to_vec()), (SETUP.to_string(), big.clone()), (LIGHT.to_string(), small.clone())].into(), range);
            let steps = Arc::new(Mutex::new(vec![]));
            let s = steps.clone();
            let mut u = Arc::into_inner(Updater::new(dir.join("pobrane"), Box::new(move |j| lock(&s).push(ji(&j, "pct"))))).unwrap();
            (u.files, u.tools) = (format!("http://127.0.0.1:{port}/v"), dir.join("tools"));
            let r = u.download(name).map(|_| std::fs::read(dir.join("pobrane").join(format!("MegaBypass-{name}.exe"))).unwrap());
            assert!(lock(&steps).is_sorted(), "postęp nie może się cofać");
            let log = lock(&log).clone();
            (r, log)
        };
        // nie ma narzędzi: pełny, w kawałkach, mimo wolnych i zerwanych połączeń
        let (r, log) = run(true, &list, "9.0.0");
        assert!(r.ok().unwrap() == big && log.iter().filter(|x| *x == SETUP).count() > 12 && !log.contains(&LIGHT.to_string()));
        assert!(run(false, &list, "9.0.1").0.ok().unwrap() == big); // serwer bez kawałków
        // takie same narzędzia: mały; inne albo stare wydanie bez małego: pełny
        std::fs::write(dir.join("tools/yt-dlp.exe"), &tool).unwrap();
        let (r, log) = run(true, &list, "9.0.2");
        assert!(r.ok().unwrap() == small && !log.contains(&SETUP.to_string()));
        assert!(run(true, &format!("{}  {SETUP}\n", h(&big)), "9.0.3").0.ok().unwrap() == big);
        std::fs::write(dir.join("tools/yt-dlp.exe"), b"starsze").unwrap();
        assert!(run(true, &list, "9.0.4").0.ok().unwrap() == big);
        // podmieniony plik nie przechodzi
        assert!(run(true, &format!("{}  {SETUP}\n", h(&small)), "9.0.5").0.is_err() && !dir.join("pobrane/MegaBypass-9.0.5.exe").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
