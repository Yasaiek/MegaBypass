//! Tester proxy: czy mega przez nie działa i jak szybko. Działające trafiają do SmartProxy.
use crate::{mega::Engine, net::{self, E, Proxy, R}, util::*};
use serde_json::json;
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Condvar, Mutex}, time::{Duration, Instant}};

const PROBE: u64 = 16 * 1024; // mały kawałek: "czy w ogóle pobiera"
pub fn defaults() -> J { json!({"link": "", "proxies": "", "kind": "Auto", "threads": 20, "timeout": 10, "seconds": 8, "max_mb": 8, "min_kbs": 250, "speed_slots": 3, "fast": true, "ssl": false, "baseline": true, "api": true, "fmt": "MegaBasterd"}) }
fn code_text(c: i64) -> String {
    match c { -2 => "złe argumenty", -3 => "serwer zajęty (EAGAIN)", -4 => "rate limit", -6 => "za dużo połączeń z tego IP", -9 => "plik/folder nie istnieje", -11 => "brak dostępu", -14 => "zły klucz", -16 => "link zablokowany", -17 => "limit transferu (EOVERQUOTA)", -18 => "plik chwilowo niedostępny", c => return format!("błąd {c}") }.into()
}
struct Cfg { fast: bool, threads: usize, timeout: f64, seconds: f64, max: u64, min: f64, slots: usize, ssl: bool, base: bool, api: bool }
impl Cfg {
    fn new(c: &J) -> Cfg {
        let n = |k: &str, a: f64, b: f64| c.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str()?.replace(',', ".").parse().ok())).unwrap_or(defaults()[k].as_f64().unwrap_or(1.0)).clamp(a, b);
        let fast = jb(c, "fast");
        // „najszybciej”: tyle naraz, ile zwykły komputer i router spokojnie uniosą, i krótsze pomiary
        let n = |k: &str, a: f64, b: f64| match k { "threads" if fast => 250.0, "timeout" if fast => 7.0, "seconds" if fast => n(k, a, b).min(4.0), "max_mb" if fast => n(k, a, b).min(3.0), "speed_slots" if fast => 6.0, _ => n(k, a, b) };
        Cfg { fast, threads: n("threads", 1.0, 400.0) as usize, timeout: n("timeout", 1.0, 120.0), seconds: n("seconds", 1.0, 120.0), max: (n("max_mb", 0.1, 1024.0) * 1048576.0) as u64, min: n("min_kbs", 1.0, 1e9) * 1024.0, slots: n("speed_slots", 1.0, 50.0) as usize, ssl: jb(c, "ssl"), base: jb(c, "baseline"), api: jb(c, "api") }
    }
}

/// Jedno zapytanie do mega (także przez proxy).
fn api(api: &str, p: Option<&Proxy>, payload: &J, params: &str, timeout: f64, stop: &AtomicBool) -> R<J> {
    if p.is_some() { net::limited(timeout * 1.5, || api_ask(api, p, payload, params, timeout, stop)) } else { api_ask(api, p, payload, params, timeout, stop) }
}
fn api_ask(api: &str, p: Option<&Proxy>, payload: &J, params: &str, timeout: f64, stop: &AtomicBool) -> R<J> {
    let url = format!("{api}?id={}{params}", random() % (1 << 31));
    let body = json!([payload]).to_string();
    let mut stamp = String::new();
    for _ in 0..2 {
        let mut h = vec![("Content-Type", "application/json")];
        if !stamp.is_empty() { h.push(("X-Hashcash", &stamp)) }
        let mut r = net::ask(p, "POST", &url, &h, Some(body.as_bytes()), secs(timeout))?;
        if r.status == 402 && p.is_none() && stamp.is_empty() && !r.header("X-Hashcash").is_empty() {
            stamp = net::solve_hashcash(r.header("X-Hashcash"), stop).ok_or_else(|| E::msg("MEGA żąda hashcash (402) - nie udało się policzyć"))?;
            continue;
        }
        if r.status != 200 { return Err(E::msg(format!("API: HTTP {}", r.status))) }
        let j: J = serde_json::from_slice(&r.read_all(if p.is_some() { 1 << 20 } else { 1 << 30 })?).map_err(|_| E::msg("API: odpowiedź to nie JSON (proxy podmienia treść?)"))?;
        let j = match j { J::Array(mut a) if !a.is_empty() => a.swap_remove(0), j => j };
        if let Some(c) = j.as_i64() { return Err(E::msg(format!("API: {}", code_text(c)))) }
        return if j.is_object() { Ok(j) } else { Err(E::msg("API: dziwna odpowiedź")) };
    }
    Err(E::msg("API: brak odpowiedzi"))
}
/// (czy folder, uchwyt, plik w folderze). Klucz nie jest tu potrzebny.
pub fn parse_link(link: &str) -> R<(bool, String, String)> {
    for (p, folder) in [(r"/folder/([\w-]{8})(?:#[\w-]*)?(?:/file/([\w-]{8}))?", true), (r"/file/([\w-]{8})()", false), (r"#F!([\w-]{8})()", true), (r"#!([\w-]{8})()", false)] {
        if let Some(m) = cap(p, link) { return Ok((folder, m[1].clone(), m[2].clone())) }
    }
    Err(E::msg("To nie wygląda na link MEGA (plik albo folder)."))
}
struct Target { api: String, payload: J, params: String, size: u64, url: String }
/// Bez proxy: ustala plik testowy, jego rozmiar i adres pobierania.
fn prepare(apiurl: &str, link: &str, c: &Cfg, stop: &AtomicBool) -> R<Target> {
    let (folder, id, node) = parse_link(link)?;
    let (t, mut params, mut q) = (c.timeout.max(15.0), String::new(), json!({"a": "g", "g": 1}));
    if folder {
        params = format!("&n={id}");
        let r = api(apiurl, None, &json!({"a": "f", "c": 1, "r": 1, "ca": 1}), &params, t, stop)?;
        let f = jlist(&r, "f").iter().filter(|n| n.get("t").and_then(J::as_i64) == Some(0) && ji(n, "s") > 0 && (node.is_empty() || js(n, "h") == node)).max_by_key(|n| ji(n, "s")).ok_or_else(|| E::msg("W tym folderze nie ma żadnego pliku do testu."))?;
        q["n"] = f["h"].clone();
    } else { q["p"] = json!(id) }
    if c.ssl { q["ssl"] = json!(2) }
    let g = api(apiurl, None, &q, &params, t, stop)?;
    if js(&g, "g").is_empty() { return Err(E::msg(format!("MEGA nie dała adresu pobierania ({}).", code_text(ji(&g, "e"))))) }
    Ok(Target { api: apiurl.into(), payload: q, params, size: ji(&g, "s").max(0) as u64, url: js(&g, "g").into() })
}
struct Got { status: u16, ttfb: f64, got: u64, time: f64, stalled: bool, broken: String, html: bool, left: String }
/// Pobiera początek pliku (dane lecą do kosza) i mierzy.
fn fetch(p: Option<&Proxy>, url: &str, want: u64, timeout: f64, max: f64, stop: &AtomicBool) -> R<Got> { net::limited(timeout * 1.5 + max, || fetch_now(p, url, want, timeout, max, stop)) }
fn fetch_now(p: Option<&Proxy>, url: &str, want: u64, timeout: f64, max: f64, stop: &AtomicBool) -> R<Got> {
    let t0 = Instant::now();
    let mut r = net::ask(p, "GET", &format!("{url}/0-{}", want - 1), &[], None, secs(timeout))?;
    let mut o = Got { status: r.status, ttfb: t0.elapsed().as_secs_f64() * 1000.0, got: 0, time: 0.0, stalled: false, broken: String::new(), html: r.header("Content-Type").to_lowercase().contains("text/html"), left: r.header("X-MEGA-Time-Left").into() };
    if !matches!(r.status, 200 | 206) { return Ok(o) }
    let (t1, mut buf) = (Instant::now(), vec![0; 65536]);
    while o.got < want && !stop.load(SeqCst) {
        let left = max - t1.elapsed().as_secs_f64();
        if left <= 0.0 { break }
        r.timeout(secs(left.min(timeout).max(0.2)));
        match std::io::Read::read(&mut r, &mut buf) {
            Ok(0) => break,
            Ok(n) => o.got += n as u64,
            Err(e) if net::is_timeout(&e) => { o.stalled = t1.elapsed().as_secs_f64() < max - 0.1; break }
            Err(e) => { o.broken = E::Io(e).text(); break }
        }
    }
    o.got = o.got.min(want);
    o.time = t1.elapsed().as_secs_f64();
    Ok(o)
}
/// Ile testów prędkości naraz.
struct Slots(Mutex<usize>, Condvar);

#[derive(Clone)]
pub struct Row { proxy: Option<Proxy>, api_ms: Option<f64>, api_err: String, ttfb: Option<f64>, speed: Option<f64>, got: u64, status: &'static str, note: String, dead: bool, spoke: bool }
impl Row {
    fn new(p: Option<&Proxy>) -> Row { Row { proxy: p.cloned(), api_ms: None, api_err: String::new(), ttfb: None, speed: None, got: 0, status: "dead", note: String::new(), dead: false, spoke: false } }
    fn note(&mut self, status: &'static str, text: String) {
        (self.status, self.note) = (status, text);
        if !self.api_err.is_empty() && !self.note.contains(&self.api_err) { if !self.note.is_empty() { self.note += "  ·  " } self.note += &format!("API przez proxy: ✗ {}", self.api_err) }
    }
    fn json(&self) -> J {
        let p = self.proxy.as_ref();
        json!({"proxy": p.map_or("BEZ PROXY".into(), Proxy::label), "base": p.is_none(), "source": p.map_or("", |p| &p.source), "kind": p.map_or("–".into(), |p| if p.kind.is_empty() { "?".into() } else { p.kind.to_uppercase() }), "api": self.api_ms, "apiErr": self.api_err, "ttfb": self.ttfb, "speed": self.speed, "got": self.got, "status": self.status, "note": self.note,
            "mb": p.map(Proxy::as_megabasterd), "plain": p.map(Proxy::as_plain), "url": p.map(Proxy::as_url)})
    }
}
fn test_kind(p: Option<&Proxy>, t: &Target, c: &Cfg, stop: &AtomicBool, slots: &Slots) -> Row {
    let mut r = Row::new(p);
    let mut url = t.url.clone();
    if let Some(p) = p.filter(|_| c.api) { // 1) API mega przez proxy
        let t0 = Instant::now();
        match api(&t.api, Some(p), &t.payload, &t.params, c.timeout, stop) {
            Ok(g) => { r.spoke = true; if js(&g, "g").is_empty() { r.api_err = code_text(ji(&g, "e")) } else { url = js(&g, "g").into(); r.api_ms = Some(t0.elapsed().as_secs_f64() * 1000.0) } }
            Err(E::Dead(e)) => { (r.dead, r.note) = (true, e); return r }
            Err(E::Msg(e)) => { r.spoke = true; r.api_err = e.replace("API: ", "") }
            Err(E::Fail(e, spoke)) => { r.spoke = spoke; if p.kind != "http" { r.note = e; return r } r.api_err = e } // SOCKS: pobieranie padłoby identycznie
            Err(e) => r.api_err = e.text(),
        }
    }
    if stop.load(SeqCst) { r.status = "stop"; return r }
    let probe = t.size.clamp(1, PROBE); // 2) czy w ogóle pobiera
    let g = match fetch(p, &url, probe, c.timeout, c.timeout, stop) {
        Ok(g) => g,
        Err(E::Dead(e)) => { (r.dead, r.note) = (true, e); return r }
        Err(e) if r.api_ms.is_some() => { (r.status, r.note) = ("error", format!("API działa, ale pobieranie nie: {}", e.text())); return r }
        Err(e) => { r.note("dead", e.text()); return r }
    };
    (r.spoke, r.ttfb) = (true, Some(g.ttfb));
    let limit = || format!("limit transferu na tym IP{}", if !g.left.is_empty() && g.left.bytes().all(|b| b.is_ascii_digit()) { format!(" (reset za {} s)", g.left) } else { String::new() });
    if g.status == 509 { r.note("limit", limit()); return r }
    if !matches!(g.status, 200 | 206) { r.note("error", format!("HTTP {}{}", g.status, match g.status { 407 => " - proxy wymaga logowania", 403 => " - proxy blokuje MEGA", 404 => " - proxy nie przepuszcza", 502 => " - proxy nie łączy się z MEGA", 503 => " - proxy przeciążone", _ => "" })); return r }
    if g.html { r.note("error", "proxy podmienia treść (strona HTML zamiast pliku)".into()); return r }
    if stop.load(SeqCst) { r.status = "stop"; return r }
    if g.got < probe { r.note("error", format!("urwane pobieranie ({} z {probe} B){}", g.got, if g.broken.is_empty() { String::new() } else { format!(" - {}", g.broken) })); return r }
    r.got = g.got;
    let want = t.size.min(c.max); // 3) prędkość: większy kawałek, ograniczona liczba testów naraz
    if want <= probe * 4 { r.note("ok", "pobiera (plik testowy za mały na pomiar prędkości)".into()); return r }
    {
        let mut n = lock(&slots.0);
        while *n == 0 {
            if stop.load(SeqCst) { r.status = "stop"; return r }
            n = slots.1.wait_timeout(n, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
        }
        *n -= 1;
    }
    let s = if stop.load(SeqCst) { Err(E::Stop) } else { fetch(p, &url, want, c.timeout, c.seconds, stop) };
    *lock(&slots.0) += 1;
    slots.1.notify_one();
    if stop.load(SeqCst) { r.status = "stop"; return r }
    match s {
        Err(e) => r.note("error", format!("pierwszy kawałek OK, potem: {}", e.text())),
        Ok(s) if s.status == 509 => r.note("limit", "limit transferu na tym IP".into()),
        Ok(s) if !matches!(s.status, 200 | 206) || s.got == 0 => r.note("error", format!("pierwszy kawałek OK, potem HTTP {} / 0 bajtów", s.status)),
        Ok(s) => {
            let v = s.got as f64 / s.time.max(0.05);
            (r.got, r.speed) = (s.got, Some(v));
            let mut n = vec![];
            if s.stalled { n.push("pobieranie stanęło w trakcie".to_string()) }
            if !s.broken.is_empty() { n.push(format!("zerwane w trakcie ({})", s.broken)) }
            r.note(if v >= c.min && s.broken.is_empty() { "ok" } else { "slow" }, n.join(", "));
        }
    }
    r
}
/// Tryb Auto: wysyła powitanie SOCKS5 i patrzy, co odpowie.
fn sniff(p: &Proxy, timeout: f64) -> R<&'static [&'static str]> {
    use std::io::{Read, Write};
    let mut s = net::tcp_proxy(p, secs(timeout))?;
    let _ = s.set_read_timeout(Some(secs(timeout.min(4.0))));
    let mut b = [0; 64];
    let n = s.write_all(&[5, 1, 0]).and_then(|_| s.read(&mut b)).unwrap_or(0);
    Ok(if n > 0 && b[0] == 5 { &["socks5"] } else if b[..n].starts_with(b"HTTP") || n > 0 && b[0] == b'<' { &["http"] } else { &["http", "socks4", "socks5"] })
}
fn test(p: Option<&Proxy>, t: &Target, c: &Cfg, stop: &AtomicBool, slots: &Slots) -> Row {
    let Some(p) = p.filter(|p| p.kind.is_empty()) else { return test_kind(p, t, c, stop, slots) };
    let kinds = match sniff(p, c.timeout) { Ok(k) => k, Err(e) => { let mut r = Row::new(Some(p)); (r.dead, r.note) = (true, e.text()); return r } };
    let mut last = Row::new(Some(p));
    for k in kinds {
        last = test_kind(Some(&p.with_kind(k)), t, c, stop, slots);
        if last.dead || last.spoke || stop.load(SeqCst) { return last }
    }
    if kinds.len() > 1 { last.proxy = Some(p.clone()); last.note = format!("nie gada ani po HTTP, ani po SOCKS ({})", if last.note.is_empty() { "brak odpowiedzi" } else { &last.note }) }
    last
}

// ------------------------------------------------------------------ wspólny stan dla panelu i osobnego okna
#[derive(Default)]
struct S { running: bool, phase: String, total: usize, error: String, size: u64, rows: Vec<Row>, apply: J, run: u64, auto: bool, cut: bool }
pub struct Tester { path: PathBuf, data: PathBuf, engine: Arc<Engine>, s: Mutex<S>, stop: Mutex<Arc<AtomicBool>>, pub sites: std::sync::OnceLock<Box<dyn Fn(&Proxy) + Send + Sync>>, pub only: std::sync::OnceLock<Box<dyn Fn(Vec<Proxy>) + Send + Sync>> }
impl Tester {
    pub fn new(data: &std::path::Path, engine: Arc<Engine>) -> Arc<Tester> { let s = Mutex::new(restore(data)); Arc::new(Tester { path: data.join("proxy_tester.json"), data: data.into(), engine, s, stop: Default::default(), sites: Default::default(), only: Default::default() }) }
    pub fn config(&self) -> J {
        let mut c = defaults();
        if let Some(J::Object(m)) = load_json(&self.path) { for (k, v) in m { c[&k] = v } }
        c
    }
    /// Zapamiętuje ustawienia bez uruchamiania testu.
    pub fn remember(&self, new: &J) -> J {
        let mut c = self.config();
        for k in ["link", "proxies"] { if let Some(v) = new.get(k).and_then(J::as_str) { c[k] = json!(v.trim()) } }
        for k in ["threads", "timeout", "seconds", "max_mb", "min_kbs", "speed_slots"] { if let Some(n) = new.get(k).and_then(loose_int) { c[k] = json!(n.max(1)) } }
        for k in ["ssl", "baseline", "api", "fast"] { if let Some(J::Bool(b)) = new.get(k) { c[k] = json!(b) } }
        for (k, ok) in [("kind", &["Auto", "HTTP", "SOCKS5", "SOCKS4"][..]), ("fmt", &["MegaBasterd", "ip:port", "typ://ip:port"])] { if ok.contains(&js(new, k)) { c[k] = new[k].clone() } }
        match save(&self.path, &serde_json::to_string_pretty(&c).unwrap_or_default()) { Ok(()) => json!({"ok": true}), Err(e) => json!({"ok": false, "error": io_text(&e)}) }
    }
    pub fn start(self: &Arc<Self>, a: &J) -> J {
        let bad = |s: String| json!({"ok": false, "error": s});
        if lock(&self.s).running { return bad("test już trwa".into()) }
        if a.get("min_kbs").is_some_and(|v| loose_int(v).is_none()) { return bad("minimalna prędkość to nie jest liczba".into()) }
        self.remember(a);
        let c = self.config();
        if let Err(e) = parse_link(js(&c, "link")) { return bad(format!("link testowy: {}", e.text())) }
        let kind = match js(&c, "kind") { "HTTP" => "http", "SOCKS5" => "socks5", "SOCKS4" => "socks4", _ => "" };
        let (text, lists) = (js(&c, "proxies").to_string(), net::list_urls(js(&c, "proxies")).len());
        let (items, lines) = net::parse_list(&text, kind);
        if items.is_empty() && lists == 0 { return bad("lista proxy jest pusta".into()) }
        let count = items.len();
        self.go(c, text, kind, count, jb(a, "auto"), 0);
        json!({"ok": true, "count": count, "lists": lists, "badLines": lines.saturating_sub(lists)})
    }
    /// Silnik mega prosi o nowe proxy, bo stare odpadły. Biorę listę użytkownika, a kończę, gdy uzbiera się dość działających.
    pub fn refill(self: &Arc<Self>, link: &str) -> bool {
        let mut c = self.config();
        let text = js(&c, "proxies").to_string();
        if lock(&self.s).running || net::parse_list(&text, "").0.is_empty() && net::list_urls(&text).is_empty() { return false }
        if parse_link(js(&c, "link")).is_err() { c["link"] = json!(link) }
        for (k, v) in [("seconds", 5), ("max_mb", 2)] { c[k] = json!(ji(&c, k).clamp(1, v)) }
        c["baseline"] = json!(false);
        let kind = match js(&c, "kind") { "HTTP" => "http", "SOCKS5" => "socks5", "SOCKS4" => "socks4", _ => "" };
        self.go(c, text, kind, 0, true, 20);
        true
    }
    /// enough: po tylu działających koniec (0 = sprawdź wszystkie).
    fn go(self: &Arc<Self>, c: J, text: String, kind: &'static str, count: usize, auto: bool, enough: usize) {
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.stop) = stop.clone();
        { let mut s = lock(&self.s); *s = S { running: true, phase: "zaczynam…".into(), total: count, auto, run: s.run + 1, ..Default::default() } }
        let me = self.clone();
        spawn(move || {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.run(&c, &text, kind, enough, auto, &stop)));
            if let Err(e) = done.unwrap_or_else(|_| Err(E::msg("błąd w programie"))) { lock(&me.s).error = e.text() }
            if auto && !me.good().is_empty() {
                lock(&me.s).phase = "wpisuję do SmartProxy…".into();
                me.apply();
                if enough == 0 { me.swap(me.found()) } // szukanie w trakcie limitu tylko dopisuje
            }
            let mut s = lock(&me.s);
            s.phase = if stop.load(SeqCst) { "przerwane" } else { "koniec" }.into();
            s.running = false;
        });
    }
    fn run(&self, c: &J, text: &str, kind: &str, enough: usize, auto: bool, stop: &AtomicBool) -> R<()> {
        let cfg = Cfg::new(c);
        let phase = |t: &str| lock(&self.s).phase = t.into();
        if !net::list_urls(text).is_empty() { phase("Pobieram listy proxy…") }
        let (items, _, failed) = net::gather(text, kind);
        if items.is_empty() { return Err(E::msg(if failed.is_empty() { "lista proxy jest pusta".into() } else { format!("nie udało się pobrać list: {}", failed.join(", ")) })) }
        lock(&self.s).total = items.len();
        phase("Pytam MEGA o plik testowy…");
        let t = prepare(&self.engine.api, js(c, "link"), &cfg, stop)?;
        lock(&self.s).size = t.size;
        let slots = Slots(Mutex::new(cfg.slots), Condvar::new());
        let ok = std::sync::atomic::AtomicUsize::new(0);
        let add = |r: Row| if r.status != "stop" {
            if let Some(p) = &r.proxy {
                if r.status == "ok" { ok.fetch_add(1, SeqCst); if auto { self.engine.add_proxy(p) } }
                if auto && matches!(r.status, "ok" | "slow") { self.share(p) } // stronom wystarczy też wolne
            }
            lock(&self.s).rows.push(r)
        };
        if cfg.base && !stop.load(SeqCst) { phase("Test bez proxy (dla porównania)…");
            let r = test(None, &t, &cfg, stop, &slots);
            // tyle pomiarów naraz, żeby łącza starczyło każdemu z dużym zapasem
            if let Some(v) = r.speed.filter(|_| cfg.fast) { *lock(&slots.0) = ((v / cfg.min / 3.0) as usize).clamp(3, 20) }
            add(r)
        }
        phase("Testuję proxy…");
        let n = cfg.threads.min(items.len());
        let sieve = if cfg.fast { net::Sieve::new(vec![], items) } else { net::Sieve::new(items, vec![]) };
        let over = || stop.load(SeqCst) || enough > 0 && ok.load(SeqCst) >= enough;
        let dead = |p: Proxy, e: E| if !stop.load(SeqCst) { let mut r = Row::new(Some(&p)); (r.dead, r.note) = (true, e.text()); add(r) };
        std::thread::scope(|s| {
            sieve.run(s, &over, &dead);
            for _ in 0..n {
                let work = || while let Some(p) = sieve.next(&over) {
                    // błąd przy jednym dziwnym proxy nie może zatrzymać całego testu
                    let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(Some(&p), &t, &cfg, stop, &slots)));
                    add(one.unwrap_or_else(|_| { let mut r = Row::new(Some(&p)); r.note("error", "śmieci zamiast odpowiedzi HTTP".into()); r }))
                };
                let _ = std::thread::Builder::new().spawn_scoped(s, work);
            }
        });
        Ok(())
    }
    /// Zamykanie i aktualizacja: to, co już sprawdzone, trafia na dysk, a działające od razu do pobierania.
    pub fn keep(&self) {
        let now = { let mut s = lock(&self.s); s.cut |= s.running; s.running && s.auto };
        if now && !self.good().is_empty() { self.apply(); }
        let s = lock(&self.s);
        let rows: Vec<J> = s.rows.iter().filter(|r| matches!(r.status, "ok" | "slow")).filter_map(|r| { let p = r.proxy.as_ref()?; Some(json!([p.as_line(), p.kind, r.status, r.speed])) }).collect();
        let _ = save(&self.data.join(RESULTS), &json!({"cut": s.cut && s.auto, "rows": rows}).to_string());
    }
    /// Znalezione tuż przed zamknięciem, gdy test przerwano: strony mogły ich jeszcze nie dostać.
    pub fn unshared(&self) -> Vec<Proxy> { let s = lock(&self.s); if s.cut { s.rows.iter().filter_map(|r| r.proxy.clone()).collect() } else { vec![] } }
    fn share(&self, p: &Proxy) { if let Some(f) = self.sites.get() { f(p) } }
    /// Przycisk: działające zamiast starych w pobieraniu i w stronach.
    pub fn apply_all(&self) -> J {
        let all = self.found();
        for p in &all { self.share(p) }
        self.swap(all);
        self.apply()
    }
    fn found(&self) -> Vec<Proxy> { lock(&self.s).rows.iter().filter(|r| matches!(r.status, "ok" | "slow")).filter_map(|r| r.proxy.clone()).collect() }
    fn swap(&self, all: Vec<Proxy>) { if let Some(f) = self.only.get() { f(all) } }
    pub fn stop(&self) { lock(&self.stop).store(true, SeqCst) }
    pub fn running(&self) -> bool { lock(&self.s).running }
    fn good(&self) -> Vec<String> {
        let mut g: Vec<(f64, String)> = lock(&self.s).rows.iter().filter(|r| r.status == "ok").filter_map(|r| Some((r.speed.unwrap_or(0.0), r.proxy.as_ref()?.as_line()))).collect();
        g.sort_by(|a, b| b.0.total_cmp(&a.0));
        g.into_iter().map(|x| x.1).collect()
    }
    /// Skrót dla karty Proxy w panelu.
    pub fn state(&self) -> J {
        let s = lock(&self.s);
        let rows = || s.rows.iter().filter(|r| r.proxy.is_some());
        let count = |k: &str| rows().filter(|r| r.status == k).count();
        let mut top: Vec<&Row> = rows().filter(|r| matches!(r.status, "ok" | "slow")).collect();
        top.sort_by(|a, b| b.speed.unwrap_or(0.0).total_cmp(&a.speed.unwrap_or(0.0)));
        let (all, ok, slow) = (rows().count(), count("ok"), count("slow"));
        json!({"running": s.running, "phase": s.phase, "total": s.total, "done": all, "ok": ok, "slow": slow, "bad": all - ok - slow, "base": s.rows.iter().find(|r| r.proxy.is_none()).and_then(|r| r.speed), "error": s.error, "apply": s.apply,
            "top": top.iter().take(500).map(|r| { let p = r.proxy.as_ref().unwrap(); json!({"proxy": p.label(), "kind": p.kind, "speed": r.speed.unwrap_or(0.0), "slow": r.status == "slow"}) }).collect::<Vec<_>>()})
    }
    /// Dla osobnego okna: wyniki od numeru from.
    pub fn rows(&self, run: u64, from: usize) -> J {
        let s = lock(&self.s);
        let from = if run == s.run { from.min(s.rows.len()) } else { 0 };
        json!({"run": s.run, "from": from, "running": s.running, "phase": s.phase, "total": s.total, "error": s.error, "size": s.size, "rows": s.rows[from..].iter().map(Row::json).collect::<Vec<_>>()})
    }
    /// Wpisuje działające proxy (od najszybszego) do SmartProxy; poprzednia lista idzie do pliku.
    pub fn apply(&self) -> J {
        let lines = self.good();
        if lines.is_empty() { return json!({"ok": false, "error": "nie ma jeszcze żadnego działającego proxy"}) }
        let r = self.engine.set_proxies(&lines.join("\n"));
        let out = if jb(&r, "ok") {
            let old = js(&r, "previous").trim();
            if !old.is_empty() {
                let t = local_time();
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(self.data.join("smartproxy_poprzednie_listy.txt")) {
                    let _ = std::io::Write::write_all(&mut f, format!("# {:04}-{:02}-{:02} {:02}:{:02}:{:02}\n{old}\n\n", t[0], t[1], t[2], t[3], t[4], t[5]).as_bytes());
                }
            }
            json!({"ok": true, "added": lines.len(), "count": r["count"]})
        } else { json!({"ok": false, "error": if js(&r, "error").is_empty() { "nie udało się" } else { js(&r, "error") }}) };
        lock(&self.s).apply = out.clone();
        out
    }
}
const RESULTS: &str = "proxy_wyniki.json";
/// Wyniki z poprzedniego uruchomienia: panel pokazuje je od razu.
fn restore(data: &std::path::Path) -> S {
    let Some(d) = load_json(&data.join(RESULTS)) else { return S::default() };
    let rows: Vec<Row> = jlist(&d, "rows").iter().filter_map(|x| {
        let p = net::parse_list(x[0].as_str()?, x[1].as_str()?).0.into_iter().next()?;
        let mut r = Row::new(Some(&p));
        (r.status, r.speed) = (if x[2] == "slow" { "slow" } else { "ok" }, x[3].as_f64());
        Some(r)
    }).collect();
    if rows.is_empty() { return S::default() }
    S { phase: "koniec".into(), total: rows.len(), cut: jb(&d, "cut"), run: 1, rows, ..Default::default() }
}
/// Kilka plików .txt -> jeden tekst z nagłówkami "# plik: ...".
pub fn read_files(paths: &[PathBuf]) -> J {
    let (mut text, mut errors) = (vec![], vec![]);
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        match std::fs::read(p) { Ok(b) => text.push(format!("# plik: {name}\n{}", String::from_utf8_lossy(&b).trim())), Err(e) => errors.push(format!("{name} ({})", io_text(&e))) }
    }
    json!({"text": text.join("\n\n"), "errors": errors})
}
/// Lista SmartProxy z MegaBasterd, którego używała pierwsza wersja (tylko odczyt, raz). SQLite jest częścią Windows.
pub fn old_list() -> String {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    #[link(name = "winsqlite3", kind = "raw-dylib")]
    extern "system" {
        fn sqlite3_open_v2(name: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int;
        fn sqlite3_prepare_v2(db: *mut c_void, sql: *const c_char, n: c_int, st: *mut *mut c_void, tail: *mut *const c_char) -> c_int;
        fn sqlite3_step(st: *mut c_void) -> c_int;
        fn sqlite3_column_text(st: *mut c_void, i: c_int) -> *const c_char;
        fn sqlite3_finalize(st: *mut c_void) -> c_int;
        fn sqlite3_close(db: *mut c_void) -> c_int;
    }
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut dbs: Vec<String> = names(&home).iter().filter(|n| n.starts_with(".megabasterd")).map(|n| join(&join(&home, n), "megabasterd.db")).filter(|p| is_file(p)).collect();
    dbs.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    for db in dbs {
        let Ok(name) = CString::new(db) else { continue };
        let mut text = String::new();
        unsafe {
            let (mut h, mut st) = (std::ptr::null_mut(), std::ptr::null_mut());
            if sqlite3_open_v2(name.as_ptr(), &mut h, 1, std::ptr::null()) == 0 && sqlite3_prepare_v2(h, c"select value from settings where key='custom_proxy_list'".as_ptr(), -1, &mut st, std::ptr::null_mut()) == 0 && sqlite3_step(st) == 100 {
                let p = sqlite3_column_text(st, 0);
                if !p.is_null() { text = CStr::from_ptr(p).to_string_lossy().into_owned() }
            }
            sqlite3_finalize(st);
            sqlite3_close(h);
        }
        if !text.trim().is_empty() { return text }
    }
    String::new()
}
