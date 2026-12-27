//! Aktualizacje z wydań na GitHubie: sprawdzenie, pobranie w tle, suma kontrolna i cicha instalacja.
//! Instalator uruchamia się dopiero, gdy program się zamyka; sam czeka na jego koniec i włącza nową wersję.
use crate::{films::root, net::{self, E, R}, sort::delete_tree, util::*};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, path::PathBuf, process::Stdio, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex}};

pub const REPO: &str = "Yasaiek/MegaBypass";
const SETUP: &str = "MegaBypass-Setup.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// "v1.10.2" -> [1, 10, 2]; coś innego niż trzy liczby -> None.
pub fn numbers(v: &str) -> Option<[u32; 3]> { cap(r"^v?(\d+)\.(\d+)\.(\d+)$", v.trim()).and_then(|m| Some([m[1].parse().ok()?, m[2].parse().ok()?, m[3].parse().ok()?])) }
#[derive(Clone)]
struct S { state: &'static str, new: String, pct: u64, error: String, file: Option<(PathBuf, String)> }
pub struct Updater { folder: PathBuf, pub can_install: bool, version: String, api: String, files: String, s: Mutex<S>, busy: AtomicBool, emit: Box<dyn Fn(J) + Send + Sync> }

impl Updater {
    pub fn new(folder: PathBuf, emit: Box<dyn Fn(J) + Send + Sync>) -> Arc<Updater> {
        // do testów: inny numer wersji
        let version = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_VERSION").ok() } else { None }.unwrap_or(VERSION.into());
        Arc::new(Updater { folder, can_install: root().join("unins000.exe").is_file(), version, api: format!("https://api.github.com/repos/{REPO}/releases/latest"), files: format!("https://github.com/{REPO}/releases/download/v"), s: Mutex::new(S { state: "idle", new: String::new(), pct: 0, error: String::new(), file: None }), busy: AtomicBool::new(false), emit })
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
    fn open_at(&self, url: &str) -> R<(String, net::Resp)> {
        let (u, r) = net::open(url, &[("User-Agent", "MegaBypass")], None, 30.0)?;
        let host = net::Url::parse(&u).filter(|u| u.https).map_or(String::new(), |u| u.host.to_lowercase());
        if host == "github.com" || host == "api.github.com" || host.ends_with(".githubusercontent.com") { Ok((u, r)) } else { Err(E::msg(format!("zły adres: {host}"))) }
    }
    /// Numer najnowszego wydania. Zwykła strona przekierowuje na nie i nie ma limitu, a API pozwala tylko
    /// na 60 zapytań na godzinę z całego łącza, więc zostaje na zapas.
    fn latest(&self) -> R<String> {
        if let Some(m) = self.open_at(&format!("https://github.com/{REPO}/releases/latest")).ok().and_then(|(u, _)| cap(r"/releases/tag/(v?\d+\.\d+\.\d+)$", &u)) { return Ok(m[1].clone()) }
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
        let new = numbers(&self.latest()?).filter(|n| Some(*n) > numbers(&self.version));
        let Some([a, b, c]) = new else { self.set(|s| { s.state = "latest"; s.new.clear() }); return Ok(()) };
        let name = format!("{a}.{b}.{c}");
        { let s = lock(&self.s); if s.state == "ready" && s.new == name { return Ok(()) } }
        self.set(|s| (s.state, s.new, s.pct) = ("found", name.clone(), 0));
        if download && self.can_install { self.download(&name)? }
        Ok(())
    }
    fn download(&self, name: &str) -> R<()> {
        let base = format!("{}{name}/", self.files);
        let text = String::from_utf8_lossy(&self.open(&format!("{base}SHA256.txt"))?.read_all(4096)?).into_owned();
        let want = cap(&format!(r"\b([0-9a-fA-F]{{64}})\b\s+\*?{}", escape(SETUP)), &text).ok_or_else(|| E::msg("wydanie nie ma sumy kontrolnej"))?[1].to_lowercase();
        let path = self.folder.join(format!("MegaBypass-{name}.exe"));
        std::fs::create_dir_all(&self.folder)?;
        if sum(&path).ok().as_ref() != Some(&want) {
            let dir = self.folder.to_string_lossy().into_owned();
            for n in names(&dir).iter().filter(|n| n.starts_with("MegaBypass-")) { let _ = std::fs::remove_file(self.folder.join(n)); }
            let part = path.with_extension("part");
            let mut r = self.open(&format!("{base}{SETUP}"))?;
            let size: u64 = r.header("Content-Length").parse().unwrap_or(0);
            let (mut f, mut h, mut got, mut shown, mut buf) = (std::fs::File::create(&part)?, Sha256::new(), 0u64, u64::MAX, vec![0; 1 << 18]);
            loop {
                let n = r.read(&mut buf)?;
                if n == 0 { break }
                got += n as u64;
                if got > 1 << 30 { return Err(E::msg("plik jest za duży")) }
                f.write_all(&buf[..n])?;
                h.update(&buf[..n]);
                let pct = if size > 0 { (got * 100 / size).min(100) } else { 0 };
                if pct != shown { shown = pct; self.set(|s| (s.state, s.pct) = ("downloading", pct)) }
            }
            drop(f);
            if hex(&h.finalize()) != want { let _ = std::fs::remove_file(&part); return Err(E::msg("zła suma kontrolna")) }
            std::fs::rename(&part, &path)?;
        }
        self.set(|s| { s.state = "ready"; s.pct = 100; s.file = Some((path, want)) });
        Ok(())
    }
    /// Uruchamia instalator, który poczeka, aż ten program się zamknie. Zaraz potem trzeba zakończyć program.
    pub fn launch(&self, shown: bool) -> R<()> {
        if cfg!(debug_assertions) && std::env::var_os("MEGABYPASS_FAKE_UPDATE").is_some() { return Ok(()) }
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
fn sum(path: &std::path::Path) -> std::io::Result<String> { let mut h = Sha256::new(); std::io::copy(&mut std::fs::File::open(path)?, &mut h)?; Ok(hex(&h.finalize())) }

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
}
