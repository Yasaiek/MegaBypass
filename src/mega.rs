//! Własny silnik pobierania z mega.nz, wzorowany na MegaBasterd (tonikelope, GPL-3.0): podział pliku na kawałki,
//! ponawianie, limit transferu, SmartProxy i końcowe sprawdzenie, czy plik jest cały.
//!
//! Plik idzie w kilku połączeniach naraz prosto na swoje miejsce w nazwa.mctemp; obok leży nazwa.mctemp.chunk
//! z informacją, czego jeszcze brakuje, więc po przerwie pobieranie rusza od tego samego miejsca.
use crate::{net::{self, E, Proxy, R}, slow::Live, sort::{self as so, Kind, Layout}, util::*};
use aes::{cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit, KeyIvInit, StreamCipher, StreamCipherSeek}, Aes128};
use serde_json::json;
use std::{collections::{HashMap, HashSet, VecDeque}, fs::File as Fs, io::{Read, Seek, SeekFrom, Write}, path::PathBuf, sync::{atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering::SeqCst}, Arc, Mutex, OnceLock, RwLock}, time::{Duration, Instant}};

#[path = "peek.rs"]
mod peek;
#[path = "stop.rs"]
mod stop;
use peek::{Item, Look};

const EXTRA: usize = 4; // o tyle małych plików więcej niż dużych, gdy liczbę dobiera program
pub const TOP: usize = 10; // najwięcej plików naraz do wyboru
const SMALL: u64 = 8 << 20;
const SLOTS: u64 = 6; // połączenia na plik
const BLOCK: u64 = 8 << 20; // kawałek dla jednego połączenia
const PER_PROXY: usize = 8; // połączenia naraz przez jedno proxy
const STALL: f64 = 600.0; // tyle sekund bez postępu (gdy internet działa) = nieudane podejście
fn dead_code(c: i64) -> bool { matches!(c, -9 | -11 | -14 | -16) }

// ------------------------------------------------------------------ linki, klucze, nazwy
#[derive(Debug, PartialEq, Clone)]
pub struct Link { pub folder: bool, pub id: String, pub key: String, pub sub: String, pub node: String }

pub fn parse_link(link: &str) -> Result<Link, String> {
    let s = sub(r"(?i)(mega(?:\.co)?\.nz/)embed/(?=[\w-]{8}#)", &net::unquote(link.trim()), "${1}file/");
    let (folder, id, key, what, inner) = if let Some(m) = cap(r"(?i)mega(?:\.co)?\.nz/(?:embed/?)?(folder|file)/([\w-]{8})(?:#([\w-]+))?(?:/(folder|file)/([\w-]{8}))?", &s) {
        (m[1].eq_ignore_ascii_case("folder"), m[2].clone(), m[3].clone(), m[4].to_lowercase(), m[5].clone())
    } else if let Some(m) = cap(r"(?i)mega(?:\.co)?\.nz/(?:embed/?)?#(F?)!([\w-]{8})(?:!([\w-]+))?(?:([!?])([\w-]{8}))?", &s) {
        (!m[1].is_empty(), m[2].clone(), m[3].clone(), match m[4].as_str() { "!" => "folder", "?" => "file", _ => "" }.to_string(), m[5].clone())
    } else { return Err("to nie jest link do pliku ani folderu mega".into()) };
    if key.is_empty() { return Err("link nie ma klucza (części po #), więc nie da się go odszyfrować".into()) }
    let need = if folder { 22 } else { 43 };
    if key.len() < need || !key.is_ascii() { return Err("klucz w linku jest ucięty — skopiuj cały link".into()) }
    let pick = |k: &str| if folder && what == k { inner.clone() } else { String::new() };
    Ok(Link { folder, id, key: key[..need].into(), sub: pick("folder"), node: pick("file") })
}
fn cipher(key: &[u8]) -> Aes128 { Aes128::new(GenericArray::from_slice(&key[..16])) }
fn ecb_decrypt(key: &[u8], data: &[u8]) -> Vec<u8> {
    let (c, mut d) = (cipher(key), data.to_vec());
    for b in d.chunks_exact_mut(16) { c.decrypt_block(GenericArray::from_mut_slice(b)) }
    d
}
fn cbc_decrypt(key: &[u8], raw: &[u8]) -> Vec<u8> {
    let raw = &raw[..raw.len() / 16 * 16];
    let mut d = ecb_decrypt(key, raw);
    for i in 16..d.len() { d[i] ^= raw[i - 16] }
    d
}
/// Nazwa z zaszyfrowanych atrybutów albo None, gdy klucz nie pasuje.
fn attr_name(text: &str, key: &[u8]) -> Option<String> {
    let d = cbc_decrypt(key, &b64_dec(text)?);
    if !d.starts_with(b"MEGA{") { return None }
    let t = String::from_utf8_lossy(&d[4..]).trim_end_matches('\0').to_string();
    // znaki sterujące w nazwie zdarzają się w starych plikach, a JSON ich nie lubi
    let t: String = t.chars().map(|c| if (c as u32) < 32 { ' ' } else { c }).collect();
    let v = serde_json::Deserializer::from_str(&t).into_iter::<J>().next()?.ok()?;
    match v.get("n")? { J::String(s) if !s.is_empty() => Some(s.clone()), J::Number(n) => Some(n.to_string()), _ => None }
}
/// Klucz pliku (32 bajty) -> (klucz AES, nonce, suma kontrolna).
pub fn split_key(k: &[u8]) -> ([u8; 16], [u8; 8], [u8; 8]) {
    let mut a = [0; 16];
    for i in 0..16 { a[i] = k[i] ^ k[i + 16] }
    (a, k[16..24].try_into().unwrap(), k[24..32].try_into().unwrap())
}
/// Jedna część ścieżki: bezpieczna dla Windows i bez wychodzenia z folderu.
pub fn clean(name: &str) -> String {
    let s: String = name.chars().map(|c| if "<>:\"/\\|?*\x7f".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
    let mut s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.trim_matches('.').is_empty() { s = "_".into() }
    if hit(r"(?i)^(con|prn|aux|nul|com\d|lpt\d)(\.|$)", &s) { s = format!("_{s}") }
    let n = s.chars().count();
    if n > 120 {
        let (stem, ext) = split_ext(&s);
        let ext = if ext.chars().count() <= 12 { ext } else { "" };
        let stem = if ext.is_empty() { &s } else { stem };
        s = stem.chars().take(120 - ext.chars().count()).collect::<String>().trim_end_matches(['.', ' ']).to_string() + ext;
    }
    s
}
/// Skraca nazwy, żeby cała ścieżka zmieściła się w limicie Windows (razem z .mctemp.chunk).
fn fit(folder: &str, parts: &[String]) -> String {
    let len = |s: &str| s.chars().count();
    let mut p: Vec<String> = parts.iter().map(|x| clean(x)).collect();
    let room = 235i64 - len(folder) as i64 - p.len() as i64;
    while p.iter().map(|x| len(x)).sum::<usize>() as i64 > room.max(12 * p.len() as i64) {
        let i = (0..p.len()).rev().max_by_key(|i| len(&p[*i])).unwrap_or(0);
        let (stem, ext) = if i == p.len() - 1 { split_ext(&p[i]) } else { (p[i].as_str(), "") };
        let n = len(stem);
        if n <= 8 { break }
        p[i] = stem.chars().take(n - (n / 10).max(1)).collect::<String>().trim_end_matches(['.', ' ']).to_string() + ext;
    }
    p.iter().fold(folder.to_string(), |a, b| join(&a, b))
}
/// Suma kontrolna mega liczona z gotowego pliku (kawałki 128 KB, 256 KB ... 1 MB).
pub fn file_mac(path: &str, size: u64, key: &[u8], nonce: &[u8; 8], alive: &dyn Fn() -> R<()>) -> R<[u8; 8]> {
    let c = cipher(key);
    let (mut total, mut pos, mut step) = ([0u8; 16], 0u64, 128u64 << 10);
    let mut f = Fs::open(path)?;
    let mut buf = vec![0u8; 1 << 20];
    while pos < size {
        let n = step.min(size - pos) as usize;
        f.read_exact(&mut buf[..n]).map_err(|_| E::Damaged("plik jest krótszy, niż powinien".into()))?;
        pos += n as u64;
        let mut m = [0u8; 16];
        m[..8].copy_from_slice(nonce);
        m[8..].copy_from_slice(nonce);
        for b in buf[..n].chunks(16) {
            for (x, y) in m.iter_mut().zip(b) { *x ^= y }
            c.encrypt_block(GenericArray::from_mut_slice(&mut m));
        }
        for i in 0..16 { total[i] ^= m[i] }
        c.encrypt_block(GenericArray::from_mut_slice(&mut total));
        step = (step + (128 << 10)).min(1 << 20);
        alive()?;
    }
    let mut out = [0; 8];
    for i in 0..4 { out[i] = total[i] ^ total[i + 4]; out[i + 4] = total[i + 8] ^ total[i + 12] }
    Ok(out)
}

// ------------------------------------------------------------------ zadania
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St { Wait, Run, Err, Done, Skip }
struct FileM { state: St, error: String, note: String, tries: usize, damaged: u32, retry: Option<Instant>, speed: f64, marks: VecDeque<(Instant, u64)> }
pub struct File { pub id: i64, rel: String, size: u64, key: Vec<u8>, node: String, path: String, done: AtomicU64, live: AtomicBool, cancel: AtomicBool, hold: AtomicBool, m: Mutex<FileM> }
impl File {
    fn new(id: i64, rel: String, size: u64, key: Vec<u8>, node: String, path: String, state: St) -> Arc<File> {
        Arc::new(File { id, rel, size, key, node, path, done: AtomicU64::new(if state == St::Done { size } else { 0 }), live: AtomicBool::new(false), cancel: AtomicBool::new(false), hold: AtomicBool::new(false),
            m: Mutex::new(FileM { state, error: String::new(), note: String::new(), tries: 0, damaged: 0, retry: None, speed: 0.0, marks: VecDeque::new() }) })
    }
    fn state(&self) -> St { lock(&self.m).state }
    fn set_note(&self, s: &str) { let mut m = lock(&self.m); if m.note != s { m.note = s.into() } }
}
struct JobM { files: Vec<Arc<File>>, ready: bool, state: String, error: String, dead: i64, busy: bool, ended: Option<Instant>, retry: Option<Instant>, tries: u32 }
pub struct Job { id: String, link: String, base: String, staging: String, sort: Vec<String>, series: String, ep: i64, number: Arc<AtomicI64>, only: HashSet<String>, m: Mutex<JobM>, lay: Mutex<Layout>,
    /// Zatrzymany sam ten link. group: linki dodane razem, out: gotowe pliki zapisane przez ten link, old: część z nich zapisała starsza wersja, która ich nie spisywała.
    held: AtomicBool, group: Mutex<String>, out: Mutex<Vec<(String, u64)>>, old: AtomicBool }
/// only: numery plików wybranych z linku; puste = wszystkie.
pub struct NewJob { pub only: HashSet<String>, pub sort: Vec<String>, pub folder: String, pub series: String, pub ep: i64, pub skip: Vec<i64>, pub names: (String, String), pub formats: HashSet<String>, pub start: i64 }
impl Job {
    fn new(id: String, link: String, base: String, n: NewJob) -> Job {
        let sort: Vec<String> = so::OPTIONS.iter().filter(|o| n.sort.iter().any(|x| x == *o)).map(|s| s.to_string()).collect();
        let staging = if sort.is_empty() && n.series.is_empty() { String::new() } else { join(&join(&base, so::STAGING), &id) };
        let on = |k: &str| sort.iter().any(|x| x == k);
        let mut skip = n.skip;
        skip.sort();
        skip.dedup();
        let lay = Layout { base: base.clone(), staging: staging.clone(), folders: on("folders"), folder: n.folder, split: on("split"), rename: on("rename"), clean: on("clean"), names: n.names, formats: n.formats, series: n.series.clone(), ep: n.ep, start: n.start, skip, ..Default::default() };
        Job { id, link, base, staging, sort, series: n.series, ep: n.ep, number: lay.number.clone(), only: n.only, lay: Mutex::new(lay), held: AtomicBool::new(false), group: Mutex::default(), out: Mutex::default(), old: AtomicBool::new(false),
            m: Mutex::new(JobM { files: vec![], ready: false, state: "run".into(), error: String::new(), dead: 0, busy: false, ended: None, retry: None, tries: 0 }) }
    }
    /// Osobny folder tego linku; pusty, gdy takiego nie ma.
    fn place(&self) -> String {
        let l = lock(&self.lay);
        let n = self.number.load(SeqCst);
        if !l.folders { String::new() } else if !l.folder.is_empty() { join(&self.base, &l.folder) } else if n > 0 { join(&self.base, &n.to_string()) } else { String::new() }
    }
    fn running(&self) -> bool { lock(&self.m).state == "run" }
    fn files(&self) -> Vec<Arc<File>> { lock(&self.m).files.clone() }
    fn pack(&self) -> J {
        let l = lock(&self.lay).clone();
        let m = lock(&self.m);
        let mut formats: Vec<_> = l.formats.iter().collect();
        formats.sort();
        let mut missing: Vec<_> = l.missing.iter().collect();
        missing.sort();
        let mut only: Vec<_> = self.only.iter().filter(|_| !m.ready).collect(); // potem wystarcza lista plików
        only.sort();
        let files: Vec<J> = m.files.iter().map(|f| json!([f.rel, f.size, b64_enc(&f.key), f.node, f.path, match f.state() { St::Done => "done", St::Skip => "skip", _ => "wait" }])).collect();
        json!({"id": self.id, "link": self.link, "base": self.base, "sort": self.sort, "folder": l.folder, "names": [l.names.0, l.names.1], "formats": formats, "series": self.series, "ep": self.ep, "skip": l.skip, "start": l.start, "only": only,
            "ready": m.ready, "number": self.number.load(SeqCst), "photos": l.photos, "videos": l.videos, "removed": l.removed, "dead": m.dead, "missing": missing, "files": files, "state": m.state, "error": m.error, "held": self.held(), "group": *lock(&self.group), "out": *lock(&self.out), "old": self.old.load(SeqCst)})
    }
    fn unpack(r: &J, id: &mut dyn FnMut() -> i64) -> Option<Job> {
        let s = |k: &str| r.get(k)?.as_str().map(String::from);
        let strs = |k: &str| jlist(r, k).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        let n = strs("names");
        let names = if n.len() == 2 { (n[0].clone(), n[1].clone()) } else { so::names_for("pl") };
        let j = Job::new(s("id")?, s("link")?, s("base")?, NewJob { only: strs("only").into_iter().collect(), sort: strs("sort"), folder: s("folder").filter(|f| so::folder_ok(f)).unwrap_or_default(), series: s("series")?, ep: ji(r, "ep"), skip: jnums(r, "skip"), names, formats: strs("formats").into_iter().collect(), start: ji(r, "start") });
        j.number.store(ji(r, "number"), SeqCst);
        {
            let mut l = lock(&j.lay);
            (l.photos, l.videos, l.removed) = (ji(r, "photos"), ji(r, "videos"), ji(r, "removed"));
            l.missing = strs("missing").into_iter().collect();
            let mut m = lock(&j.m);
            m.ready = jb(r, "ready");
            m.dead = ji(r, "dead");
            for f in jlist(r, "files") {
                let key = b64_dec(f[2].as_str()?).filter(|k| k.len() == 32)?;
                let state = match f[5].as_str()? { "done" => St::Done, "skip" => St::Skip, _ => St::Wait };
                m.files.push(File::new(id(), f[0].as_str()?.into(), f[1].as_u64()?, key, f[3].as_str()?.into(), f[4].as_str()?.into(), state));
            }
            if let Some(st) = s("state").filter(|x| x != "run") { (m.state, m.error, m.ended) = (st, js(r, "error").into(), Some(Instant::now())) }
            j.held.store(jb(r, "held"), SeqCst);
            *lock(&j.group) = js(r, "group").into();
            *lock(&j.out) = jlist(r, "out").iter().filter_map(|x| Some((x[0].as_str()?.into(), x[1].as_u64()?))).collect();
            j.old.store(jb(r, "old") || r.get("out").is_none() && (l.photos + l.videos > 0 || j.staging.is_empty() && m.files.iter().any(|f| f.state() == St::Done)), SeqCst);
        }
        Some(j)
    }
}

/// Stan jednego pobieranego pliku, wspólny dla jego połączeń.
struct Transfer { f: Arc<File>, job: Arc<Job>, key: [u8; 16], nonce: [u8; 8], mac: [u8; 8], part: String, side: String, segs: Mutex<Vec<Seg>>, urls: Mutex<HashMap<&'static str, (String, Instant)>>, fail: Mutex<Option<E>>, failed: AtomicBool, moved: Mutex<Instant> }
#[derive(Clone, Copy)]
struct Seg { id: u64, a: u64, end: u64, used: bool } // end = pierwszy bajt za kawałkiem
impl Transfer {
    fn new(f: Arc<File>, job: Arc<Job>) -> Transfer {
        let (key, nonce, mac) = split_key(&f.key);
        let part = format!("{}.mctemp", f.path);
        Transfer { side: format!("{part}.chunk"), part, key, nonce, mac, f, job, segs: Mutex::new(vec![]), urls: Default::default(), fail: Mutex::new(None), failed: AtomicBool::new(false), moved: Mutex::new(Instant::now()) }
    }
    fn load(&self) -> R<()> {
        let size = self.f.size;
        let old = load_json(std::path::Path::new(&self.side)).filter(|d| ji(d, "size") as u64 == size && js(d, "key") == hex(&self.f.key) && file_size(&self.part) == size && is_file(&self.part)).and_then(|d| {
            jlist(&d, "left").iter().enumerate().map(|(i, x)| { let (a, b) = (x[0].as_u64()?, x[1].as_u64()?); (a <= b && b < size).then_some(Seg { id: i as u64, a, end: b + 1, used: false }) }).collect::<Option<Vec<_>>>()
        });
        let segs = match old {
            Some(s) => s,
            None => {
                Fs::create(&self.part)?.set_len(size)?;
                (0..size.div_ceil(BLOCK)).map(|i| Seg { id: i, a: i * BLOCK, end: ((i + 1) * BLOCK).min(size), used: false }).collect()
            }
        };
        self.f.done.store(size - segs.iter().map(|s| s.end - s.a).sum::<u64>(), SeqCst);
        *lock(&self.segs) = segs;
        self.save();
        Ok(())
    }
    fn save(&self) {
        let left: Vec<J> = lock(&self.segs).iter().filter(|s| s.a < s.end).map(|s| json!([s.a, s.end - 1])).collect();
        let tmp = format!("{}.tmp", self.side);
        if std::fs::write(&tmp, json!({"size": self.f.size, "key": hex(&self.f.key), "left": left}).to_string()).is_ok() { let _ = std::fs::rename(&tmp, &self.side); }
    }
    /// Wolny kawałek; gdy ich brak, połowa największego, który ktoś jeszcze pobiera.
    fn take(&self) -> Option<u64> {
        let mut segs = lock(&self.segs);
        if let Some(s) = segs.iter_mut().find(|s| !s.used && s.a < s.end) { s.used = true; return Some(s.id) }
        let id = segs.iter().map(|s| s.id).max()? + 1;
        let big = segs.iter_mut().filter(|s| s.a < s.end).max_by_key(|s| s.end - s.a)?;
        if big.end - big.a <= 2 << 20 { return None }
        let mid = (big.a + big.end) / 2 / 16 * 16;
        let new = Seg { id, a: mid, end: big.end, used: true };
        big.end = mid;
        segs.push(new);
        Some(id)
    }
    fn seg(&self, id: u64) -> Seg { lock(&self.segs).iter().find(|s| s.id == id).copied().unwrap_or(Seg { id, a: 0, end: 0, used: false }) }
    fn free(&self, id: u64) { if let Some(s) = lock(&self.segs).iter_mut().find(|s| s.id == id) { s.used = false } }
    fn left(&self) -> u64 {
        let mut segs = lock(&self.segs);
        segs.retain(|s| s.a < s.end || s.used);
        segs.iter().map(|s| s.end.saturating_sub(s.a)).sum()
    }
    fn set_fail(&self, e: E) { let mut f = lock(&self.fail); if f.is_none() { *f = Some(e) } self.failed.store(true, SeqCst); }
}

// ------------------------------------------------------------------ silnik
#[derive(Default)]
struct S { jobs: Vec<Arc<Job>>, done: i64, photos: i64, videos: i64, mp4: i64, skip_total: i64, skip_dead: i64, skip_why: String, notices: VecDeque<J>, recent: VecDeque<J>, notice_seq: i64, recent_seq: i64,
    marks: VecDeque<(Instant, u64)>, speed: f64, quota: Option<Instant>, probe: Option<Instant>, proxies: Vec<Proxy>, banned: HashMap<String, Ban>, busy: HashMap<String, usize>, refill_at: Option<Instant>, proxy_text: String, proxy_at: Option<Instant> }
/// Przerwa dla jednego proxy: po limicie tyle, ile kazała mega, po błędach coraz dłuższa.
#[derive(Clone, Copy)]
struct Ban { until: Instant, at: Instant, fails: usize }
/// Szukanie nowych proxy, gdy z listy nie działa już żadne (proxy.rs).
pub struct Refill { pub start: Box<dyn Fn(&str) -> bool + Send + Sync>, pub on: Box<dyn Fn() -> bool + Send + Sync> }
enum Route { Direct, Via(Proxy), Wait, Full }
pub type EpisodeOf = fn(&str, &str) -> i64;
pub struct Engine { pub api: String, data: PathBuf, default_dir: String, episode_of: EpisodeOf, s: Mutex<S>, stopping: AtomicBool, resume: AtomicBool, held: AtomicBool, adding: Mutex<()>, looks: Mutex<VecDeque<Arc<Look>>>, dirty: AtomicBool, seq: AtomicI64, api_seq: AtomicU64, bytes: AtomicU64, progress: Mutex<Instant>,
    pace: Mutex<crate::pace::Pace>, born: Instant, pub limit: AtomicUsize, pub proxy_ok: AtomicBool, pub lang: RwLock<String>, pub slow: OnceLock<Box<dyn Fn(&str) -> String + Send + Sync>>, pub refill: OnceLock<Refill>, pub recap: OnceLock<Arc<crate::recap::Recap>> }
type Eng = Arc<Engine>;

impl Engine {
    pub fn new(api: &str, data: PathBuf, default_dir: String, episode_of: EpisodeOf) -> Eng {
        let e = Arc::new(Engine { api: api.into(), data, default_dir, episode_of, s: Default::default(), stopping: AtomicBool::new(false), resume: AtomicBool::new(true), held: AtomicBool::new(false), adding: Mutex::new(()), looks: Mutex::default(), dirty: AtomicBool::new(false),
            seq: AtomicI64::new((unix() * 1000.0) as i64 % 1_000_000_000), api_seq: AtomicU64::new(random() % (1 << 31)), bytes: AtomicU64::new(0), progress: Mutex::new(Instant::now()), pace: Default::default(), born: Instant::now(), limit: AtomicUsize::new(0), proxy_ok: AtomicBool::new(false), lang: RwLock::new("pl".into()), slow: OnceLock::new(), refill: OnceLock::new(), recap: OnceLock::new() });
        e.load_proxies(&[]);
        if let Some(J::Array(rows)) = load_json(&e.state_file()) {
            let jobs: Vec<_> = rows.iter().filter_map(|r| Job::unpack(r, &mut || e.id())).map(Arc::new).collect();
            lock(&e.s).jobs = jobs;
        }
        e
    }
    pub fn run(self: &Eng) {
        let e = self.clone();
        spawn(move || {
            let mut saved: Option<Instant> = None;
            while !e.stopping.load(SeqCst) {
                nap(0.3);
                e.step();
                if e.dirty.load(SeqCst) && saved.is_none_or(|t| t.elapsed().as_secs() >= 2) { saved = Some(Instant::now()); e.save() }
            }
        });
    }
    fn state_file(&self) -> PathBuf { self.data.join("mega_kolejka.json") }
    fn id(&self) -> i64 { self.seq.fetch_add(1, SeqCst) + 1 }
    fn jobs(&self) -> Vec<Arc<Job>> { lock(&self.s).jobs.clone() }
    fn running(&self) -> Vec<Arc<Job>> { self.jobs().into_iter().filter(|j| j.running()).collect() }
    pub fn save(&self) {
        self.dirty.store(false, SeqCst);
        let jobs = self.jobs();
        let open = open_groups(&jobs); // skończona część linku czeka na resztę: razem się ją usuwa i razem liczy
        let rows: Vec<J> = jobs.iter().filter(|j| j.running() || matches!(lock(&j.m).state.as_str(), "done" | "sorted") && open.contains(&*lock(&j.group))).map(|j| j.pack()).collect();
        if save(&self.state_file(), &J::Array(rows).to_string()).is_err() { self.dirty.store(true, SeqCst) }
    }
    fn touch(&self) { self.dirty.store(true, SeqCst) }
    pub fn note(&self, kind: &str, text: &str) {
        let mut s = lock(&self.s);
        s.notice_seq += 1;
        let n = json!({"seq": s.notice_seq, "kind": kind, "text": text});
        s.notices.push_back(n);
        if s.notices.len() > 40 { s.notices.pop_front(); }
    }
    fn moved(&self, path: &str) {
        let k = so::kind_of(path);
        if k == Kind::Other { return }
        let mut s = lock(&self.s);
        s.recent_seq += 1;
        let n = json!({"seq": s.recent_seq, "file": path, "kind": k.name()});
        s.recent.push_back(n);
        if s.recent.len() > 16 { s.recent.pop_front(); }
    }

    // ---- rozmowa z mega
    fn api_once(&self, proxy: Option<&Proxy>, payload: &J, params: &str, timeout: u64) -> R<J> {
        let url = format!("{}?id={}{params}", self.api, self.api_seq.fetch_add(1, SeqCst) + 1);
        let body = json!([payload]).to_string();
        let mut stamp = String::new();
        for _ in 0..2 {
            let mut h = vec![("Content-Type", "application/json")];
            if !stamp.is_empty() { h.push(("X-Hashcash", &stamp)) }
            let mut r = net::ask(proxy, "POST", &url, &h, Some(body.as_bytes()), Duration::from_secs(timeout))?;
            if r.status == 402 && stamp.is_empty() && !r.header("X-Hashcash").is_empty() {
                if let Some(s) = net::solve_hashcash(r.header("X-Hashcash"), &self.stopping) { stamp = s; continue }
            }
            if r.status != 200 { return Err(E::msg(format!("mega: HTTP {}", r.status))) }
            let j: J = serde_json::from_slice(&r.read_all(1 << 30)?).map_err(|_| E::msg("mega: niezrozumiała odpowiedź"))?;
            let j = match j { J::Array(mut a) if !a.is_empty() => a.swap_remove(0), j => j };
            if let Some(c) = j.as_i64().or_else(|| j.get("err")?.as_i64()) { return Err(E::Api(c)) }
            return if j.is_object() { Ok(j) } else { Err(E::msg("mega: niezrozumiała odpowiedź")) };
        }
        Err(E::msg("mega: brak odpowiedzi"))
    }
    /// Pytanie do mega; chwilowe kłopoty (serwer zajęty, brak sieci) ponawia z coraz dłuższą przerwą.
    fn api(&self, payload: J, params: &str, timeout: u64, alive: &dyn Fn() -> R<()>) -> R<J> {
        let mut n = 0;
        loop {
            alive()?;
            match self.api_once(None, &payload, params, timeout) {
                Ok(j) => return Ok(j),
                Err(e @ E::Stop) => return Err(e),
                Err(E::Api(c)) if !matches!(c, -1 | -3 | -4 | -6) => return Err(E::Api(c)),
                Err(e) if n >= 6 => return Err(e),
                Err(_) => {}
            }
            self.nap((1u32 << n).min(30) as f64 * (0.7 + 0.6 * chance()), alive)?;
            n += 1;
        }
    }
    fn nap(&self, s: f64, alive: &dyn Fn() -> R<()>) -> R<()> {
        let end = Instant::now() + secs(s);
        while Instant::now() < end {
            alive()?;
            if self.stopping.load(SeqCst) { return Err(E::Stop) }
            std::thread::sleep((end - Instant::now()).min(Duration::from_millis(250)));
        }
        Ok(())
    }
    /// Czy w ogóle jest internet: ktoś inny pobiera albo da się połączyć z mega.
    fn online(&self) -> bool {
        if lock(&self.progress).elapsed().as_secs() < 60 { return true }
        net::Url::parse(&self.api).is_some_and(|u| net::tcp(&u.host, u.port, Duration::from_secs(10)).is_ok())
    }

    // ---- link -> lista plików
    fn resolve(self: &Eng, job: &Arc<Job>) {
        let alive = || if self.stopping.load(SeqCst) || !job.running() { Err(E::Stop) } else { Ok(()) };
        let mut folder = false;
        let work = |folder: &mut bool| -> R<()> {
            let info = parse_link(&job.link).map_err(E::Msg)?;
            *folder = info.folder;
            let mut items = if info.folder { self.folder(&info, &alive)?.1 } else { vec![Item { node: String::new(), ..self.single(&info, &alive)? }] };
            if info.folder && !job.only.is_empty() {
                items.retain(|i| job.only.contains(&i.node));
                if items.is_empty() { return Err(E::Gone("wybranych plików nie ma już w tym folderze".into())) }
            }
            alive()?;
            let root = if job.staging.is_empty() { &job.base } else { &job.staging };
            std::fs::create_dir_all(root)?;
            let mut taken: HashSet<String> = self.running().iter().flat_map(|j| j.files()).filter(|f| f.state() != St::Skip).map(|f| path_key(&f.path)).collect();
            let mut files = vec![];
            {
                let mut l = lock(&job.lay);
                for Item { parts, size, key, node, .. } in items {
                    if job.series.is_empty() && so::unwanted(&l, parts.last().map_or("", |s| s)) { l.removed += 1; continue } // i tak do usunięcia: szkoda na to limitu transferu
                    let path = place(root, &parts, size, &taken);
                    taken.insert(path_key(&path));
                    files.push(File::new(self.id(), parts.iter().map(|p| clean(p)).collect::<Vec<_>>().join("/"), size, key, node, path, St::Wait));
                }
            }
            let mut m = lock(&job.m);
            if m.state != "run" { return Err(E::Stop) }
            (m.files, m.ready, m.error) = (files, true, String::new());
            drop(m);
            self.touch();
            Ok(())
        };
        // zły link i zły klucz kończą sprawę od razu; brak sieci albo dysku: link czeka, aż wróci
        let r = parse_link(&job.link).map_err(E::Gone).and_then(|_| work(&mut folder));
        match r {
            Ok(()) | Err(E::Stop) => {}
            Err(E::Gone(why)) => self.dead(job, &why),
            Err(E::Api(c)) => {
                let mut m = lock(&job.m);
                if matches!(c, -18 | -17 | -1 | -3 | -4 | -6) && m.tries < 20 {
                    m.tries += 1;
                    m.error = "mega chwilowo nie oddaje tego linku — spróbuję jeszcze raz".into();
                    m.retry = Some(Instant::now() + secs((30.0 * m.tries as f64).min(600.0)));
                } else { drop(m); self.dead(job, &api_text(c, folder)) }
            }
            Err(e) => {
                let mut m = lock(&job.m);
                m.tries += 1;
                m.error = format!("czekam: {}", e.text());
                m.retry = Some(Instant::now() + secs((10.0 * m.tries as f64).min(120.0)));
            }
        }
        lock(&job.m).busy = false;
    }
    fn single(&self, info: &Link, alive: &dyn Fn() -> R<()>) -> R<Item> {
        let key = b64_dec(&info.key).filter(|k| k.len() == 32).ok_or(E::Api(-14))?;
        let r = self.api(json!({"a": "g", "p": info.id}), "", 30, alive)?;
        if ji(&r, "e") != 0 { return Err(E::Api(ji(&r, "e"))) }
        let name = attr_name(js(&r, "at"), &split_key(&key).0).ok_or(E::Api(-14))?;
        Ok(Item { parts: vec![name], size: ji(&r, "s").max(0) as u64, key, node: info.id.clone(), fa: js(&r, "fa").into(), ts: 0 })
    }
    /// (nazwa folderu, pliki)
    fn folder(&self, info: &Link, alive: &dyn Fn() -> R<()>) -> R<(String, Vec<Item>)> {
        struct Node { name: String, key: Vec<u8>, parent: String, file: bool, size: u64, fa: String, ts: i64 }
        let r = self.api(json!({"a": "f", "c": 1, "r": 1, "ca": 1}), &format!("&n={}", info.id), 90, alive)?;
        let master = b64_dec(&info.key).filter(|k| k.len() == 16).ok_or(E::Api(-14))?;
        let (mut nodes, mut order) = (HashMap::new(), vec![]);
        for n in jlist(&r, "f") {
            let (t, k) = (n.get("t").and_then(J::as_i64).unwrap_or(-1), js(n, "k"));
            if !matches!(t, 0 | 1) || k.is_empty() { continue }
            for part in k.split('/') { // bywa kilka kluczy; pasuje ten, który odszyfruje nazwę
                let Some(raw) = b64_dec(part.rsplit(':').next().unwrap_or("")).filter(|r| matches!(r.len(), 16 | 32)) else { continue };
                let key = ecb_decrypt(&master, &raw);
                let name = if key.len() == 32 { attr_name(js(n, "a"), &split_key(&key).0) } else { attr_name(js(n, "a"), &key) };
                if let Some(name) = name.filter(|_| (key.len() == 32) == (t == 0)) {
                    let h = js(n, "h").to_string();
                    nodes.insert(h.clone(), Node { name, key, parent: js(n, "p").into(), file: t == 0, size: ji(n, "s").max(0) as u64, fa: js(n, "fa").into(), ts: ji(n, "ts") });
                    order.push(h);
                    break;
                }
            }
        }
        if jlist(&r, "f").is_empty() { return Err(E::Api(2)) }
        if nodes.is_empty() { return Err(E::Api(-14)) }
        let mut out = vec![];
        for h in order.iter().filter(|h| info.node.is_empty() || **h == info.node) {
            let n = &nodes[h];
            if !n.file { continue }
            let (mut chain, mut p, mut seen, mut ok) = (vec![], n.parent.clone(), HashSet::from([h.clone()]), info.sub.is_empty());
            while let Some(x) = nodes.get(&p) {
                if !seen.insert(p.clone()) { break }
                chain.push(x.name.clone());
                if p == info.sub { ok = true; break }
                p = x.parent.clone();
            }
            if !ok { continue }
            if !info.node.is_empty() { chain.clear() }
            chain.reverse();
            chain.push(n.name.clone());
            out.push(Item { parts: chain, size: n.size, key: n.key.clone(), node: h.clone(), fa: n.fa.clone(), ts: n.ts });
        }
        if out.is_empty() { return Err(E::Api(if info.node.is_empty() && info.sub.is_empty() { 2 } else { -9 })) }
        let top = nodes.get(&info.sub).or_else(|| order.iter().map(|h| &nodes[h]).find(|n| !n.file && !nodes.contains_key(&n.parent)));
        Ok((top.map_or(String::new(), |n| n.name.clone()), out))
    }
    fn dead(&self, job: &Job, why: &str) {
        {
            let mut m = lock(&job.m);
            if m.state != "run" { return }
            (m.state, m.error, m.ended) = ("dead".into(), why.into(), Some(Instant::now()));
        }
        if let Some(r) = self.recap.get() { r.fail(&job.id, job.link.split('#').next().unwrap_or("").trim_start_matches("https://"), why, "mega") }
        self.touch();
        if !job.staging.is_empty() { so::delete_tree(&job.staging); so::rmdir(dir_name(&job.staging)) }
    }

    // ---- główna pętla
    fn step(self: &Eng) {
        let now = Instant::now();
        let speed_of = |marks: &mut VecDeque<(Instant, u64)>, n: u64, old: f64| {
            marks.push_back((now, n));
            if marks.len() > 8 { marks.pop_front(); }
            let (t0, b0) = marks[0];
            let t = (now - t0).as_secs_f64();
            if t > 0.5 { n.saturating_sub(b0) as f64 / t } else { old }
        };
        let refresh = {
            let s = &mut *lock(&self.s);
            s.speed = speed_of(&mut s.marks, self.bytes.load(SeqCst), s.speed);
            let open = open_groups(&s.jobs);
            s.jobs.retain(|j| { let mine = open.contains(&*lock(&j.group)); let m = lock(&j.m); mine || m.state == "run" || m.ended.is_none_or(|t| (now - t).as_secs() < 900) });
            let r = self.proxy_ok.load(SeqCst) && s.proxy_text.contains('#') && s.proxy_at.is_none_or(|t| (now - t).as_secs() > 3600);
            if r { s.proxy_at = Some(now) }
            r
        };
        if refresh { let e = self.clone(); spawn(move || e.refresh_lists()) }
        let jobs = self.running();
        for f in jobs.iter().flat_map(|j| j.files()).filter(|f| f.live.load(SeqCst)) {
            let m = &mut *lock(&f.m);
            m.speed = speed_of(&mut m.marks, f.done.load(SeqCst), m.speed);
        }
        if jobs.iter().filter(|j| { let m = lock(&j.m); !m.ready && m.busy }).count() < 3 {
            for j in &jobs {
                let mut m = lock(&j.m);
                if !m.ready && !m.busy && !j.held() && m.state == "run" && m.retry.is_none_or(|t| now >= t) {
                    m.busy = true;
                    let (e, j) = (self.clone(), j.clone());
                    spawn(move || e.resolve(&j));
                    break;
                }
            }
        }
        if self.resume.load(SeqCst) {
            let list: Vec<(Arc<Job>, Arc<File>)> = jobs.iter().filter(|j| lock(&j.m).ready && !j.held()).flat_map(|j| j.files().into_iter().map(|f| (j.clone(), f))).collect();
            let live = || list.iter().filter(|x| x.1.live.load(SeqCst));
            let (own, limited) = (self.limit.load(SeqCst), lock(&self.s).quota.is_some());
            let (most, most_big) = if own > 0 { (own, own) } else {
                let mut p = lock(&self.pace);
                let waiting = list.iter().filter(|x| x.1.size > SMALL && !x.1.live.load(SeqCst) && x.1.state() == St::Wait).count();
                if limited { p.stop() } else { p.feed(self.born.elapsed().as_secs_f64(), live().filter(|x| x.1.size > SMALL).count(), waiting, self.bytes.load(SeqCst)) }
                (p.level() + EXTRA, p.level())
            };
            let (mut count, mut big) = (live().count(), live().filter(|x| x.1.size > SMALL).count());
            for (j, f) in &list {
                if count >= most { break }
                if f.live.load(SeqCst) || f.size > SMALL && big >= most_big { continue }
                {
                    let mut m = lock(&f.m);
                    if j.held() { continue }
                    if !(m.state == St::Wait || m.state == St::Err && m.retry.is_none_or(|t| now >= t)) { continue }
                    f.hold.store(false, SeqCst);
                    f.live.store(true, SeqCst);
                    m.state = St::Run;
                    m.error.clear();
                    m.note.clear();
                    m.marks.clear();
                }
                count += 1;
                big += (f.size > SMALL) as usize;
                let (e, j, f) = (self.clone(), j.clone(), f.clone());
                spawn(move || e.file(&j, &f));
            }
        } else { lock(&self.pace).stop() }
        for j in &jobs {
            let mut m = lock(&j.m);
            if m.state == "run" && m.ready && !m.busy && m.files.iter().all(|f| !f.live.load(SeqCst) && matches!(f.state(), St::Done | St::Skip)) {
                m.busy = true;
                let (e, j) = (self.clone(), j.clone());
                spawn(move || e.finish(&j));
            }
        }
    }
    fn finish(&self, job: &Arc<Job>) {
        let moved = |p: &str| { job.made(p); self.moved(p) };
        let r = if !job.series.is_empty() {
            let busy: Vec<i64> = self.running().iter().filter(|j| !Arc::ptr_eq(j, job) && j.ep != 0 && j.base == job.base && j.series.to_lowercase() == job.series.to_lowercase()).map(|j| j.ep).collect();
            so::finish_series(&mut lock(&job.lay), &self.episode_of, &busy, &moved)
        } else if !job.sort.is_empty() {
            let mut l = lock(&job.lay);
            let root = so::mega_root(&job.staging);
            let png = l.clean && l.formats.is_empty() && root != job.staging;
            let r = so::clear_link(&mut l, &job.staging, &root, png, false, &|b| self.numbers(b), &moved);
            so::rmdir(dir_name(&job.staging));
            r
        } else { Ok(()) };
        let mut m = lock(&job.m);
        if m.state == "run" {
            (m.state, m.error) = match r {
                Err(e) => ("err".into(), E::from(e).text()),
                Ok(()) if !m.files.is_empty() && m.dead > 0 && m.files.iter().all(|f| f.state() == St::Skip) => ("dead".into(), "pliki z tego linku są usunięte albo zablokowane na mega".into()),
                Ok(()) => (if job.staging.is_empty() { "done" } else { "sorted" }.into(), String::new()),
            };
        }
        if let Some(r) = self.recap.get() {
            r.removed(lock(&job.lay).removed);
            if m.state == "done" || m.state == "sorted" { r.link() }
            if m.state == "err" { r.fail(&job.id, m.files.first().map_or("", |f| f.rel.split('/').next().unwrap_or("")), &format!("sortowanie: {}", m.error), "mega") }
        }
        m.ended = Some(Instant::now());
        m.busy = false;
        self.touch();
    }
    /// Numery folderów nadane już innym linkom w tym samym miejscu (folder może jeszcze nie istnieć).
    fn numbers(&self, base: &str) -> Vec<i64> {
        let k = path_key(base);
        self.jobs().iter().filter(|j| path_key(&j.base) == k).map(|j| j.number.load(SeqCst)).filter(|n| *n > 0).collect()
    }

    // ---- jeden plik
    fn file(self: &Eng, job: &Arc<Job>, f: &Arc<File>) {
        let r = self.download(job, f).and_then(|fresh| {
            { let mut m = lock(&f.m); m.state = St::Done; m.error.clear() }
            f.done.store(f.size, SeqCst);
            let k = so::kind_of(&f.path);
            {
                let mut s = lock(&self.s);
                s.done += 1;
                match k { Kind::Photo => s.photos += 1, Kind::Video => s.videos += 1, _ => {} }
                s.mp4 += (ext_of(&f.path) == "mp4") as i64;
            }
            self.touch();
            if !job.sort.is_empty() && job.series.is_empty() {
                let new = so::sort_file(&mut lock(&job.lay), &f.path, false, &|b| self.numbers(b))?;
                if let Some(p) = new { job.made(&p); self.moved(&p) }
            } else if job.staging.is_empty() { if fresh { job.made(&f.path) } self.moved(&f.path) }
            Ok(())
        });
        match r {
            Ok(()) => if let Some(r) = self.recap.get() { r.file(so::kind_of(&f.path), f.size, "mega") },
            Err(E::Stop) => { let mut m = lock(&f.m); if m.state == St::Run { m.state = St::Wait } }
            Err(E::NoSpace) => {
                { let mut m = lock(&f.m); (m.state, m.error, m.retry) = (St::Err, "brak miejsca na dysku".into(), Some(Instant::now() + secs(30.0))) }
                let told = lock(&self.s).notices.iter().rev().take(3).any(|n| js(n, "text").starts_with("brak miejsca"));
                if !told { self.note("err", "brak miejsca na dysku — zwolnij trochę, a pobieranie ruszy samo") }
            }
            Err(E::Api(c)) => self.failed(job, f, &api_text(c, false), dead_code(c)),
            Err(E::Damaged(why)) => {
                let n = { let mut m = lock(&f.m); m.damaged += 1; m.damaged };
                self.failed(job, f, &format!("plik przyszedł uszkodzony ({why})"), n >= 2)
            }
            Err(e) => self.failed(job, f, &e.text(), false),
        }
        { let mut m = lock(&f.m); m.speed = 0.0; m.note.clear() }
        f.live.store(false, SeqCst);
    }
    fn failed(&self, job: &Job, f: &File, why: &str, last: bool) {
        {
            let mut m = lock(&f.m);
            m.tries += 1;
            m.error = why.into();
            if !last && m.tries < 6 {
                m.retry = Some(Instant::now() + secs([15.0, 30.0, 60.0, 120.0, 300.0][m.tries - 1]));
                m.state = St::Err;
                return;
            }
            m.state = St::Skip;
        }
        let dead = (why == api_text(-9, false)) as i64;
        for p in ["mctemp", "mctemp.chunk"] { let _ = std::fs::remove_file(format!("{}.{p}", f.path)); }
        if let Some(r) = self.recap.get() { r.fail(&f.path, base_name(&f.path), why, "mega") }
        lock(&job.lay).missing.insert(f.path.clone());
        lock(&job.m).dead += dead;
        let mut s = lock(&self.s);
        s.skip_total += 1;
        s.skip_dead += dead;
        s.skip_why = why.into();
        self.touch();
    }
    fn alive(&self, f: &File) -> R<()> { if self.stopping.load(SeqCst) || f.cancel.load(SeqCst) || f.hold.load(SeqCst) { Err(E::Stop) } else { Ok(()) } }

    /// false: taki plik już tu leżał i nic nie pobrałem.
    fn download(self: &Eng, job: &Arc<Job>, f: &Arc<File>) -> R<bool> {
        self.alive(f)?;
        std::fs::create_dir_all(dir_name(&f.path))?;
        if is_file(&f.path) && file_size(&f.path) == f.size { return Ok(false) } // już tu jest (np. pobrany tuż przed zamknięciem programu)
        let t = Arc::new(Transfer::new(f.clone(), job.clone()));
        let have = file_size(&t.part);
        if free_space(dir_name(&f.path)).is_some_and(|free| free < f.size.saturating_sub(have) + (50 << 20)) { return Err(E::NoSpace) }
        t.load()?;
        if f.size > 0 {
            let n = t.left().div_ceil(BLOCK).clamp(1, SLOTS);
            let workers: Vec<_> = (0..n).map(|_| { let (e, t) = (self.clone(), t.clone()); std::thread::spawn(move || e.worker(&t)) }).collect();
            let mut saved = Instant::now();
            while workers.iter().any(|w| !w.is_finished()) {
                nap(0.05);
                if saved.elapsed().as_secs() >= 2 { saved = Instant::now(); t.save() }
                if !self.resume.load(SeqCst) || lock(&self.s).quota.is_some_and(|q| q > Instant::now()) { *lock(&t.moved) = Instant::now() }
                let stuck = lock(&t.moved).elapsed().as_secs_f64() > STALL;
                if stuck && !t.failed.load(SeqCst) {
                    if self.online() { t.set_fail(E::msg(format!("brak postępu od {} minut", STALL as i64 / 60))) } else { *lock(&t.moved) = Instant::now(); f.set_note("brak internetu") }
                }
            }
            t.save();
            self.alive(f)?;
            if let Some(e) = lock(&t.fail).take() { return Err(e) }
            if t.left() > 0 { return Err(E::msg("połączenia się skończyły, a pliku brakuje kawałka")) }
        }
        f.set_note("sprawdzam plik");
        if file_mac(&t.part, f.size, &t.key, &t.nonce, &|| self.alive(f))? != t.mac {
            so::remove(&t.part)?;
            so::remove(&t.side)?;
            f.done.store(0, SeqCst);
            return Err(E::Damaged("suma kontrolna się nie zgadza".into()));
        }
        so::move_file(&t.part, &f.path)?;
        let _ = std::fs::remove_file(&t.side);
        Ok(true)
    }
    fn worker(&self, t: &Transfer) {
        let (f, mut seg, mut shy, mut n) = (&t.f, None::<u64>, HashSet::new(), 0u32);
        let mut work = || -> R<()> {
            let alive = || self.alive(f);
            while !t.failed.load(SeqCst) {
                alive()?;
                if !self.resume.load(SeqCst) { nap(0.1); continue }
                if seg.is_none_or(|id| { let s = t.seg(id); s.a >= s.end }) {
                    if let Some(id) = seg.take() { t.free(id) }
                    seg = t.take();
                }
                let Some(id) = seg else { return Ok(()) };
                let proxy = match self.route(t, &mut shy) {
                    Route::Wait => { self.nap(2.0, &alive)?; continue } // limit bez proxy: czekam
                    Route::Full => { self.nap(0.5, &alive)?; continue } // każde proxy ma już dość połączeń
                    Route::Direct => None,
                    Route::Via(p) => Some(p),
                };
                let before = t.seg(id).a;
                let r = self.url(t, proxy.as_ref()).and_then(|u| self.fetch(t, id, proxy.as_ref(), u).map_err(|e| (e, proxy.is_some())));
                let went = t.seg(id).a > before;
                if let Some(p) = &proxy { self.release(p, went) }
                // through: zawiniło proxy, a nie mega ani nasza sieć
                let (e, through) = match r {
                    Ok(()) => { if went { n = 0; shy.clear() } continue }
                    Err(e) => e,
                };
                match e {
                    E::Stop | E::NoSpace => return Err(e),
                    E::Api(-17) => { self.quota(proxy.as_ref().filter(|_| through), 0); continue }
                    E::Http(0) => continue, // adres pliku wygasł, następny będzie świeży
                    E::Api(c) => if dead_code(c) || n >= 6 { return Err(E::Api(c)) },
                    E::Damaged(_) => return Err(e),
                    E::Io(x) if matches!(x.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound) && x.raw_os_error().is_some_and(|c| c < 1000) => return Err(E::Io(x)), // dysk, nie sieć
                    e => if let Some(p) = proxy.as_ref().filter(|_| through) {
                        shy.insert(p.id());
                        if !went { self.strike(p, &e) }
                        continue;
                    }
                }
                n += 1;
                self.nap((1u32 << n.min(5)).min(30) as f64 * (0.5 + chance() / 2.0), &alive)?;
            }
            Ok(())
        };
        let r = work();
        if let Err(e) = r { if !matches!(e, E::Stop) { t.set_fail(e) } }
        if let Some(id) = seg { t.free(id) }
    }
    /// Adres pliku. Prosto idzie szyfrowanym połączeniem; przez proxy zwykłym (treść i tak jest zaszyfrowana).
    /// Przy błędzie true znaczy, że zawiniło proxy.
    fn url(&self, t: &Transfer, proxy: Option<&Proxy>) -> Result<(&'static str, String, Instant), (E, bool)> {
        let kind = if proxy.is_some() { "http" } else { "https" };
        let mut urls = lock(&t.urls);
        if let Some((u, at)) = urls.get(kind) { return Ok((kind, u.clone(), *at)) }
        let g = match self.address(t, proxy.is_some(), None) {
            // po limicie mega potrafi nie dać nawet adresu: wtedy pytam o niego przez proxy
            Err(E::Api(-17)) if proxy.is_some() => { drop(urls); if lock(&self.s).quota.is_none_or(|q| q <= Instant::now()) { self.quota(None, 0) } let g = self.address(t, true, proxy).map_err(|e| (e, true))?; urls = lock(&t.urls); g }
            r => r.map_err(|e| (e, false))?,
        };
        let at = Instant::now();
        urls.insert(kind, (g.clone(), at));
        Ok((kind, g, at))
    }
    fn address(&self, t: &Transfer, plain: bool, via: Option<&Proxy>) -> R<String> {
        let mut q = json!({"a": "g", "g": 1});
        if !plain { q["ssl"] = json!(2) }
        let info = parse_link(&t.job.link).map_err(E::Msg)?;
        let params = if info.folder { q["n"] = json!(t.f.node); format!("&n={}", info.id) } else { q["p"] = json!(info.id); String::new() };
        let r = if via.is_some() { self.api_once(via, &q, &params, 12)? } else { self.api(q, &params, 30, &|| self.alive(&t.f))? };
        if ji(&r, "e") != 0 { return Err(E::Api(ji(&r, "e"))) }
        let g = js(&r, "g");
        if !g.starts_with("http") { return Err(E::Api(-18)) }
        if r.get("s").is_some() && ji(&r, "s") as u64 != t.f.size { return Err(E::Damaged("mega ma teraz inną wersję tego pliku".into())) }
        Ok(g.into())
    }
    fn fetch(&self, t: &Transfer, id: u64, proxy: Option<&Proxy>, (kind, base, at): (&'static str, String, Instant)) -> R<()> {
        let f = &t.f;
        let s = t.seg(id);
        let (pos, end, timeout) = (s.a, s.end, if proxy.is_none() { 20 } else { 10 });
        let mut r = net::ask(proxy, "GET", &format!("{base}/{pos}-{}", end - 1), &[], None, Duration::from_secs(timeout))?;
        if r.status == 509 { self.quota(proxy, r.header("X-MEGA-Time-Left").parse().unwrap_or(0)); return Ok(()) }
        if matches!(r.status, 403 | 404) && (proxy.is_none() || at.elapsed().as_secs() > 60) { // adres wygasł: biorę nowy. Świeżego odmawia samo proxy
            let mut u = lock(&t.urls);
            if u.get(kind).is_some_and(|x| x.0 == base) { u.remove(kind); }
            if proxy.is_some() { return Err(E::Http(0)) }
        }
        if !matches!(r.status, 200 | 206) { return Err(E::msg(format!("mega: HTTP {}", r.status))) }
        if r.header("Content-Length").parse::<u64>().is_ok_and(|n| n != end - pos) || r.header("Content-Type").to_lowercase().contains("text/html") {
            return Err(if proxy.is_some() { E::Fail("to nie jest treść pliku".into(), false) } else { E::msg("mega: nie ta odpowiedź") });
        }
        if proxy.is_none() { self.quota_over() }
        r.timeout(Duration::from_secs(if proxy.is_none() { timeout * 2 } else { timeout }));
        let mut iv = [0u8; 16];
        iv[..8].copy_from_slice(&t.nonce);
        let mut dec = ctr::Ctr128BE::<Aes128>::new(GenericArray::from_slice(&t.key), GenericArray::from_slice(&iv));
        dec.seek(pos);
        let mut out = std::fs::OpenOptions::new().write(true).open(&t.part)?;
        out.seek(SeekFrom::Start(pos))?;
        let mut buf = vec![0u8; 65536];
        loop {
            self.alive(f)?;
            if t.failed.load(SeqCst) || !self.resume.load(SeqCst) { return Ok(()) }
            let n = r.read(&mut buf)?;
            if n == 0 { let s = t.seg(id); return if s.a < s.end { Err(E::msg("połączenie urwane w połowie")) } else { Ok(()) } }
            dec.apply_keystream(&mut buf[..n]);
            let s = t.seg(id); // koniec mógł się cofnąć, gdy inny wątek wziął połowę
            let n = (n as u64).min(s.end.saturating_sub(s.a)) as usize;
            out.write_all(&buf[..n])?;
            let (new, over) = {
                let mut segs = lock(&t.segs);
                let Some(s) = segs.iter_mut().find(|s| s.id == id) else { return Ok(()) };
                let new = (n as u64).min(s.end.saturating_sub(s.a));
                s.a += new;
                (new, s.a >= s.end)
            };
            f.done.fetch_add(new, SeqCst);
            self.bytes.fetch_add(new, SeqCst);
            *lock(&t.moved) = Instant::now();
            *lock(&self.progress) = Instant::now();
            f.set_note("");
            if over { return Ok(()) }
        }
    }

    // ---- limit transferu i proxy
    fn quota(&self, proxy: Option<&Proxy>, left: i64) {
        let left = if left > 0 { left } else { 3600 }.clamp(60, 6 * 3600);
        let until = Instant::now() + Duration::from_secs(left as u64);
        let mut s = lock(&self.s);
        if let Some(p) = proxy { s.banned.insert(p.id(), Ban { until: until.min(Instant::now() + Duration::from_secs(3600)), at: Instant::now(), fails: 0 }); return } // limit ma ten adres proxy, nie my
        let fresh = s.quota.is_none_or(|q| Instant::now() >= q);
        (s.quota, s.probe) = (Some(until), Some(Instant::now()));
        let pool = self.proxy_ok.load(SeqCst) && !s.proxies.is_empty();
        drop(s);
        if fresh { self.note("info", &format!("limit transferu mega wyczerpany — {}", if pool { "pobieram dalej przez SmartProxy".into() } else { format!("wznowię sam, gdy minie (ok. {} min)", left / 60) })) }
    }
    fn quota_over(&self) { if lock(&self.s).quota.take().is_some() { self.note("info", "limit transferu mega minął — pobieram zwykłym połączeniem") } }
    /// Koniec jednego połączenia przez proxy; went: coś przez nie przyszło, więc działa.
    fn release(&self, p: &Proxy, went: bool) {
        let mut s = lock(&self.s);
        if let Some(n) = s.busy.get_mut(&p.id()) { *n = n.saturating_sub(1) }
        if went && s.banned.get(&p.id()).is_some_and(|b| b.fails > 0) { s.banned.remove(&p.id()); }
    }
    /// Nieudane połączenie: krótka przerwa, a przy kolejnych coraz dłuższa. Jedna wpadka nie skreśla proxy.
    fn strike(&self, p: &Proxy, e: &E) {
        let mut s = lock(&self.s);
        let now = Instant::now();
        let old = s.banned.get(&p.id()).copied().unwrap_or(Ban { until: now, at: now, fails: 0 });
        if old.until > now { return } // równoległe połączenia zgłaszają tę samą awarię
        let fails = old.fails + 1;
        // „*ip:port” z list to dowolny SOCKS: gdy piątka nie pasuje, próbuję od razu czwórki
        let other = p.kind.starts_with("socks") && p.user.is_empty() && matches!(e, E::Fail(_, false));
        s.banned.insert(p.id(), Ban { until: now + secs(if other && fails == 1 { 0.5 } else { [15.0, 45.0, 180.0, 600.0][fails.min(4) - 1] }), at: now, fails });
        if other {
            let new = if p.kind == "socks5" { "socks4" } else { "socks5" };
            for x in s.proxies.iter_mut().filter(|x| x.id() == p.id()) { x.kind = new.into() }
        }
    }
    /// Świeżo sprawdzone proxy wchodzi do gry od razu, bez czekania na koniec testu.
    pub fn add_proxy(&self, p: &Proxy) {
        let mut s = lock(&self.s);
        s.banned.remove(&p.id());
        s.proxies.retain(|x| x.id() != p.id());
        s.proxies.push(p.clone());
    }
    fn route(&self, t: &Transfer, shy: &mut HashSet<String>) -> Route {
        let f = &t.f;
        let now = Instant::now();
        let mut s = lock(&self.s);
        let Some(until) = s.quota.filter(|q| now < *q) else { return Route::Direct };
        let pool = if self.proxy_ok.load(SeqCst) { s.proxies.clone() } else { vec![] };
        let mut good: Vec<&Proxy> = pool.iter().filter(|p| s.banned.get(&p.id()).is_none_or(|b| b.until <= now)).collect();
        // co jakiś czas jedno połączenie sprawdza, czy limit już minął (np. po zmianie IP)
        if s.probe.is_none_or(|p| (now - p).as_secs() > if good.is_empty() { 60 } else { 300 }) { s.probe = Some(now); return Route::Direct }
        if good.is_empty() {
            // cała lista odpadła: szukam nowych, najwyżej co 10 minut
            let find = self.proxy_ok.load(SeqCst) && s.refill_at.is_none_or(|t| (now - t).as_secs() > 600);
            if find { s.refill_at = Some(now) }
            // zostały tylko takie z błędami: czekanie nic nie da, więc próbuję ich dalej, byle nie w kółko
            good = pool.iter().filter(|p| s.banned.get(&p.id()).is_some_and(|b| b.fails > 0 && (now - b.at).as_secs() >= 8)).collect();
            let back = pool.iter().filter_map(|p| s.banned.get(&p.id())).map(|b| b.until).min().map_or(until, |b| b.min(until));
            if !good.is_empty() { for p in &good { if let Some(b) = s.banned.get_mut(&p.id()) { b.until = now } } }
            drop(s);
            let r = self.refill.get().filter(|_| self.proxy_ok.load(SeqCst));
            if find && r.is_some_and(|r| (r.start)(&t.job.link)) { self.note("info", "SmartProxy: żadne proxy z listy teraz nie działa — szukam nowych") }
            if !good.is_empty() { return Route::Full }
            f.set_note(&if r.is_some_and(|r| (r.on)()) { "szukam działających proxy".into() } else { format!("limit mega, wznowię za ok. {} min", ((back - now).as_secs() / 60).max(1)) });
            return Route::Wait;
        }
        if good.iter().all(|p| shy.contains(&p.id())) { shy.clear() }
        // najmniej zajęte; przy remisie losowo
        let load = |p: &Proxy| s.busy.get(&p.id()).copied().unwrap_or(0);
        let Some(p) = good.iter().filter(|p| !shy.contains(&p.id())).min_by_key(|p| (load(p), random())).map(|p| (*p).clone()).filter(|p| load(p) < PER_PROXY) else { return Route::Full };
        *s.busy.entry(p.id()).or_default() += 1;
        drop(s);
        f.set_note("przez SmartProxy");
        Route::Via(p)
    }
    fn proxy_file(&self) -> PathBuf { self.data.join("smartproxy.txt") }
    fn load_proxies(&self, extra: &[String]) {
        let text = std::fs::read_to_string(self.proxy_file()).unwrap_or_default();
        let mut seen = HashSet::new();
        let list = text.lines().chain(extra.iter().map(|s| s.as_str())).filter_map(|l| net::parse_proxy(l, "http")).filter(|p| seen.insert(p.id())).collect();
        let mut s = lock(&self.s);
        (s.proxies, s.proxy_text) = (list, text);
    }
    /// Linie "#http..." to adresy list proxy; odświeżam je co godzinę.
    fn refresh_lists(&self) {
        let text = lock(&self.s).proxy_text.clone();
        let mut extra = vec![];
        for l in text.lines().filter(|l| hit(r"^#\s*https?://", l)) {
            if let Ok((_, mut r)) = net::open(l.trim_start_matches(['#', ' ']).trim(), &[], None, 20.0) { if let Ok(b) = r.read_all(5_000_000) { extra.extend(String::from_utf8_lossy(&b).lines().map(String::from)) } }
        }
        self.load_proxies(&extra);
    }
    pub fn set_proxies(&self, text: &str) -> J {
        let mut seen = HashSet::new();
        let good: Vec<&str> = text.lines().map(str::trim).filter(|l| net::parse_proxy(l, "").is_some() && seen.insert(*l)).collect();
        if good.is_empty() { return json!({"ok": false, "error": "brak poprawnych proxy — lista SmartProxy zostaje bez zmian"}) }
        let old = lock(&self.s).proxy_text.clone();
        let all: Vec<&str> = old.lines().map(str::trim).filter(|l| l.starts_with('#')).chain(good).collect();
        if let Err(e) = std::fs::write(self.proxy_file(), all.join("\n")) { return json!({"ok": false, "error": io_text(&e)}) }
        { let mut s = lock(&self.s); s.banned.clear(); s.proxy_at = None }
        self.load_proxies(&[]);
        let mut r = self.proxy_state();
        r["previous"] = json!(old);
        r
    }
    /// Proxy, przez które idzie teraz pobieranie, w zapisie zrozumiałym dla testera.
    pub fn proxy_lines(&self) -> String { lock(&self.s).proxies.iter().map(Proxy::as_line).collect::<Vec<_>>().join("\n") }
    fn proxy_state(&self) -> J { json!({"ok": true, "enabled": self.proxy_ok.load(SeqCst), "count": lock(&self.s).proxies.len()}) }

    // ---- polecenia z panelu
    pub fn request(&self, path: &str, method: &str, body: &str) -> J {
        let q = net::query(path);
        let g = |k: &str| q.get(k).map_or("", |s| s.trim());
        match path.split('?').next().unwrap_or("").trim_matches('/') {
            "ping" => json!({"ok": true, "app": "MegaBypass", "ready": true, "visible": false, "defaultPath": self.default_dir}),
            "add" => self.add(&q, body),
            "control" => { match g("do") { "pause" => self.resume.store(false, SeqCst), "resume" => self.go_on(), _ => {} } json!({"ok": true}) }
            "downloads" => self.downloads(),
            "smartproxy" => if method == "POST" { self.set_proxies(body) } else { self.proxy_state() },
            p @ ("sortscan" | "sortrun") => {
                let busy: Vec<String> = self.running().iter().map(|j| j.staging.clone()).filter(|s| !s.is_empty()).collect();
                let names = so::names_for(&self.lang.read().unwrap());
                so::manual_sort(g("dir"), p == "sortrun", &busy, &|b| self.numbers(b), names, so::formats_of(g("del"))).unwrap_or_else(|e| json!({"ok": false, "error": e.text()}))
            }
            "rename" => self.rename(g("path"), g("name")),
            "peek" => self.peek(body),
            "peekpics" => { let mut l = body.lines(); let link = l.next().unwrap_or(""); self.peek_pics(link, &l.map(String::from).collect::<Vec<_>>()) }
            "hold" => self.hold_link(body, g("on") == "1"),
            "drop" => self.drop_link(body),
            "reset" => self.reset(),
            _ => json!({"ok": false, "error": "not found"}),
        }
    }
    /// Nowa nazwa folderu z pobranym linkiem.
    fn rename(&self, path: &str, name: &str) -> J {
        let k = path_key(path);
        let _one = lock(&self.adding);
        let here = |j: &Arc<Job>| path_key(&j.place()) == k;
        if self.jobs().iter().any(|j| path_key(&j.base) == k || j.running() && here(j)) { return json!({"ok": false, "error": "w tym folderze program jeszcze coś zapisuje"}) }
        match so::rename_folder(path, name) {
            Ok(place) => {
                if !name.is_empty() { for j in self.jobs().iter().filter(|j| here(j)) { lock(&j.lay).folder = name.into() } }
                json!({"ok": true, "place": place})
            }
            Err(e) => json!({"ok": false, "error": e}),
        }
    }
    /// Czy coś się teraz pobiera (wstrzymane się nie liczy: po ponownym starcie zostaje wstrzymane).
    pub fn empty(&self) -> bool { self.running().iter().all(|j| j.held()) }
    pub fn busy(&self) -> bool { self.resume.load(SeqCst) && !self.empty() }
    fn add(&self, q: &HashMap<String, String>, body: &str) -> J {
        let bad = |s: String| json!({"ok": false, "error": s});
        let g = |k: &str| q.get(k).map_or("", |s| s.trim());
        let mut seen = HashSet::new();
        let links: Vec<String> = all(r#"(?i)(?:https?://)?mega(?:\.co)?\.nz/(?:(?:embed/?)?(?:#F?!|file/|folder/)|embed/)[^\s"'<>]+"#, body).into_iter().map(|m| m[0].clone()).filter(|l| seen.insert(link_id(l))).collect();
        if links.is_empty() { return bad("brak linków mega".into()) }
        let base = if g("path").is_empty() { self.default_dir.clone() } else { g("path").into() };
        let series = g("anime");
        if hit(r#"[<>:"/\\|?*\x00-\x1f]"#, series) { return bad("niedozwolone znaki w nazwie serii".into()) }
        if !is_abs(&base) { return bad(format!("folder musi być pełną ścieżką: {base}")) }
        if let Err(e) = std::fs::create_dir_all(&base) { return bad(format!("nie mogę utworzyć folderu {base} ({})", io_text(&e))) }
        let ints = |k: &str| all(r"\d{1,6}", g(k)).iter().filter_map(|m| m[0].parse().ok()).collect::<Vec<i64>>();
        let (eps, skip) = (ints("ep"), ints("skip"));
        let folder = if series.is_empty() { g("name") } else { "" };
        if !so::folder_ok(folder) { return bad("niedozwolone znaki w nazwie folderu".into()) }
        let mut sort: Vec<String> = if series.is_empty() { g("sort").split(',').filter(|o| so::OPTIONS.contains(o)).map(String::from).collect() } else { vec![] };
        if sort.len() == so::OPTIONS.len() { let _ = so::migrate_old(&base, &|b| self.numbers(b)); }
        if !folder.is_empty() && !sort.iter().any(|o| o == "folders") { sort.push("folders".into()) } // nazwany folder zawsze jest osobny
        let t = local_time();
        let (mut ids, mut again, group) = (vec![], 0, format!("g{}", self.id()));
        let _one = lock(&self.adding);
        for (i, link) in links.iter().enumerate() {
            if let Some(id) = self.same(link) { ids.push(id); again += 1; continue } // ten sam link już się pobiera
            let id = format!("{:04}{:02}{:02}-{:02}{:02}{:02}-{}", t[0], t[1], t[2], t[3], t[4], t[5], self.id());
            let n = NewJob { only: g("only").split(',').filter(|x| !x.is_empty()).map(String::from).collect(), sort: sort.clone(), folder: folder.into(), series: series.into(), ep: eps.get(i).copied().unwrap_or(0), skip: skip.clone(), names: so::names_for(&self.lang.read().unwrap()), formats: so::formats_of(g("del")), start: ints("start").first().copied().unwrap_or(0) };
            let job = Job::new(id.clone(), link.clone(), norm(&base), n);
            if links.len() > 1 { *lock(&job.group) = group.clone() }
            lock(&self.s).jobs.push(Arc::new(job));
            ids.push(id);
        }
        self.save();
        self.go_on();
        json!({"ok": true, "added": links.len() - again, "again": again, "jobs": ids})
    }
    /// Zadanie, które już pobiera ten link (także zapisany inaczej).
    fn same(&self, link: &str) -> Option<String> { let k = link_id(link); self.running().iter().find(|j| link_id(&j.link) == k).map(|j| j.id.clone()) }
    pub fn same_jobs(&self, links: &J) -> J { links.as_array().into_iter().flatten().map(|l| json!(l.as_str().and_then(|l| self.same(l)).unwrap_or_default())).collect() }
    fn go_on(&self) { if !self.held.load(SeqCst) { self.resume.store(true, SeqCst) } }
    pub fn paused(&self) -> bool { !self.resume.load(SeqCst) }
    pub fn pause(&self) { self.resume.store(false, SeqCst) }
    /// Przed aktualizacją: wszystkie połączenia stają, a postęp trafia na dysk. Nowe linki czekają w kolejce.
    pub fn hold(&self) {
        self.held.store(true, SeqCst);
        self.pause();
        nap(0.3);
        self.save(); // resztę domyka close(), gdy program się zamyka
    }
    pub fn unhold(&self, paused: bool) { self.held.store(false, SeqCst); if !paused { self.go_on() } }
    /// Co się teraz naprawdę pobiera, dla slow.rs.
    pub fn active(&self) -> Vec<Live> {
        if !self.resume.load(SeqCst) { return vec![] }
        let proxy = self.proxy_ok.load(SeqCst) && lock(&self.s).quota.is_some();
        self.running().iter().flat_map(|j| j.files()).filter(|f| f.live.load(SeqCst)).filter(|f| { let m = lock(&f.m); m.note.is_empty() && m.state != St::Err })
            .map(|f| Live { id: f.id.to_string(), group: "mega".into(), done: f.done.load(SeqCst), proxy }).collect()
    }
    fn downloads(&self) -> J {
        let paused = !self.resume.load(SeqCst);
        let jobs = self.jobs();
        let files: Vec<Arc<File>> = jobs.iter().filter(|j| j.running() && !j.held()).flat_map(|j| j.files()).collect();
        let owner: HashMap<_, _> = jobs.iter().filter(|j| j.running()).flat_map(|j| j.files().into_iter().map(|f| (f.id, j.id.clone()))).collect();
        let (mut items, mut wait, mut left, mut errors, mut live) = (vec![], 0, 0u64, 0, 0);
        let limited = lock(&self.s).quota.is_some();
        let (mut more, mut photos, mut videos, mut part) = (0, 0, 0, 0u64); // ile plików zostało
        for f in &files {
            let m = lock(&f.m);
            let on = f.live.load(SeqCst);
            wait += (m.state == St::Wait && !on) as i64;
            errors += (m.state == St::Err) as i64;
            if !matches!(m.state, St::Done | St::Skip) {
                left += f.size.saturating_sub(f.done.load(SeqCst));
                part += f.done.load(SeqCst);
                more += 1;
                match so::kind_of(&f.path) { Kind::Photo => photos += 1, Kind::Video => videos += 1, _ => {} }
            }
            if !on && m.state != St::Err { continue }
            live += 1;
            if items.len() < 12 {
                items.push(json!({"id": f.id, "job": owner.get(&f.id), "name": base_name(&f.path), "size": f.size, "done": f.done.load(SeqCst), "state": if m.state == St::Err { "err" } else if paused { "pause" } else { "run" }, "status": m.note,
                    "speed": if m.note.is_empty() { fmt(m.speed, "/s") } else { m.note.clone() }, "path": dir_name(&f.path), "file": format!("{}.mctemp", f.path), "error": m.error, "slow": self.slow.get().map_or(String::new(), |s| s(&f.id.to_string()))}));
            }
        }
        let list: Vec<J> = jobs.iter().map(|j| {
            let place = j.place();
            let l = lock(&j.lay).clone();
            let m = lock(&j.m);
            let (mut got, mut all, mut have, mut size, mut bps) = ([0; 3], [0; 3], 0, 0, 0.0); // zdjęcia, filmy, reszta
            for f in &m.files {
                let fm = lock(&f.m);
                if fm.state == St::Skip { continue }
                let k = match so::kind_of(&f.path) { Kind::Photo => 0, Kind::Video => 1, _ => 2 };
                all[k] += 1;
                got[k] += (fm.state == St::Done) as i64;
                size += f.size;
                have += if fm.state == St::Done { f.size } else { f.done.load(SeqCst) };
                if f.live.load(SeqCst) && !paused { bps += fm.speed }
            }
            let sum = |k: [i64; 3], b: u64| json!({"photos": k[0], "videos": k[1], "other": k[2], "bytes": b});
            json!({"id": j.id, "got": sum(got, have), "all": sum(all, size), "bps": bps.round(), "place": place, "state": m.state, "held": j.held(), "number": j.number.load(SeqCst), "folder": l.folder, "photos": l.photos, "videos": l.videos, "removed": l.removed, "series": if j.series.is_empty() { J::Null } else { json!(j.series) }, "from": l.first, "to": l.last, "error": m.error,
                "name": m.files.first().map_or("", |f| f.rel.split('/').next().unwrap_or(""))})
        }).collect();
        let preparing = jobs.iter().filter(|j| { let m = lock(&j.m); m.state == "run" && !m.ready && !j.held() }).count();
        let s = lock(&self.s);
        let speed = if paused || live == 0 { 0.0 } else { s.speed };
        let eta = if speed > 1024.0 && left > 0 { (left as f64 / speed) as u64 } else { 0 };
        json!({"ok": true, "paused": paused, "speed": if speed > 0.0 { fmt(speed, "/s") } else { String::new() }, "eta": if eta > 0 && eta < 360_000 { format!("{}:{:02}:{:02}", eta / 3600, eta / 60 % 60, eta % 60) } else { String::new() }, "status": "", "limited": limited, "items": items,
            "left": {"files": more, "photos": photos, "videos": videos, "bytes": left, "part": part}, "links": jobs.iter().filter(|j| j.running() && j.files().iter().any(|f| f.live.load(SeqCst))).count(),
            "pace": {"auto": self.limit.load(SeqCst) == 0, "level": match self.limit.load(SeqCst) { 0 => lock(&self.pace).level(), n => n }},
            "preparing": preparing, "waiting": wait, "prepping": 0, "errors": errors, "stats": {"done": s.done, "photos": s.photos, "videos": s.videos, "mp4": s.mp4}, "skipped": {"total": s.skip_total, "dead": s.skip_dead, "reason": s.skip_why},
            "notices": s.notices, "recent": s.recent, "jobs": list})
    }
    /// Koniec wszystkiego, co się pobiera. Gotowe odcinki i to, co już rozłożone, zostaje.
    fn reset(&self) -> J {
        let old: Vec<Arc<Job>> = {
            let mut s = lock(&self.s);
            (s.done, s.photos, s.videos, s.mp4, s.skip_total, s.skip_dead) = (0, 0, 0, 0, 0, 0);
            s.skip_why.clear();
            std::mem::take(&mut s.jobs)
        }.into_iter().filter(|j| j.running()).collect();
        for j in &old { let mut m = lock(&j.m); m.state = "reset".into(); for f in &m.files { f.cancel.store(true, SeqCst) } }
        self.save();
        self.resume.store(true, SeqCst);
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end && old.iter().any(|j| j.files().iter().any(|f| f.live.load(SeqCst))) { nap(0.1) }
        for j in &old {
            if !j.series.is_empty() && lock(&j.m).ready && so::finish_series(&mut lock(&j.lay), &self.episode_of, &[], &|p| self.moved(p)).is_err() { continue } // gotowy odcinek ważniejszy niż porządek: folder zostaje
            if j.staging.is_empty() { for f in j.files() { for p in ["mctemp", "mctemp.chunk"] { let _ = std::fs::remove_file(format!("{}.{p}", f.path)); } } } else { so::delete_tree(&j.staging); so::rmdir(dir_name(&j.staging)) }
        }
        json!({"ok": true})
    }
    /// Wyjście: połączenia stają, a postęp każdego pliku jest zapisany.
    pub fn close(&self) {
        if self.stopping.swap(true, SeqCst) { return }
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end && self.jobs().iter().any(|j| j.files().iter().any(|f| f.live.load(SeqCst))) { nap(0.05) }
        self.save();
    }
}
/// Grupy, w których coś się jeszcze pobiera.
fn open_groups(jobs: &[Arc<Job>]) -> HashSet<String> { jobs.iter().filter(|j| j.running()).map(|j| lock(&j.group).clone()).filter(|g| !g.is_empty()).collect() }
/// Ten sam plik albo folder mega daje ten sam znacznik, bez względu na zapis linku (/file/, #!, embed, mega.co.nz).
fn link_id(l: &str) -> String {
    let Some(m) = cap(r"(?i)mega(?:\.co)?\.nz/(?:embed/?)?(?:#(F?)!|(file|folder)/|)([\w-]+)(?:[#!]([\w-]+))?(?:(?:/(?:file|folder)/|[!?])([\w-]+))?", l) else { return l.into() };
    format!("{}:{}:{}:{}", if !m[1].is_empty() || m[2].eq_ignore_ascii_case("folder") { "d" } else { "f" }, m[3], m[4], m[5])
}
fn free_space(dir: &str) -> Option<u64> {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None) }.ok().map(|_| free)
}
/// Ścieżka pliku; dwa pliki o tej samej nazwie w jednym folderze mega dostają (2), (3)...
fn place(root: &str, parts: &[String], size: u64, taken: &HashSet<String>) -> String {
    let path = fit(root, parts);
    let (stem, ext) = split_ext(&path);
    let mut k = 1;
    loop {
        let p = if k == 1 { path.clone() } else { format!("{stem} ({k}){ext}") };
        if !taken.contains(&path_key(&p)) && (!exists(&p) || is_file(&p) && file_size(&p) == size) { return p }
        k += 1;
    }
}
pub fn api_text(code: i64, folder: bool) -> String {
    let what = if folder { "folder" } else { "plik" };
    match code {
        -9 | -11 | -16 => format!("{what} został usunięty albo zablokowany na mega"),
        -14 => "zły klucz w linku — skopiuj cały link jeszcze raz".into(),
        2 => "folder jest pusty albo nie da się go odczytać".into(),
        -18 => format!("{what} chwilowo niedostępny — spróbuj później"),
        -17 => "limit transferu mega wyczerpany".into(),
        c => format!("mega nie oddało tego linku (błąd {c})"),
    }
}
