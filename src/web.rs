//! Strony przez proxy: osobna lista i osobny tester (liczy się tylko to, czy strona się otwiera, a nie prędkość)
//! oraz mały serwer proxy na tym komputerze, przez który okno ze stroną łączy się z wybranym proxy.
//! Gdy żadne proxy nie jest wybrane albo nie odpowiada, połączenia nie ma wcale: nic nie idzie prosto.
use crate::{app::emit, mask::{self, Mask}, net::{self, Proxy, R, E}, util::*};
use serde_json::json;
use std::{collections::{HashMap, HashSet}, io::{Read, Write}, net::{IpAddr, Shutdown, TcpListener, TcpStream}, path::PathBuf, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, time::{Duration, Instant}};

const CHECK: &str = "https://www.cloudflare.com/cdn-cgi/trace"; // krótka odpowiedź z adresem i krajem, które widzi strona
const THREADS: usize = 120;
const WAIT: f64 = 8.0;
const ENOUGH: usize = 30; // tyle działających wystarczy, reszty nie sprawdzam
const WAIT_PAGE: f64 = 15.0;

#[derive(Clone)]
struct Px { p: Proxy, ms: u32, cc: String, tz: String, link: String, used: i64, dead: bool, fails: u32 }
impl Px {
    fn json(&self, cur: &str) -> J {
        let id = self.p.id();
        json!({"proxy": self.p.label(), "kind": self.p.kind.trim_end_matches('a'), "ms": self.ms, "cc": self.cc, "link": self.link, "used": self.used, "state": if id == cur { "now" } else if self.dead { "dead" } else if self.used > 0 { "used" } else { "new" }, "id": id, "dead": self.dead})
    }
    fn pack(&self) -> J { let mut o = self.p.pack(); for (k, v) in [("ms", json!(self.ms)), ("cc", json!(self.cc)), ("tz", json!(self.tz)), ("link", json!(self.link)), ("used", json!(self.used)), ("dead", json!(self.dead))] { o[k] = v } o }
    fn unpack(v: &J) -> Option<Px> {
        Proxy::unpack(v).map(|p| Px { p, ms: ji(v, "ms") as u32, cc: js(v, "cc").into(), tz: js(v, "tz").into(), link: js(v, "link").into(), used: ji(v, "used"), dead: jb(v, "dead"), fails: 0 })
    }
}
#[derive(Default)]
struct S { text: String, same: bool, list: Vec<Px>, cur: String, auto: bool, fresh: bool, mask: bool, learning: bool, running: bool, phase: String, total: usize, done: usize, ok: usize, error: String }
pub struct Web { path: PathBuf, check: String, s: Mutex<S>, stop: Mutex<Arc<AtomicBool>>, port: Mutex<u16>, live: Mutex<HashMap<u64, TcpStream>>, seq: AtomicU64, epoch: AtomicU64, entry: AtomicU64, closed: AtomicBool, pub open: AtomicBool }

/// Nowe proxy na listę albo świeże dane do tego, które już na niej jest.
fn put(list: &mut Vec<Px>, p: &Proxy, kind: &str, ms: u32, cc: String) {
    let q = p.with_kind(kind);
    if let Some(x) = list.iter_mut().find(|x| x.p.id() == q.id()) { (x.p, x.ms, x.cc, x.dead, x.fails) = (q, ms, cc, false, 0) } else { list.push(Px { p: q, ms, cc, tz: String::new(), link: String::new(), used: 0, dead: false, fails: 0 }) }
}
impl Web {
    pub fn new(data: &std::path::Path) -> Arc<Web> {
        let v = load_json(&data.join("strony.json")).unwrap_or(json!({"auto": true}));
        // ta sama lista do sprawdzenia co przy pobieraniu; wcześniej wpisana własna zostaje własną
        let same = v.get("same").and_then(J::as_bool).unwrap_or(js(&v, "text").is_empty());
        let s = S { same, text: js(&v, "text").into(), list: jlist(&v, "list").iter().filter_map(Px::unpack).collect(), cur: js(&v, "cur").into(), auto: jb(&v, "auto"), fresh: v.get("fresh").and_then(J::as_bool).unwrap_or(true), mask: v.get("mask").and_then(J::as_bool).unwrap_or(true), ..Default::default() };
        // adres sprawdzający można podmienić tylko w wersji testowej
        let check = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_CHECK").ok() } else { None }.unwrap_or(CHECK.into());
        Arc::new(Web { path: data.join("strony.json"), check, s: Mutex::new(s), stop: Default::default(), port: Mutex::new(0), live: Default::default(), seq: AtomicU64::new(0), epoch: AtomicU64::new(0), entry: AtomicU64::new(0), closed: AtomicBool::new(false), open: AtomicBool::new(false) })
    }
    fn save(&self) {
        let v = { let s = lock(&self.s); json!({"text": s.text, "same": s.same, "auto": s.auto, "fresh": s.fresh, "mask": s.mask, "cur": s.cur, "list": s.list.iter().map(Px::pack).collect::<Vec<_>>()}) };
        let _ = save(&self.path, &v.to_string());
    }
    pub fn close(&self) { self.closed.store(true, SeqCst); self.stop(); self.cut() }
    pub fn state(&self) -> J {
        let s = lock(&self.s);
        let mut l: Vec<&Px> = s.list.iter().collect();
        l.sort_by_key(|x| (x.dead, x.ms));
        json!({"text": s.text, "same": s.same, "auto": s.auto, "fresh": s.fresh, "mask": s.mask, "cur": s.cur, "running": s.running, "phase": s.phase, "total": s.total, "done": s.done, "ok": s.ok, "error": s.error, "list": l.iter().map(|x| x.json(&s.cur)).collect::<Vec<_>>()})
    }
    /// Lista do sprawdzenia i przełącznik „weź następne”.
    pub fn remember(&self, a: &J) -> J {
        { let mut s = lock(&self.s); if let Some(t) = a.get("text").and_then(J::as_str) { s.text = t.trim().into() } if let Some(J::Bool(b)) = a.get("auto") { s.auto = *b } if let Some(J::Bool(b)) = a.get("same") { s.same = *b } if let Some(J::Bool(b)) = a.get("fresh") { s.fresh = *b } if let Some(J::Bool(b)) = a.get("mask") { s.mask = *b } }
        self.save();
        json!({"ok": true})
    }

    // ---- tester
    /// shared: lista z pobierania, brana tylko wtedy, gdy użytkownik wybrał „te same”. Wyniki i tak trafiają wyłącznie tutaj.
    pub fn test(self: &Arc<Self>, a: &J, shared: &str) -> J {
        self.remember(a);
        let bad = |s: &str| json!({"ok": false, "error": s});
        let text = {
            let mut s = lock(&self.s);
            if s.running { return bad("test już trwa") }
            let text = if s.same { shared.to_string() } else { s.text.clone() };
            if net::parse_list(&text, "").0.is_empty() && net::list_urls(&text).is_empty() && s.list.is_empty() { return bad("lista proxy jest pusta") }
            (s.running, s.phase, s.total, s.done, s.ok) = (true, "Pobieram listy proxy…".into(), 0, 0, 0);
            s.error.clear();
            text
        };
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.stop) = stop.clone();
        let me = self.clone();
        spawn(move || {
            let r = me.run(&text, &stop);
            { let mut s = lock(&me.s); s.running = false; s.phase.clear(); if let Err(e) = r { s.error = e.text() } }
            me.save();
            me.learn_all();
        });
        json!({"ok": true})
    }
    /// Z testera stron (pages.rs): działające trafia na listę od razu.
    pub fn add(&self, p: &Proxy, ms: u32, cc: &str) { { let mut s = lock(&self.s); put(&mut s.list, p, &p.kind, ms, cc.into()) } self.look_up(p); self.save() }
    /// Rodzaj łącza od razu po znalezieniu, a nie dopiero po całym teście.
    fn look_up(&self, p: &Proxy) { if { let s = lock(&self.s); s.mask && s.list.iter().any(|x| x.p.id() == p.id() && x.tz.is_empty()) } { self.learned(p) } }
    /// Nowe proxy zastępują stare. To, przez które idzie teraz otwarta strona, zostaje.
    pub fn replace(&self, new: &[(Proxy, u32, String)]) {
        {
            let mut s = lock(&self.s);
            for (p, ms, cc) in new { put(&mut s.list, p, &p.kind, *ms, cc.clone()) }
            let ids: HashSet<String> = new.iter().map(|x| x.0.id()).collect();
            let cur = if self.open.load(SeqCst) { s.cur.clone() } else { String::new() };
            s.list.retain(|x| ids.contains(&x.p.id()) || x.p.id() == cur);
            if !s.list.iter().any(|x| x.p.id() == s.cur) { s.cur.clear() }
        }
        self.save();
    }
    /// Po zmianie proxy strona otwiera się w czystej przeglądarce: bez ciasteczek i logowania z poprzedniego.
    pub fn fresh(&self) -> bool { let s = lock(&self.s); s.fresh || s.mask }
    pub fn masked(&self) -> bool { lock(&self.s).mask }
    /// Nowa tożsamość pasująca do wybranego proxy.
    pub fn mask(&self) -> Option<Mask> {
        let s = lock(&self.s);
        if !s.mask { return None }
        Some(s.list.iter().find(|x| x.p.id() == s.cur).map_or_else(|| Mask::new("", ""), |x| Mask::new(&x.cc, &x.tz)))
    }
    /// Strefa czasu i rodzaj łącza wybranego proxy, jeśli jeszcze ich nie znam.
    pub fn learn(&self) {
        let Some(p) = self.unknown() else { return };
        self.learned(&p);
        self.save();
    }
    pub fn unknown(&self) -> Option<Proxy> { let s = lock(&self.s); if !s.mask { return None } s.list.iter().find(|x| x.p.id() == s.cur && x.tz.is_empty()).map(|x| x.p.clone()) }
    fn learned(&self, p: &Proxy) {
        let Some((tz, link)) = mask::who(p) else { return };
        if let Some(x) = lock(&self.s).list.iter_mut().find(|x| x.p.id() == p.id()) { (x.tz, x.link) = (tz, link.into()) }
    }
    /// To samo dla całej listy, żeby domowe łącza szły pierwsze.
    pub fn learn_all(&self) {
        let todo: Vec<Proxy> = { let mut s = lock(&self.s); if !s.mask || s.learning { return } s.learning = true; s.list.iter().filter(|x| !x.dead && x.tz.is_empty()).map(|x| x.p.clone()).collect() };
        let n = AtomicUsize::new(0);
        std::thread::scope(|sc| for _ in 0..16.min(todo.len()) { sc.spawn(|| while let Some(p) = todo.get(n.fetch_add(1, SeqCst)) { if self.closed.load(SeqCst) { return } self.learned(p) }); });
        lock(&self.s).learning = false;
        if !todo.is_empty() { self.save() }
    }
    pub fn stop(&self) { lock(&self.stop).store(true, SeqCst) }
    pub fn running(&self) -> bool { lock(&self.s).running }
    fn run(&self, text: &str, stop: &AtomicBool) -> R<()> {
        let (mut items, _, failed) = net::gather(text, "");
        // najpierw te, które już mam: od razu widać, które dalej działają
        let known: Vec<Proxy> = lock(&self.s).list.iter().map(|x| x.p.clone()).collect();
        let mut ids: HashSet<String> = known.iter().map(Proxy::id).collect();
        items.retain(|p| ids.insert(p.id()));
        if known.is_empty() && items.is_empty() { return Err(E::msg(if failed.is_empty() { "lista proxy jest pusta".into() } else { format!("nie udało się pobrać list: {}", failed.join(", ")) })) }
        // z długich list biorę losową kolejność, bo początek bywa u wszystkich ten sam i zajechany
        for i in (1..items.len()).rev() { items.swap(i, random() as usize % (i + 1)) }
        let old = known.len();
        { let mut s = lock(&self.s); s.total = old + items.len(); s.phase = "Testuję proxy…".into() }
        let (all, seen, ok) = (net::Sieve::new(known, items), AtomicUsize::new(0), AtomicUsize::new(0));
        let over = || stop.load(SeqCst) || seen.load(SeqCst) >= old && ok.load(SeqCst) >= ENOUGH;
        let dead = |_: Proxy, _: E| if !stop.load(SeqCst) { lock(&self.s).done += 1 };
        std::thread::scope(|sc| { all.run(sc, &over, &dead); for _ in 0..THREADS {
            sc.spawn(|| while let Some(p) = all.next(&over) {
                seen.fetch_add(1, SeqCst);
                let r = self.probe(&p, stop).and_then(|(kind, ms, cc)| {
                    let q = p.with_kind(kind);
                    let mut sum = ms;
                    for _ in 0..2 { nap(1.0); sum += self.probe(&q, stop)?.1 }
                    Some((kind, sum / 3, cc))
                });
                if stop.load(SeqCst) && r.is_none() { return }
                let found = r.as_ref().map(|r| p.with_kind(r.0));
                let mut s = lock(&self.s);
                s.done += 1;
                match r {
                    // darmowe proxy często odpowie raz, a potem milczy: na listę trafia dopiero po trzech udanych próbach
                    Some((kind, ms, cc)) => {
                        s.ok += 1;
                        ok.fetch_add(1, SeqCst);
                        put(&mut s.list, &p, kind, ms, cc);
                    }
                    None => if let Some(x) = s.list.iter_mut().find(|x| x.p.id() == p.id()) { x.dead = true },
                }
                drop(s);
                if let Some(q) = found { self.look_up(&q) }
            });
        } });
        Ok(())
    }
    /// Otwiera przez proxy krótką stronę po https z prawdziwym certyfikatem. Prędkość nie ma znaczenia.
    pub fn probe(&self, p: &Proxy, stop: &AtomicBool) -> Option<(&'static str, u32, String)> {
        let kinds: &[&'static str] = match p.kind.as_str() { "http" => &["http"], "socks5" => &["socks5", "socks4a"], "socks4" | "socks4a" => &["socks4a"], _ => &["http", "socks5", "socks4a"] };
        for k in kinds {
            if stop.load(SeqCst) { return None }
            let t = Instant::now();
            match net::limited(WAIT * 1.5, || net::ask(Some(&p.with_kind(k)), "GET", &self.check, &[], None, secs(WAIT)).and_then(|mut r| Ok((r.status, String::from_utf8_lossy(&r.read_all(4096)?).into_owned())))) {
                Ok((200, b)) if b.contains("ip=") => return Some((k, t.elapsed().as_millis() as u32, cap(r"(?m)^loc=([A-Z]{2})\s*$", &b).map_or(String::new(), |m| m[1].clone()))),
                Err(E::Dead(_)) => return None, // nie da się nawet połączyć
                Err(E::Fail(_, true)) => return None, // to na pewno ten typ, tylko odmawia
                _ => {}
            }
        }
        None
    }

    // ---- wybór proxy
    /// id z listy albo pusty: najszybsze, najlepiej jeszcze nieużywane.
    pub fn pick(&self, id: &str) -> J {
        let r = {
            let mut s = lock(&self.s);
            let cur = s.cur.clone();
            let i = if id.is_empty() { s.list.iter().enumerate().filter(|(_, x)| !x.dead && x.p.id() != cur).min_by_key(|(_, x)| (x.used > 0, if s.mask { mask::rank(&x.link) } else { 0 }, x.used, x.ms)).map(|x| x.0) } else { s.list.iter().position(|x| x.p.id() == id) };
            match i {
                None => json!({"ok": false, "error": "nie ma działającego proxy — uruchom test"}),
                Some(i) => {
                    if s.fresh || s.mask { self.epoch.fetch_add(1, SeqCst); } // stara karta nie może już nic wysłać przez nowe proxy
                    let x = &mut s.list[i];
                    (x.used, x.fails, x.dead) = (unix() as i64, 0, false);
                    let (id, out) = (x.p.id(), x.json(&x.p.id()));
                    s.cur = id;
                    json!({"ok": true, "px": out})
                }
            }
        };
        if jb(&r, "ok") { self.cut(); self.save() }
        r
    }
    pub fn forget(&self, what: &str) -> J {
        {
            let mut s = lock(&self.s);
            let cur = s.cur.clone();
            match what { "dead" => s.list.retain(|x| !x.dead || x.p.id() == cur), "used" => for x in s.list.iter_mut() { x.used = 0 }, _ => {} }
        }
        self.save();
        json!({"ok": true})
    }
    fn current(&self) -> Option<Proxy> { let s = lock(&self.s); s.list.iter().find(|x| x.p.id() == s.cur).map(|x| x.p.clone()) }
    pub fn ready(&self) -> bool { self.current().is_some() }
    /// Strona się nie otworzyła . true: jest już następne i warto spróbować jeszcze raz.
    pub fn failed(&self) -> bool {
        let auto = {
            let mut s = lock(&self.s);
            let cur = s.cur.clone();
            if let Some(x) = s.list.iter_mut().find(|x| x.p.id() == cur) { x.fails += 1; if x.fails >= 2 { x.dead = true } }
            s.auto
        };
        self.save();
        auto && jb(&self.pick(""), "ok")
    }
    /// Zrywa połączenia przez poprzednie proxy, żeby po zmianie strona nie szła starą drogą.
    fn cut(&self) { for (_, c) in lock(&self.live).drain() { let _ = c.shutdown(Shutdown::Both); } }

    // ---- serwer proxy dla okna ze stroną
    pub fn port(self: &Arc<Self>) -> std::io::Result<u16> {
        // każda przeglądarka ma własne wejście, a wejście poprzedniej przestaje działać
        let mut port = lock(&self.port);
        let epoch = self.epoch.fetch_add(1, SeqCst) + 1;
        self.entry.store(epoch, SeqCst);
        if *port != 0 { let _ = TcpStream::connect(("127.0.0.1", *port)); } // budzi stare, żeby zauważyło, że to koniec
        let l = TcpListener::bind("127.0.0.1:0")?;
        *port = l.local_addr()?.port();
        let me = self.clone();
        spawn(move || for c in l.incoming() {
            if me.closed.load(SeqCst) || me.epoch.load(SeqCst) != epoch { return }
            let Ok(c) = c else { nap(0.05); continue };
            let me = me.clone();
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || { let _ = me.serve(c, epoch); });
        });
        Ok(*port)
    }
    pub fn turn(&self) -> u64 { self.epoch.load(SeqCst) }
    /// Od powstania ostatniej przeglądarki wybrano już inne proxy, więc jej wejście nie działa i trzeba zrobić nową.
    pub fn stale(&self) -> bool { self.entry.load(SeqCst) != self.epoch.load(SeqCst) }
    fn serve(&self, mut c: TcpStream, epoch: u64) -> R<()> {
        let _ = c.set_nodelay(true);
        let id = self.seq.fetch_add(1, SeqCst);
        lock(&self.live).insert(id, c.try_clone()?);
        let r = self.relay(&mut c, epoch);
        lock(&self.live).remove(&id);
        let _ = c.shutdown(Shutdown::Both);
        r
    }
    fn relay(&self, c: &mut TcpStream, epoch: u64) -> R<()> {
        c.set_read_timeout(Some(Duration::from_secs(60)))?;
        let (mut buf, mut b) = (vec![], [0u8; 8192]);
        let end = loop {
            let n = c.read(&mut b)?;
            if n == 0 { return Ok(()) }
            buf.extend_from_slice(&b[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break i + 4 }
            if buf.len() > 1 << 18 { return Ok(()) }
        };
        let rest = buf.split_off(end);
        let head = String::from_utf8_lossy(&buf).into_owned();
        let first: Vec<&str> = head.lines().next().unwrap_or("").split(' ').collect();
        if first.len() != 3 { return Ok(()) }
        let tunnel = first[0] == "CONNECT";
        let Some(u) = net::Url::parse(&if tunnel { format!("https://{}", first[1]) } else { first[1].to_string() }).filter(|u| tunnel || !u.https) else { return answer(c, 400) };
        if local(&u.host) { return answer(c, 403) } // strona z internetu nie ma czego szukać w domowej sieci
        let Some((mut s, p)) = self.out(&u.host, u.port, tunnel, epoch) else { return answer(c, 502) };
        s.set_read_timeout(None)?;
        s.set_write_timeout(Some(Duration::from_secs(60)))?;
        c.set_read_timeout(None)?;
        if tunnel { c.write_all(b"HTTP/1.1 200 OK\r\n\r\n")? } else {
            let whole = p.kind == "http"; // zwykłe http: proxy dostaje pełny adres, a SOCKS samą ścieżkę
            let mut q = format!("{} {} HTTP/1.1\r\n", first[0], if whole { first[1] } else { &u.path });
            for l in head.lines().skip(1).filter(|l| !l.is_empty() && !hit(r"(?i)^(proxy-[\w-]+|connection|keep-alive):", l)) { q += l; q += "\r\n" }
            if whole && !p.user.is_empty() { q += &format!("Proxy-Authorization: {}\r\n", p.basic()) }
            s.write_all((q + "Connection: close\r\n\r\n").as_bytes())?;
        }
        s.write_all(&rest)?;
        let (mut c2, mut s2) = (c.try_clone()?, s.try_clone()?);
        let up = std::thread::Builder::new().stack_size(128 << 10).spawn(move || { pump(&mut c2, &mut s2); let _ = s2.shutdown(Shutdown::Both); })?;
        pump(&mut s, c);
        let _ = c.shutdown(Shutdown::Both);
        let _ = up.join();
        Ok(())
    }
    /// Połączenie ze stroną przez wybrane proxy. Gdy przestało odpowiadać, bierze następne (o ile wolno).
    fn out(&self, host: &str, port: u16, tunnel: bool, epoch: u64) -> Option<(TcpStream, Proxy)> {
        for _ in 0..3 {
            let p = self.current()?;
            if self.epoch.load(SeqCst) != epoch { return None }
            let e = match dial(&p, host, port, tunnel) {
                Ok(s) => { if let Some(x) = lock(&self.s).list.iter_mut().find(|x| x.p.id() == p.id()) { x.fails = 0 } return Some((s, p)) }
                Err(e) => e,
            };
            // proxy żyje, tylko nie wpuszcza na tę jedną stronę: to jeszcze nie powód, żeby je zmieniać
            if !matches!(e, E::Dead(_)) { return None }
            let next = {
                let mut s = lock(&self.s);
                if s.cur != p.id() { continue } // ktoś już zmienił
                let auto = s.auto;
                let Some(x) = s.list.iter_mut().find(|x| x.p.id() == p.id()) else { return None };
                x.fails += 1;
                if x.fails < 2 { continue }
                x.dead = true;
                auto
            };
            let r = if next { self.pick("") } else { self.save(); json!({"ok": false}) };
            if jb(&r, "ok") && self.fresh() { crate::window::run(|w| w.site_do("dead")) } // strona zaczyna od nowa w czystej przeglądarce
            emit("web", json!({"what": if jb(&r, "ok") { "switched" } else { "lost" }, "px": r["px"]}));
            if !jb(&r, "ok") { return None }
        }
        None
    }
}
/// Przeciążone proxy często gubi połączenie. Gdy pierwsza próba milczy, po chwili rusza druga i trzecia; wygrywa najszybsza.
fn dial(p: &Proxy, host: &str, port: u16, tunnel: bool) -> R<TcpStream> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (end, mut started, mut failed, mut last) = (Instant::now() + secs(WAIT_PAGE), 0, 0, E::Fail("timeout".into(), true));
    loop {
        if started < 3 && (started == failed || Instant::now() + secs(WAIT_PAGE - 3.0 * started as f64) >= end) {
            let (tx, p, host) = (tx.clone(), p.clone(), host.to_string());
            started += 1;
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || { let _ = tx.send(net::open_socket(Some(&p), &host, port, secs(WAIT_PAGE), tunnel)); });
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(s)) => return Ok(s),
            Ok(Err(e)) => { if matches!(e, E::Fail(_, true)) { return Err(e) } failed += 1; last = e; if failed == 3 { return Err(last) } }
            Err(_) => if Instant::now() >= end { return Err(last) }
        }
    }
}
fn answer(c: &mut TcpStream, code: u16) -> R<()> { Ok(c.write_all(format!("HTTP/1.1 {code} MegaBypass\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes())?) }
fn pump(from: &mut TcpStream, to: &mut TcpStream) {
    let mut b = vec![0u8; 32 << 10];
    while let Ok(n) = from.read(&mut b) { if n == 0 || to.write_all(&b[..n]).is_err() { return } }
}
/// Ten komputer i sieć domowa.
pub fn local(host: &str) -> bool {
    if cfg!(debug_assertions) && std::env::var_os("MEGABYPASS_CHECK").is_some() { return false } // testy mają strony u siebie
    let h = host.trim_end_matches('.').to_lowercase();
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.octets()[0] == 100 && (64..128).contains(&a.octets()[1]),
        Ok(IpAddr::V6(a)) => a.is_loopback() || a.is_unspecified() || a.to_ipv4_mapped().is_some() || matches!(a.segments()[0] & 0xffc0, 0xfe80 | 0xfec0) || a.segments()[0] & 0xfe00 == 0xfc00,
        Err(_) => !h.contains('.') || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".lan") || h.ends_with(".home.arpa"),
    }
}
/// To, co wpisano w pole adresu: strona albo pytanie do wyszukiwarki.
pub fn address(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() { return None }
    if hit(r"(?i)^https?://[^\s/]+", t) { return Some(t.into()) }
    if hit(r"(?i)^[a-z][a-z0-9+.-]*:(?!\d+(/|$))", t) { return None }
    if hit(r"(?i)^[^\s/?#]+\.[a-z0-9-]{2,}(:\d+)?([/?#]\S*)?$", t) { return Some(format!("https://{t}")) }
    Some(format!("https://duckduckgo.com/?q={}", net::quote(t)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let a = |t| address(t).unwrap_or_default();
        assert_eq!(a("example.com"), "https://example.com");
        assert_eq!(a(" example.com/a?b=1 "), "https://example.com/a?b=1");
        assert_eq!(a("example.com:8443/x"), "https://example.com:8443/x");
        assert_eq!(a("http://example.com"), "http://example.com");
        assert_eq!(a("jaka jest pogoda"), "https://duckduckgo.com/?q=jaka%20jest%20pogoda");
        for t in ["", "javascript:alert(1)", "file:///C:/x", "mb://localhost/panel.html"] { assert_eq!(address(t), None, "{t}") }
    }
    #[test]
    fn home_is_closed() {
        for h in ["localhost", "127.0.0.1", "192.168.1.1", "10.0.0.1", "172.16.5.5", "169.254.1.1", "::1", "fe80::1", "router.lan", "mb.localhost", "::ffff:127.0.0.1", "0.0.0.0", "nas"] { assert!(local(h), "{h}") }
        for h in ["example.com", "1.1.1.1", "2606:4700::1111", "mega.nz"] { assert!(!local(h), "{h}") }
    }
    #[test]
    fn lists() {
        let u = net::list_urls("https://raw.x/main/http.txt\nhttp://1.2.3.4:80\n1.2.3.4:80\nhttps://x.y/socks5.txt\nhttps://x.y/all.txt\nhttps://x.y/all.txt");
        assert_eq!(u.iter().map(|x| x.1).collect::<Vec<_>>(), ["http", "socks5", ""]);
    }
    #[test]
    fn choosing() {
        let d = std::env::temp_dir().join(format!("mbweb{:x}", random()));
        std::fs::create_dir_all(&d).unwrap();
        let px = |h: &str, ms: u32| json!({"kind": "http", "host": h, "port": 80, "ms": ms, "cc": "DE"});
        std::fs::write(d.join("strony.json"), json!({"auto": true, "list": [px("a", 300), px("b", 100), px("c", 200)]}).to_string()).unwrap();
        let w = Web::new(&d);
        let who = |r: J| js(&r["px"], "proxy").to_string();
        assert_eq!([who(w.pick("")), who(w.pick("")), who(w.pick("")), who(w.pick(""))], ["b:80", "c:80", "a:80", "b:80"]);
        assert_eq!(who(w.pick("c:80|")), "c:80");
        assert!(w.failed()); // jedna wpadka jeszcze nie skreśla
        w.pick("c:80|");
        for _ in 0..2 { w.pick("c:80|"); }
        lock(&w.s).list[2].fails = 1;
        assert!(w.failed());
        let s = Web::new(&d).state(); // zapisane na dysku
        assert_eq!(jlist(&s, "list").iter().map(|x| js(x, "state")).collect::<Vec<_>>(), ["now", "used", "dead"][..].iter().copied().collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(d);
    }
}
