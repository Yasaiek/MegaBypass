//! Podsumowanie pobierania: ile czego się pobrało, skąd, w jakim czasie i czego brakuje. Leży na dysku, więc
//! przeżywa aktualizację i zamknięcie programu. Dopóki ktoś go nie zamknie, program się nie aktualizuje.
use crate::{sort::Kind, util::*};
use serde_json::json;
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex}, time::Instant};

const QUIET: f64 = 6.0; // tyle sekund nic się nie dzieje i dopiero wtedy to koniec: między linkami bywają przerwy
const BLIND: f64 = 60.0; // tyle czekam na pierwszą wiadomość od panelu (po starcie sam wznawia swoją kolejkę)
const FAILS: usize = 500; // tyle nieudanych pamiętam z nazwy, reszta to sama liczba

#[derive(Default, Clone)]
struct Site { name: String, photos: i64, videos: i64, other: i64, bytes: u64 }
#[derive(Default, Clone)]
struct Fail { key: String, name: String, why: String, site: String }
#[derive(Default, Clone)]
struct Sum { start: f64, end: f64, secs: f64, removed: i64, more: i64, links: i64, sites: Vec<Site>, fails: Vec<Fail> }
impl Sum {
    fn new() -> Sum { Sum { start: unix(), end: unix(), ..Default::default() } }
    fn empty(&self) -> bool { self.sites.is_empty() && self.fails.is_empty() }
    fn site(&mut self, name: &str) -> &mut Site {
        let i = self.sites.iter().position(|s| s.name == name).unwrap_or_else(|| { self.sites.push(Site { name: name.into(), ..Default::default() }); self.sites.len() - 1 });
        &mut self.sites[i]
    }
    fn fail(&mut self, f: Fail) {
        if let Some(old) = self.fails.iter_mut().find(|x| x.key == f.key) { *old = f } else if self.fails.len() < FAILS { self.fails.push(f) } else { self.more += 1 }
    }
    /// Skończyło się coś jeszcze, zanim ktoś obejrzał poprzednie: jedno wspólne podsumowanie.
    fn join(&mut self, b: Sum) {
        self.links += b.links;
        (self.end, self.secs, self.removed, self.more) = (b.end, self.secs + b.secs, self.removed + b.removed, self.more + b.more);
        for s in b.sites { let t = self.site(&s.name); (t.photos, t.videos, t.other, t.bytes) = (t.photos + s.photos, t.videos + s.videos, t.other + s.other, t.bytes + s.bytes) }
        for f in b.fails { self.fail(f) }
    }
    fn json(&self) -> J {
        let (mut p, mut v, mut o, mut b) = (0, 0, 0, 0);
        for s in &self.sites { (p, v, o, b) = (p + s.photos, v + s.videos, o + s.other, b + s.bytes) }
        json!({"start": self.start, "end": self.end, "secs": self.secs.round(), "removed": self.removed, "more": self.more, "links": self.links, "photos": p, "videos": v, "other": o, "files": p + v + o, "bytes": b, "failed": self.fails.len() as i64 + self.more,
            "sites": self.sites.iter().map(|s| json!({"name": s.name, "photos": s.photos, "videos": s.videos, "other": s.other, "bytes": s.bytes})).collect::<Vec<_>>(),
            "fails": self.fails.iter().map(|f| json!({"key": f.key, "name": f.name, "why": f.why, "site": f.site})).collect::<Vec<_>>()})
    }
    fn read(d: &J) -> Option<Sum> {
        d.is_object().then(|| Sum { start: d["start"].as_f64().unwrap_or(0.0), end: d["end"].as_f64().unwrap_or(0.0), secs: d["secs"].as_f64().unwrap_or(0.0), removed: ji(d, "removed"), more: ji(d, "more"), links: ji(d, "links"),
            sites: jlist(d, "sites").iter().map(|s| Site { name: js(s, "name").into(), photos: ji(s, "photos"), videos: ji(s, "videos"), other: ji(s, "other"), bytes: ji(s, "bytes").max(0) as u64 }).collect(),
            fails: jlist(d, "fails").iter().map(|f| Fail { key: js(f, "key").into(), name: js(f, "name").into(), why: js(f, "why").into(), site: js(f, "site").into() }).collect() })
    }
}

/// Licznik od pierwszego uruchomienia: same liczby, bez nazw i linków.
#[derive(Default, Clone, Copy)]
struct All { photos: i64, videos: i64, other: i64, bytes: u64 }

/// cur: to, co leci teraz; done: skończone, czeka, aż ktoś je zamknie; prev: ostatnie skończone, do liczników na ekranie.
struct S { cur: Option<Sum>, done: Option<Sum>, prev: Option<Sum>, all: All, panel: Option<bool>, calm: f64, last: Instant, born: Instant, saved: Instant }
pub struct Recap { path: PathBuf, s: Mutex<S>, dirty: AtomicBool, emit: Box<dyn Fn(J) + Send + Sync> }
impl Recap {
    pub fn new(data: &std::path::Path, emit: Box<dyn Fn(J) + Send + Sync>) -> Arc<Recap> {
        let path = data.join("podsumowanie.json");
        let d = load_json(&path).unwrap_or(J::Null);
        let now = Instant::now();
        Arc::new(Recap { path, dirty: AtomicBool::new(false), emit, s: Mutex::new(S { cur: Sum::read(&d["cur"]), done: Sum::read(&d["done"]), prev: None, all: All { photos: ji(&d["all"], "photos"), videos: ji(&d["all"], "videos"), other: ji(&d["all"], "other"), bytes: ji(&d["all"], "bytes").max(0) as u64 }, panel: None, calm: 0.0, last: now, born: now, saved: now }) })
    }
    fn on(&self, f: impl FnOnce(&mut Sum)) {
        let mut s = lock(&self.s);
        s.calm = 0.0;
        let c = s.cur.get_or_insert_with(Sum::new);
        c.end = unix();
        f(c);
        self.dirty.store(true, SeqCst);
    }
    pub fn file(&self, kind: Kind, size: u64, site: &str) {
        { let a = &mut lock(&self.s).all; a.bytes += size; match kind { Kind::Photo => a.photos += 1, Kind::Video => a.videos += 1, Kind::Other => a.other += 1 } }
        self.on(|c| { let s = c.site(site); s.bytes += size; match kind { Kind::Photo => s.photos += 1, Kind::Video => s.videos += 1, Kind::Other => s.other += 1 } })
    }
    pub fn fail(&self, key: &str, name: &str, why: &str, site: &str) { self.on(|c| c.fail(Fail { key: key.into(), name: name.into(), why: why.into(), site: site.into() })) }
    /// Cały link gotowy.
    pub fn link(&self) { self.on(|c| c.links += 1) }
    /// Liczby na ekran główny: z tego pobierania (albo z ostatniego, gdy nic nie leci) i łącznie.
    pub fn counts(&self) -> J {
        let s = lock(&self.s);
        let n = s.cur.as_ref().or(s.prev.as_ref()).cloned().unwrap_or_default();
        let (p, v, o, b) = n.sites.iter().fold((0, 0, 0, 0), |a, s| (a.0 + s.photos, a.1 + s.videos, a.2 + s.other, a.3 + s.bytes));
        json!({"now": {"files": p + v + o, "photos": p, "videos": v, "bytes": b, "links": n.links, "failed": n.fails.len() as i64 + n.more, "secs": n.secs.round()},
            "all": {"files": s.all.photos + s.all.videos + s.all.other, "photos": s.all.photos, "videos": s.all.videos, "bytes": s.all.bytes}})
    }
    pub fn removed(&self, n: i64) { if n > 0 { self.on(|c| c.removed += n) } }
    /// Kolejna próba: to już nie jest nieudane.
    pub fn again(&self, key: &str) {
        let mut s = lock(&self.s);
        let Some(c) = s.cur.as_mut() else { return };
        let n = c.fails.len();
        c.fails.retain(|f| f.key != key);
        if c.fails.len() != n { self.dirty.store(true, SeqCst) }
    }
    /// Panel mówi, czy jeszcze odblokowuje linki albo sam ponowi nieudany film.
    pub fn panel(&self, busy: bool) { lock(&self.s).panel = Some(busy) }
    /// Reset wyrzuca to, co było w toku. Skończone i jeszcze nieobejrzane zostaje.
    pub fn forget(&self) { { let mut s = lock(&self.s); (s.cur, s.prev) = (None, None) } self.dirty.store(true, SeqCst) }
    /// Co sekundę. active: silniki mają coś w kolejce, moving: nie stoją na pauzie.
    pub fn tick(&self, active: bool, moving: bool) {
        let mut ready = false;
        {
            let mut s = lock(&self.s);
            let dt = s.last.elapsed().as_secs_f64().min(5.0); // uśpiony komputer nie pobiera
            s.last = Instant::now();
            let busy = s.panel == Some(true);
            if active || busy {
                s.calm = 0.0;
                let c = s.cur.get_or_insert_with(Sum::new);
                if moving || busy { c.secs += dt; self.dirty.store(true, SeqCst) }
            } else if s.cur.is_some() && (s.panel.is_some() || s.born.elapsed().as_secs_f64() > BLIND) {
                s.calm += dt;
                if s.calm >= QUIET {
                    let c = s.cur.take().unwrap_or_default();
                    if !c.empty() { s.prev = Some(c.clone()); match &mut s.done { Some(d) => d.join(c), None => s.done = Some(c) } ready = true }
                    self.dirty.store(true, SeqCst);
                }
            }
            if !ready && (!self.dirty.load(SeqCst) || s.saved.elapsed().as_secs() < 3) { return }
            s.saved = Instant::now();
        }
        self.save();
        if ready { (self.emit)(self.state()) }
    }
    pub fn waiting(&self) -> bool { lock(&self.s).done.is_some() }
    pub fn state(&self) -> J { lock(&self.s).done.as_ref().map_or(J::Null, Sum::json) }
    /// Obejrzane. end mówi, które: gdy w tej samej chwili doszło nowe, zostaje na ekranie.
    pub fn close(&self, end: f64) -> bool {
        { let mut s = lock(&self.s); if s.done.as_ref().is_none_or(|d| (d.end - end).abs() > 0.01) { return false } s.done = None; }
        self.save();
        true
    }
    pub fn save(&self) {
        self.dirty.store(false, SeqCst);
        let text = { let s = lock(&self.s); json!({"cur": s.cur.as_ref().map(Sum::json), "done": s.done.as_ref().map(Sum::json), "all": {"photos": s.all.photos, "videos": s.all.videos, "other": s.all.other, "bytes": s.all.bytes}}).to_string() };
        if save(&self.path, &text).is_err() { self.dirty.store(true, SeqCst) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole() {
        let dir = std::env::temp_dir().join(format!("mb-recap-{:x}", random()));
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Recap::new(&dir, Box::new(|_| {}));
        let end = |r: &Recap| { r.panel(false); lock(&r.s).calm = QUIET; r.tick(false, false) };
        let r = open();
        r.tick(true, true);
        end(&r);
        assert!(!r.waiting(), "nic się nie pobrało, więc nie ma o czym pisać");
        r.file(Kind::Photo, 10, "mega");
        r.file(Kind::Video, 20, "CDA");
        r.fail("a", "a.mp4", "powód", "CDA");
        r.fail("a", "a.mp4", "inny powód", "CDA");
        r.fail("b", "b.mp4", "powód", "mega");
        r.again("b");
        r.save();
        let r = open(); // zamknięcie programu niczego nie gubi
        assert!(!r.waiting());
        lock(&r.s).calm = QUIET;
        r.tick(false, false);
        assert!(!r.waiting(), "panel jeszcze się nie odezwał");
        end(&r);
        let s = r.state();
        assert_eq!((ji(&s, "files"), ji(&s, "photos"), ji(&s, "videos"), ji(&s, "bytes"), ji(&s, "failed"), jlist(&s, "sites").len()), (2, 1, 1, 30, 1, 2));
        assert_eq!(js(&s["fails"][0], "why"), "inny powód");
        let r = open();
        assert!(r.waiting());
        r.file(Kind::Other, 5, "mega"); // następne, zanim ktoś obejrzał poprzednie
        assert_eq!(ji(&r.state(), "files"), 2);
        let old = r.state()["end"].as_f64().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        r.file(Kind::Other, 5, "mega");
        end(&r);
        assert_eq!(ji(&r.state(), "files"), 4);
        assert!(!r.close(old), "to już inne podsumowanie");
        assert!(r.close(r.state()["end"].as_f64().unwrap()) && !r.waiting() && !open().waiting());
        r.file(Kind::Other, 5, "mega");
        r.link();
        assert_eq!((ji(&r.counts()["now"], "files"), ji(&r.counts()["now"], "links")), (1, 1));
        r.forget();
        assert_eq!((ji(&r.counts()["now"], "files"), ji(&r.counts()["all"], "files"), ji(&r.counts()["all"], "bytes")), (0, 5, 45), "reset nie rusza licznika łącznego");
        r.save();
        assert_eq!(ji(&open().counts()["all"], "files"), 5);
        end(&r);
        assert!(!r.waiting(), "reset");
        for i in 0..FAILS + 7 { r.fail(&i.to_string(), "x", "y", "mega") }
        end(&r);
        assert_eq!(ji(&r.state(), "failed"), FAILS as i64 + 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
