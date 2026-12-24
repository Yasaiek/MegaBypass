//! Odbiór linków z rozszerzenia do przeglądarki i pobieranie przez nią. Słucha tylko na 127.0.0.1.
//!
//! Zwykła strona internetowa tu nie trafi: nagłówka X-MegaBypass przeglądarka nie pozwoli jej wysłać bez zgody
//! serwera (a tej nie ma), a do tego sprawdzam, skąd przyszło zapytanie.
use crate::{films, hosts::{self, Browser}, net::{self, E, R}, util::*};
use serde_json::json;
use std::{collections::{BTreeMap, HashMap}, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, sync::{atomic::{AtomicBool, AtomicU16, Ordering::SeqCst}, mpsc, Arc, Condvar, Mutex}, time::{Duration, Instant}};

const FOX: &str = "Zen / Firefox"; // Zen przedstawia się jako Firefox
pub const PORT: u16 = 47814; // ten sam numer ma extensions/source/background.js
type Answer = (u16, String, String, Vec<u8>); // status, adres po przekierowaniach, typ, treść
#[derive(Default)]
struct S { waiting: Vec<J>, jobs: Vec<J>, asked: HashMap<u64, mpsc::Sender<Answer>>, number: u64, seen: Option<Instant>, browsers: BTreeMap<String, Seen>, online: String, looked: Option<Instant> }
struct Seen { at: Instant, version: String, fox: bool }
const ONLINE: &str = "https://yasaiek.github.io/MegaBypass/ext/updates.json"; // z tego samego pliku aktualizuje się Zen i Firefox
pub struct Links { me: std::sync::Weak<Links>, s: Mutex<S>, news: Condvar, key: String, port: AtomicU16, closed: AtomicBool, emit: Box<dyn Fn(&str, J) + Send + Sync>, settings: Arc<crate::app::Settings> }

struct Req { method: String, path: String, head: HashMap<String, String> }
impl Req { fn h(&self, k: &str) -> &str { self.head.get(k).map_or("", |s| s) } }

impl Links {
    pub fn start(port: u16, settings: Arc<crate::app::Settings>, emit: Box<dyn Fn(&str, J) + Send + Sync>) -> Arc<Links> {
        let me = Arc::new_cyclic(|w| Links { me: w.clone(), s: Default::default(), news: Condvar::new(), key: format!("{:016x}{:016x}", random(), random()), port: AtomicU16::new(0), closed: AtomicBool::new(false), emit, settings });
        match TcpListener::bind(("127.0.0.1", port)) {
            Err(_) => (me.emit)("log", json!({"type": "warn", "text": format!("rozszerzenie nie zadziała: port {port} jest zajęty")})),
            Ok(l) => {
                me.port.store(l.local_addr().map_or(port, |a| a.port()), SeqCst);
                let s = me.clone();
                spawn(move || for c in l.incoming() {
                    if s.closed.load(SeqCst) { return }
                    if let Ok(c) = c { let s = s.clone(); spawn(move || { let _ = s.serve(c); }) }
                });
            }
        }
        me
    }
    pub fn close(&self) { self.closed.store(true, SeqCst); let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port.load(SeqCst)).into(), Duration::from_millis(200)); }
    fn host(&self) -> String { format!("127.0.0.1:{}", self.port.load(SeqCst)) }

    fn serve(&self, mut c: TcpStream) -> std::io::Result<()> {
        c.set_read_timeout(Some(Duration::from_secs(10)))?;
        c.set_write_timeout(Some(Duration::from_secs(120)))?;
        let mut r = BufReader::new(c.try_clone()?);
        let mut line = || -> std::io::Result<String> { let mut b = vec![]; (&mut r).take(65536).read_until(b'\n', &mut b)?; Ok(String::from_utf8_lossy(&b).trim_end().to_string()) };
        let first = line()?;
        let mut p = first.split(' ');
        let mut q = Req { method: p.next().unwrap_or("").into(), path: p.next().unwrap_or("").into(), head: HashMap::new() };
        for _ in 0..200 {
            let l = line()?;
            if l.is_empty() { break }
            if let Some((k, v)) = l.split_once(':') { q.head.insert(k.trim().to_lowercase(), v.trim().into()); }
        }
        let (code, kind, body) = self.answer(&q, &mut r);
        let reason = match code { 200 => "OK", 206 => "Partial Content", 400 => "Bad Request", 403 => "Forbidden", 404 => "Not Found", _ => "Status" };
        c.write_all(format!("HTTP/1.1 {code} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes())?;
        if q.method != "HEAD" { c.write_all(&body)? }
        c.flush()
    }
    fn answer(&self, q: &Req, r: &mut dyn Read) -> (u16, String, Vec<u8>) {
        let say = |code: u16, j: J| (code, "application/json; charset=utf-8".to_string(), j.to_string().into_bytes());
        let host = q.h("host") == self.host();
        if matches!(q.method.as_str(), "GET" | "HEAD") && host && q.path.starts_with(&format!("/film/{}/", self.key)) { return self.film(q) }
        let ok = host && q.h("x-megabypass") == "1" && hit(r"^(?:(?:moz|chrome)-extension://.*|null)?$", q.h("origin"));
        if !ok { return say(403, json!({"ok": false})) }
        let size = q.h("content-length").parse::<u64>().unwrap_or(0);
        let read = |r: &mut dyn Read| { let mut b = vec![]; r.take(size).read_to_end(&mut b).ok().filter(|n| *n as u64 == size).map(|_| b) };
        let confused = || say(400, json!({"ok": false, "error": "nie rozumiem tego, co przyszło z rozszerzenia"}));
        match (q.method.as_str(), q.path.as_str()) {
            ("GET", "/ping") => say(200, json!({"ok": true, "app": crate::app::APP_NAME, "version": crate::update::VERSION, "ext": self.wanted(browser(q).2)})),
            ("GET", "/work") => { let who = browser(q); self.met(&who); let w = self.give(); self.met(&who); say(200, json!({"work": w})) }
            ("POST", p) if p.starts_with("/work/") && size <= 200_000_000 => {
                let (Ok(num), Some(body)) = (p[6..].parse::<u64>(), read(r)) else { return confused() };
                let asked = lock(&self.s).asked.remove(&num);
                if let Some(a) = asked { let _ = a.send((q.h("x-status").parse().unwrap_or(0), net::unquote(q.h("x-url")), net::unquote(q.h("x-type")), body)); }
                say(200, json!({"ok": true}))
            }
            ("POST", "/add") if size > 0 && size <= 500_000 => match read(r).and_then(|b| serde_json::from_slice::<J>(&b).ok()).filter(|j| j["items"].is_array()) { Some(j) => say(200, self.push(jlist(&j, "items"))), None => confused() },
            _ => say(403, json!({"ok": false})),
        }
    }
    /// yt-dlp czyta stąd film, który kawałek po kawałku pobiera przeglądarka.
    fn film(&self, q: &Req) -> (u16, String, Vec<u8>) {
        let code = q.path.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("");
        let Some(url) = b64_dec(code).and_then(|b| String::from_utf8(b).ok()) else { return (503, "application/octet-stream".into(), vec![]) };
        match self.fetch(&url, q.h("range")) {
            Err(_) => (503, "application/octet-stream".into(), vec![]),
            Ok((status, real, kind, body)) => {
                let status = if status == 0 { 502 } else { status };
                if body.starts_with(b"#EXTM3U") { return (status, "application/vnd.apple.mpegurl".into(), self.rewrite(&String::from_utf8_lossy(&body), if real.is_empty() { &url } else { &real }).into_bytes()) }
                (status, if hit(r"^[\w./+; =-]+$", &kind) { kind } else { "application/octet-stream".into() }, body)
            }
        }
    }
    fn push(&self, items: &[J]) -> J {
        let s = self.settings.all();
        if jb(&s, "anime") && js(&s, "animeName").trim().is_empty() { return json!({"ok": false, "error": "wpisz najpierw w MegaBypass nazwę serii"}) }
        let cut = |v: &J, k: &str, n: usize| js(v, k).chars().take(n).collect::<String>();
        let out: Vec<J> = items.iter().take(100).filter_map(|i| {
            let url = js(i, "url").trim();
            (hit(r"^https?://[^\s\x00-\x1f]+$", url) && url.len() < 4000).then(|| json!({"url": url, "stream": hosts::clean_stream(&i["stream"]).map(|f| f.json()), "title": cut(i, "title", 200), "page": cut(i, "page", 1000), "single": i["single"] == true}))
        }).collect();
        if out.is_empty() { return json!({"ok": false, "error": "nie było w tym żadnego linku"}) }
        let n = out.len();
        lock(&self.s).waiting.extend(out);
        (self.emit)("browser", json!({}));
        json!({"ok": true, "count": n})
    }
    /// Linki dla panelu, także te, które przyszły, zanim wstał.
    pub fn take(&self) -> Vec<J> { std::mem::take(&mut lock(&self.s).waiting) }

    // ---- czy rozszerzenie jest w przeglądarce
    fn met(&self, who: &(String, String, bool)) { lock(&self.s).browsers.insert(who.0.clone(), Seen { at: Instant::now(), version: who.1.clone(), fox: who.2 }); }
    pub fn extension(&self) -> J {
        let (chrome, fox) = (self.wanted(false), self.wanted(true));
        let list: Vec<J> = lock(&self.s).browsers.iter().filter(|b| b.1.at.elapsed().as_secs() < 30).map(|(n, b)| {
            let want = if b.fox { &fox } else { &chrome };
            json!({"name": n, "version": b.version, "want": want, "fox": b.fox, "old": num(&b.version) < num(want)})
        }).collect();
        json!({"on": !list.is_empty(), "list": list})
    }
    /// Jaka wersja rozszerzenia powinna być w przeglądarce. Chrome i pochodne biorą ją z folderu programu,
    /// a Zen i Firefox z internetu, gdzie bywa nowsza niż w programie.
    fn wanted(&self, fox: bool) -> String {
        let disk: String = load_json(&films::root().join("extensions").join("chrome-edge-brave-opera").join("manifest.json")).map_or(String::new(), |m| js(&m, "version").into());
        if !fox { return disk }
        self.look_online();
        let online = lock(&self.s).online.clone();
        if num(&online) > num(&disk) { online } else { disk }
    }
    /// Raz na godzinę, w tle.
    fn look_online(&self) {
        { let mut s = lock(&self.s); if s.looked.is_some_and(|t| t.elapsed().as_secs() < 3600) { return } s.looked = Some(Instant::now()); }
        let Some(me) = self.me.upgrade() else { return };
        spawn(move || {
            // do testów: inny adres
            let url = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_EXT").ok() } else { None }.unwrap_or(ONLINE.into());
            let j: Option<J> = net::open(&url, &[("User-Agent", "MegaBypass")], None, 20.0).ok().and_then(|(_, mut r)| r.read_all(1 << 16).ok()).and_then(|b| serde_json::from_slice(&b).ok());
            let list = j.map_or(vec![], |j| jlist(&j["addons"]["megabypass@yasaiek"], "updates").to_vec());
            if let Some(v) = list.iter().map(|u| js(u, "version")).filter(|v| hit(VER, v)).max_by_key(|v| num(v)) { lock(&me.s).online = v.into() }
        });
    }

    // ---- pobieranie przez przeglądarkę
    fn give(&self) -> Vec<J> {
        let mut s = lock(&self.s);
        s.seen = Some(Instant::now());
        if s.jobs.is_empty() { s = self.news.wait_timeout_while(s, Duration::from_secs(20), |s| s.jobs.is_empty()).unwrap_or_else(|e| e.into_inner()).0 }
        s.seen = Some(Instant::now());
        std::mem::take(&mut s.jobs)
    }
    fn fetch(&self, url: &str, span: &str) -> R<Answer> {
        if !self.on() { return Err(E::msg("przeglądarka nie odpowiada")) }
        let (tx, rx) = mpsc::channel();
        let num = {
            let mut s = lock(&self.s);
            s.number += 1;
            let n = s.number;
            s.asked.insert(n, tx);
            s.jobs.push(json!({"id": n, "url": url, "range": span}));
            n
        };
        self.news.notify_all();
        let r = rx.recv_timeout(Duration::from_secs(120));
        let mut s = lock(&self.s);
        s.asked.remove(&num);
        s.jobs.retain(|j| j["id"] != num);
        r.map_err(|_| E::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "przeglądarka nie odpowiedziała na czas")))
    }
    /// Lista m3u8: każdy adres (jakości, kawałki, klucze) prowadzi z powrotem przez przeglądarkę.
    fn rewrite(&self, text: &str, base: &str) -> String {
        text.lines().map(|l| {
            let s = l.trim();
            (if s.is_empty() { l.to_string() } else if s.starts_with('#') { sub_fn(r#"URI="([^"]+)""#, l, |m| format!("URI=\"{}\"", self.local(&net::url_join(base, &m[1])))) } else { self.local(&net::url_join(base, s)) }) + "\n"
        }).collect()
    }
}
impl Browser for Links {
    /// Pyta o pracę bez przerwy, najdalej co 20 s.
    fn on(&self) -> bool { lock(&self.s).seen.is_some_and(|t| t.elapsed().as_secs() < 30) }
    fn wait_on(&self) -> bool {
        let end = Instant::now() + Duration::from_secs(25); // zaraz po starcie aplikacji przeglądarka odzywa się dopiero po chwili
        while !self.on() && Instant::now() < end && self.port.load(SeqCst) != 0 && !self.closed.load(SeqCst) { nap(0.3) }
        self.on()
    }
    fn page(&self, url: &str) -> R<(String, String)> {
        let (status, real, _, body) = self.fetch(url, "")?;
        if status != 200 { return Err(E::Http(status)) }
        Ok((if real.is_empty() { url.into() } else { real }, String::from_utf8_lossy(&body).into_owned()))
    }
    fn local(&self, url: &str) -> String { format!("http://{}/film/{}/{}.m3u8", self.host(), self.key, b64_url(url.as_bytes())) }
}
const VER: &str = r"^\d+(\.\d+){1,3}$";
fn num(v: &str) -> Vec<u64> { v.split('.').map(|x| x.parse().unwrap_or(0)).collect() }
/// Która przeglądarka pyta, jaką ma wersję rozszerzenia ("" = starsza niż 1.4.0, jeszcze się nie przedstawia) i czy to Zen albo Firefox.
fn browser(q: &Req) -> (String, String, bool) {
    let (name, ua, ver) = (q.h("x-browser"), q.h("user-agent"), q.h("x-version"));
    let name = if hit(r"^[A-Za-z][A-Za-z .-]{1,19}$", name) { name } else { [("Edg/", "Edge"), ("OPR/", "Opera"), ("Vivaldi", "Vivaldi"), ("Chrome/", "Chrome"), ("Firefox/", FOX)].iter().find(|x| ua.contains(x.0)).map_or("?", |x| x.1) };
    let fox = ua.contains("Firefox/");
    (if fox { FOX.into() } else { name.into() }, if hit(VER, ver) { ver.into() } else { String::new() }, fox)
}
