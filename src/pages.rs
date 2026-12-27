//! Tester stron: otwiera przez każde proxy adres podany przez użytkownika i mówi, czy strona się ładuje, a jeśli nie, to dlaczego.
//! Osobny od testera pobierania (proxy.rs). Lista „Proxy do stron” (web.rs) dostaje tylko te, przez które strona odpowiada.
use crate::{net::{self, Proxy, E, R}, util::*, web::{self, Web}};
use serde_json::json;
use std::{collections::HashSet, path::PathBuf, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex}, time::Instant};

const THREADS: usize = 200;
const WAIT: f64 = 12.0;
const SHOWN: usize = 500;

/// ok: strona się ładuje, ask: odpowiada, ale najpierw każe potwierdzić, że to nie bot, error: nie ładuje się.
#[derive(Clone)]
struct Row { p: Proxy, ms: u32, cc: String, state: &'static str, note: String }
#[derive(Default)]
struct S { running: bool, auto: bool, phase: String, total: usize, dead: usize, rows: Vec<Row>, error: String, apply: J }
pub struct Pages { path: PathBuf, web: Arc<Web>, s: Mutex<S>, stop: Mutex<Arc<AtomicBool>> }

/// Adres z pola: tylko strona, bez wyszukiwania. Pusty = wystarczy krótka strona sprawdzająca.
pub fn target(text: &str) -> Result<String, String> {
    if text.trim().is_empty() { return Ok(String::new()) }
    let u = web::address(text).filter(|u| !u.starts_with("https://duckduckgo.com/?q=")).ok_or("strona do sprawdzenia: zły adres")?;
    match net::Url::parse(&u) { Some(x) if !web::local(&x.host) => Ok(u), _ => Err("strona do sprawdzenia: zły adres".into()) }
}
impl Pages {
    pub fn new(data: &std::path::Path, web: Arc<Web>) -> Arc<Pages> {
        let path = data.join("strony_wyniki.json");
        let d = load_json(&path).unwrap_or(J::Null);
        let rows: Vec<Row> = jlist(&d, "rows").iter().filter_map(|x| Some(Row { p: Proxy::unpack(x)?, ms: ji(x, "ms") as u32, cc: js(x, "cc").into(), state: match js(x, "state") { "ok" => "ok", "ask" => "ask", _ => "error" }, note: js(x, "note").into() })).collect();
        let s = S { total: rows.len() + ji(&d, "dead") as usize, dead: ji(&d, "dead") as usize, rows, ..Default::default() };
        Arc::new(Pages { path, web, s: Mutex::new(s), stop: Default::default() })
    }
    /// Wyniki przeżywają zamknięcie programu i aktualizację.
    pub fn save(&self) {
        let v = { let s = lock(&self.s); json!({"dead": s.dead, "rows": s.rows.iter().map(|r| { let mut o = r.p.pack(); for (k, v) in [("ms", json!(r.ms)), ("cc", json!(r.cc)), ("state", json!(r.state)), ("note", json!(r.note))] { o[k] = v } o }).collect::<Vec<_>>()}) };
        let _ = save(&self.path, &v.to_string());
    }
    pub fn stop(&self) { lock(&self.stop).store(true, SeqCst) }
    pub fn running(&self) -> bool { lock(&self.s).running }
    pub fn start(self: &Arc<Self>, a: &J) -> J {
        let bad = |s: &str| json!({"ok": false, "error": s});
        let text = js(a, "proxies").to_string();
        let url = match target(js(a, "page")) { Ok(u) => u, Err(e) => return bad(&e) };
        let (items, lists) = (net::parse_list(&text, "").0.len(), net::list_urls(&text).len());
        if items == 0 && lists == 0 { return bad("lista proxy jest pusta") }
        {
            let mut s = lock(&self.s);
            if s.running { return bad("test już trwa") }
            *s = S { running: true, auto: jb(a, "auto"), phase: "zaczynam…".into(), total: items, ..Default::default() };
        }
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.stop) = stop.clone();
        let me = self.clone();
        spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.run(&text, &url, &stop))).unwrap_or_else(|_| Err(E::msg("błąd w programie")));
            if let Err(e) = r { lock(&me.s).error = e.text() }
            if lock(&me.s).auto && !me.good().is_empty() { let r = me.apply(); lock(&me.s).apply = r }
            { let mut s = lock(&me.s); s.running = false; s.phase = "koniec".into() }
            me.save();
        });
        json!({"ok": true, "count": items, "lists": lists})
    }
    fn run(&self, text: &str, url: &str, stop: &AtomicBool) -> R<()> {
        let phase = |t: &str| lock(&self.s).phase = t.into();
        if !net::list_urls(text).is_empty() { phase("Pobieram listy proxy…") }
        let (mut items, _, failed) = net::gather(text, "");
        let mut ids = HashSet::new();
        items.retain(|p| ids.insert(p.id())); // typ i tak sprawdzam sam
        if items.is_empty() { return Err(E::msg(if failed.is_empty() { "lista proxy jest pusta".into() } else { format!("nie udało się pobrać list: {}", failed.join(", ")) })) }
        lock(&self.s).total = items.len();
        phase("Otwieram stronę przez proxy…");
        let n = THREADS.min(items.len());
        let sieve = net::Sieve::new(vec![], items);
        let over = || stop.load(SeqCst);
        let dead = |_: Proxy, _: E| if !over() { lock(&self.s).dead += 1 };
        std::thread::scope(|sc| {
            sieve.run(sc, &over, &dead);
            for _ in 0..n {
                let work = || while let Some(p) = sieve.next(&over) {
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.one(&p, url, stop))).unwrap_or(None);
                    if over() && r.as_ref().is_none_or(|r| r.state == "error") { return }
                    match r {
                        None => lock(&self.s).dead += 1,
                        Some(r) => {
                            if r.state != "error" && lock(&self.s).auto { self.web.add(&r.p, r.ms, &r.cc) }
                            lock(&self.s).rows.push(r)
                        }
                    }
                };
                let _ = std::thread::Builder::new().spawn_scoped(sc, work);
            }
        });
        Ok(())
    }
    /// None: proxy w ogóle nie działa. Darmowe często odpowie raz, a potem milczy, więc strona musi się otworzyć dwa razy.
    fn one(&self, p: &Proxy, url: &str, stop: &AtomicBool) -> Option<Row> {
        let t = Instant::now();
        // drugą szansę dostaje to, które odpadło od razu; uparcie milczące już swoje zabrało
        let (kind, ms, cc) = self.web.probe(p, stop).or_else(|| if t.elapsed() > secs(8.0) { None } else { nap(1.0); self.web.probe(p, stop) })?;
        let p = p.with_kind(kind);
        let row = |ms: u32, state, note: String| Some(Row { p: p.clone(), ms, cc: cc.clone(), state, note });
        if url.is_empty() {
            nap(1.0);
            return match self.web.probe(&p, stop) { Some(b) => row((ms + b.1) / 2, "ok", String::new()), None => row(ms, "error", "raz działa, raz nie".into()) }
        }
        let (mut ask, mut sum, mut good, mut why) = (String::new(), 0, 0, String::new());
        for n in 0..3 {
            if stop.load(SeqCst) { return None }
            if n > 0 { nap(1.0) }
            let t = Instant::now();
            match look(&p, url) {
                Ok((state, note)) => {
                    if state == "error" { return row(t.elapsed().as_millis() as u32, state, note) } // strona odpowiedziała, tylko odmownie
                    if state == "ask" { ask = note }
                    sum += t.elapsed().as_millis() as u32;
                    good += 1;
                    if good == 2 { return row(sum / 2, if ask.is_empty() { "ok" } else { "ask" }, ask) }
                }
                Err(e) => why = e.text(),
            }
            if n + 1 - good == 2 { break }
        }
        row(ms, "error", if good > 0 { "raz działa, raz nie".into() } else { format!("nie ładuje się: {why}") })
    }
    fn good(&self) -> Vec<Row> {
        let mut g: Vec<Row> = lock(&self.s).rows.iter().filter(|r| r.state != "error").cloned().collect();
        g.sort_by_key(|r| (r.state != "ok", r.ms));
        g
    }
    /// Działające zamiast starych na liście „Proxy do stron”.
    pub fn apply(&self) -> J {
        let g = self.good();
        if g.is_empty() { return json!({"ok": false, "error": "nie ma jeszcze żadnego działającego proxy"}) }
        self.web.replace(&g.iter().map(|r| (r.p.clone(), r.ms, r.cc.clone())).collect::<Vec<_>>());
        let w = self.web.clone();
        spawn(move || w.learn_all());
        json!({"ok": true, "added": g.len()})
    }
    pub fn lines(&self) -> String { self.good().iter().map(|r| r.p.as_url()).collect::<Vec<_>>().join("\n") }
    pub fn state(&self) -> J {
        let s = lock(&self.s);
        let n = |k: &str| s.rows.iter().filter(|r| r.state == k).count();
        let mut top: Vec<&Row> = s.rows.iter().collect();
        top.sort_by_key(|r| (match r.state { "ok" => 0, "ask" => 1, _ => 2 }, r.ms));
        json!({"running": s.running, "phase": s.phase, "total": s.total, "done": s.rows.len() + s.dead, "ok": n("ok"), "ask": n("ask"), "bad": n("error") + s.dead, "dead": s.dead, "error": s.error, "apply": s.apply,
            "top": top.iter().take(SHOWN).map(|r| json!({"proxy": r.p.label(), "kind": r.p.kind.trim_end_matches('a'), "ms": r.ms, "cc": r.cc, "state": r.state, "note": r.note})).collect::<Vec<_>>()})
    }
}

/// Jedno wejście na stronę: idę za przekierowaniami i oglądam odpowiedź. Err: połączenie się nie udało.
fn look(p: &Proxy, url: &str) -> R<(&'static str, String)> { net::limited(WAIT * 2.0, || look_now(p, url)) }
fn look_now(p: &Proxy, url: &str) -> R<(&'static str, String)> {
    let (mut url, mut jar): (String, Vec<(String, String, String)>) = (url.into(), vec![]);
    for _ in 0..8 {
        let host = net::Url::parse(&url).filter(|u| !web::local(&u.host)).ok_or_else(|| E::msg("zły adres"))?.host.to_lowercase();
        let cookies = jar.iter().filter(|c| c.0 == host).map(|c| format!("{}={}", c.1, c.2)).collect::<Vec<_>>().join("; "); // niektóre strony bez ciasteczka przekierowują w kółko
        let mut h = vec![("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"), ("Accept-Language", "en;q=0.8")];
        if !cookies.is_empty() { h.push(("Cookie", &cookies)) }
        let mut r = net::ask(Some(p), "GET", &url, &h, None, secs(WAIT))?;
        for (_, v) in r.headers.iter().filter(|h| h.0.eq_ignore_ascii_case("Set-Cookie")) {
            if let Some((k, v)) = v.split(';').next().and_then(|c| c.split_once('=')) { jar.retain(|c| c.0 != host || c.1 != k.trim()); jar.push((host.clone(), k.trim().into(), v.trim().into())) }
        }
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) && !r.header("Location").is_empty() { url = net::url_join(&url, r.header("Location")); continue }
        let guard = r.header("cf-mitigated").eq_ignore_ascii_case("challenge");
        let body = String::from_utf8_lossy(&r.read_all(64 << 10)?).into_owned();
        return Ok(judge(r.status, guard, &body));
    }
    Ok(("error", "strona przekierowuje w kółko".into()))
}
fn judge(status: u16, guard: bool, body: &str) -> (&'static str, String) {
    let robot = guard || matches!(status, 401 | 403 | 429 | 503) && hit(r"(?i)challenge-platform|captcha|are you (a )?(human|robot)|just a moment", body);
    if robot { return ("ask", "strona każe potwierdzić, że nie jesteś botem".into()) }
    ("error", match status {
        200..=299 if !body.trim().is_empty() => return ("ok", String::new()),
        200..=299 => "strona przyszła pusta".into(),
        403 | 451 => format!("strona nie wpuszcza przez to proxy (HTTP {status})"),
        404 | 410 => format!("nie ma takiej strony (HTTP {status})"),
        407 => "proxy wymaga logowania".into(),
        429 => "za dużo wejść z tego adresu (HTTP 429)".into(),
        500..=599 => format!("błąd po stronie serwera (HTTP {status})"),
        _ => format!("strona odmówiła (HTTP {status})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets() {
        assert_eq!(target(" example.com/a ").unwrap(), "https://example.com/a");
        assert_eq!(target("").unwrap(), "");
        for t in ["jaka pogoda", "http://192.168.1.1/", "localhost", "file:///c:/x"] { assert!(target(t).is_err(), "{t}") }
    }
    #[test]
    fn answers() {
        assert_eq!(judge(200, false, "<html>").0, "ok");
        assert_eq!(judge(200, false, "<a>captcha</a>").0, "ok"); // sama wzmianka w zwykłej stronie to nie blokada
        assert_eq!(judge(200, false, " \n").0, "error");
        assert_eq!(judge(403, true, "").0, "ask");
        assert_eq!(judge(403, false, "<title>Just a moment...</title>").0, "ask");
        for s in [403, 404, 407, 429, 451, 500, 418] { let j = judge(s, false, "nie"); assert!(j.0 == "error" && !j.1.is_empty(), "{s}") }
    }
}
