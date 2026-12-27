//! Sieć: zwykłe połączenia i przez proxy (HTTP, SOCKS5, SOCKS4), HTTP/1.1 i to, czego wymaga serwer mega.
use crate::util::*;
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, VecDeque}, io::{self, Read, Write}, net::{IpAddr, TcpStream, ToSocketAddrs}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Mutex, OnceLock}, time::{Duration, Instant}};

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

/// Wszystko, co może pójść nie tak.
#[derive(Debug)]
pub enum E {
    Stop,
    Api(i64),
    Damaged(String),
    NoSpace,
    /// Nie da się nawet połączyć z proxy.
    Dead(String),
    /// Proxy odpowiada, ale odrzuca albo psuje połączenie; true: to na pewno proxy tego typu.
    Fail(String, bool),
    Http(u16),
    Io(io::Error),
    /// Powód po polsku, pokazywany w panelu bez zmian.
    Msg(String),
    /// Filmu już nie ma.
    Gone(String),
}
pub type R<T> = Result<T, E>;

impl From<io::Error> for E {
    fn from(e: io::Error) -> E {
        if matches!(e.raw_os_error(), Some(39 | 112)) { E::NoSpace } else { E::Io(e) }
    }
}
impl From<serde_json::Error> for E {
    fn from(_: serde_json::Error) -> E { E::Msg("niezrozumiała odpowiedź".into()) }
}
pub fn is_timeout(e: &io::Error) -> bool { matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) }
impl E {
    pub fn msg(s: impl Into<String>) -> E { E::Msg(s.into()) }
    pub fn text(&self) -> String {
        match self {
            E::Stop => "przerwane".into(),
            E::Api(c) => format!("mega: błąd {c}"),
            E::Damaged(s) | E::Dead(s) | E::Fail(s, _) | E::Msg(s) | E::Gone(s) => s.clone(),
            E::NoSpace => "brak miejsca na dysku".into(),
            E::Http(c) => format!("HTTP Error {c}"),
            E::Io(e) if is_timeout(e) => "timeout".into(),
            E::Io(e) if e.kind() == io::ErrorKind::ConnectionReset => "połączenie zresetowane".into(),
            E::Io(e) => io_text(e),
        }
    }
}

// ------------------------------------------------------------------ proxy
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Proxy {
    /// "http", "socks5", "socks4" albo "" (jeszcze nie wiadomo)
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub source: String,
}
impl Proxy {
    pub fn pack(&self) -> J { serde_json::json!({"kind": self.kind, "host": self.host, "port": self.port, "user": self.user, "password": self.password}) }
    pub fn unpack(v: &J) -> Option<Proxy> {
        let p = Proxy { kind: js(v, "kind").into(), host: js(v, "host").into(), port: ji(v, "port").try_into().ok()?, user: js(v, "user").into(), password: js(v, "password").into(), source: String::new() };
        (!p.host.is_empty() && !p.kind.is_empty()).then_some(p)
    }
    pub fn with_kind(&self, k: &str) -> Proxy { Proxy { kind: k.into(), ..self.clone() } }
    pub fn key(&self) -> String { format!("{}|{}|{}|{}", self.kind, self.host.to_lowercase(), self.port, self.user) }
    /// To samo proxy bez względu na typ.
    pub fn id(&self) -> String { format!("{}:{}|{}", self.host.to_lowercase(), self.port, self.user) }
    /// Zapis do list programu. MegaBasterd ma jeden znak na każdy SOCKS, więc czwórkę zapisuję pełnym adresem.
    pub fn as_line(&self) -> String { if self.kind == "socks4" && self.user.is_empty() { self.as_url() } else { self.as_megabasterd() } }
    pub fn label(&self) -> String { format!("{}:{}", self.host, self.port) }
    pub fn as_megabasterd(&self) -> String {
        let s = format!("{}{}", if self.kind.starts_with("socks") { "*" } else { "" }, self.label());
        if self.user.is_empty() { s } else { format!("{s}@{}:{}", b64_enc(self.user.as_bytes()), b64_enc(self.password.as_bytes())) }
    }
    pub fn as_plain(&self) -> String { if self.user.is_empty() { self.label() } else { format!("{}:{}:{}", self.label(), self.user, self.password) } }
    pub fn as_url(&self) -> String {
        let auth = if self.user.is_empty() { String::new() } else { format!("{}:{}@", quote(&self.user), quote(&self.password)) };
        format!("{}://{auth}{}", if self.kind.is_empty() { "http" } else { &self.kind }, self.label())
    }
    pub fn basic(&self) -> String { format!("Basic {}", b64_enc(format!("{}:{}", self.user, self.password).as_bytes())) }
}

const HOSTPORT: &str = r"^([A-Za-z0-9._-]+):(\d{1,5})$";
const IPPORT: &str = r"^\d{1,3}(\.\d{1,3}){3}:\d{1,5}$";

/// Jedna linia listy. Rozumie: ip:port, ip:port:login:hasło, login:hasło@ip:port, typ://..., "ip port" i zapis MegaBasterd ([*]ip:port@b64:b64).
pub fn parse_proxy(line: &str, default: &str) -> Option<Proxy> {
    let s = line.trim().trim_start_matches('\u{feff}');
    if s.is_empty() || s.starts_with(['#', ';']) || s.starts_with("//") { return None }
    let (mut kind, mut s) = (default.to_string(), s.to_string());
    if let Some(r) = s.strip_prefix('*') { kind = "socks5".into(); s = r.trim().into(); }
    if let Some(m) = cap(r"^([A-Za-z0-9]+)://(.*)$", &s) {
        kind = match m[1].to_lowercase().as_str() { "http" | "https" => "http", "socks" | "socks5" | "socks5h" => "socks5", "socks4" | "socks4a" => "socks4", _ => return None }.into();
        s = m[2].clone();
    }
    let s = s.trim_end_matches('/').to_string();
    let s = match cap(r"^(\d{1,3}(?:\.\d{1,3}){3})[\s,;|]+(\d{2,5})(?:\D.*)?$", &s) {
        Some(m) => format!("{}:{}", m[1], m[2]), // "ip port" skopiowane z tabelki
        None => s.split_whitespace().next().unwrap_or("").to_string(),
    };
    let (hp, user, pass) = if let Some((left, right)) = s.rsplit_once('@') {
        let (hp, creds, coded) = if hit(HOSTPORT, right) && !(hit(IPPORT, left) && !hit(IPPORT, right)) { (right, left, false) } else if hit(HOSTPORT, left) { (left, right, true) } else { return None };
        let (u, p) = creds.split_once(':').unwrap_or((creds, ""));
        let d = |t: &str| if coded { b64_dec(t).and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| t.into()) } else { t.to_string() };
        (hp.to_string(), d(u), d(p))
    } else {
        let p: Vec<&str> = s.split(':').collect();
        let num = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
        match p.len() {
            2 => (s.clone(), String::new(), String::new()),
            4 if num(p[1]) => (format!("{}:{}", p[0], p[1]), p[2].into(), p[3].into()),
            4 if num(p[3]) => (format!("{}:{}", p[2], p[3]), p[0].into(), p[1].into()),
            _ => return None,
        }
    };
    let m = cap(HOSTPORT, &hp)?;
    let port: u16 = m[2].parse().ok().filter(|p| *p > 0)?;
    Some(Proxy { kind, host: m[1].clone(), port, user, password: pass, source: String::new() })
}
/// (proxy bez powtórzeń, ile linii nieczytelnych). Linia "# plik: nazwa.txt" mówi, skąd są następne.
pub fn parse_list(text: &str, default: &str) -> (Vec<Proxy>, usize) {
    let (mut out, mut seen, mut bad, mut src) = (vec![], std::collections::HashSet::new(), 0, String::new());
    for line in text.lines().map(str::trim) {
        if let Some(m) = cap(r"(?i)^#\s*plik:\s*(.*)$", line) { src = m[1].trim().into(); continue }
        if line.is_empty() || line.starts_with(['#', ';']) { continue }
        match parse_proxy(line, default) {
            None => bad += 1,
            Some(mut p) => if seen.insert(p.key()) { p.source = src.clone(); out.push(p) }
        }
    }
    (out, bad)
}

/// Adresy list w tekście użytkownika (https://…/http.txt): (adres, typ odgadnięty z nazwy). Samo http://ip:port to proxy, nie lista.
pub fn list_urls(text: &str) -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &'static str)> = vec![];
    for l in text.lines().map(str::trim).filter(|l| hit(r"(?i)^https?://[^/\s]+/[^\s]+$", l)) {
        let low = l.to_lowercase();
        if !out.iter().any(|x| x.0 == l) { out.push((l.into(), if low.contains("socks5") { "socks5" } else if low.contains("socks4") { "socks4" } else if hit(r"/https?(\.txt|/)", &low) { "http" } else { "" })) }
    }
    out
}
/// Lista wpisana ręcznie razem z zawartością list spod adresów -> (proxy, nieczytelne linie, adresy, których nie dało się pobrać).
pub fn gather(text: &str, default: &str) -> (Vec<Proxy>, usize, Vec<String>) {
    let urls = list_urls(text);
    let mine: Vec<&str> = text.lines().filter(|l| !urls.iter().any(|u| u.0 == l.trim())).collect();
    let (mut out, bad) = parse_list(&mine.join("\n"), default);
    let mut seen: std::collections::HashSet<String> = out.iter().map(Proxy::key).collect();
    let got: Vec<_> = std::thread::scope(|s| {
        let w: Vec<_> = urls.iter().map(|(u, k)| s.spawn(move || (u, *k, open(u, &[], None, 20.0).and_then(|(_, mut r)| Ok(r.read_all(5_000_000)?))))).collect();
        w.into_iter().filter_map(|w| w.join().ok()).collect()
    });
    let mut failed = vec![];
    for (u, kind, r) in got {
        let Ok(b) = r else { failed.push(net_loc(u)); continue };
        let name = net_loc(u);
        for mut p in parse_list(&String::from_utf8_lossy(&b), if default.is_empty() { kind } else { default }).0 { if seen.insert(p.key()) { p.source = name.clone(); out.push(p) } }
    }
    // to samo proxy bywa na listach raz z typem, raz bez: zostaje to bez typu, bo test i tak sprawdza wszystkie
    let any: std::collections::HashSet<String> = out.iter().filter(|p| p.kind.is_empty()).map(Proxy::id).collect();
    out.retain(|p| p.kind.is_empty() || !any.contains(&p.id()));
    (out, bad, failed)
}

// ------------------------------------------------------------------ gniazda
/// Limit na całą rozmowę. Zwykły timeout liczy się od ostatniego bajtu, więc proxy cedzące po jednym bajcie trzymałoby w nieskończoność.
struct Watch { end: Instant, over: AtomicBool, socks: Mutex<Vec<TcpStream>> }
thread_local! { static WATCH: std::cell::RefCell<Option<std::sync::Arc<Watch>>> = const { std::cell::RefCell::new(None) }; }
pub fn limited<T>(limit: f64, work: impl FnOnce() -> R<T>) -> R<T> {
    static ALL: Mutex<Vec<std::sync::Weak<Watch>>> = Mutex::new(vec![]);
    static ON: std::sync::Once = std::sync::Once::new();
    ON.call_once(|| { spawn(|| loop {
        nap(0.25);
        let now = Instant::now();
        let late: Vec<_> = { let mut a = lock(&ALL); a.retain(|w| w.strong_count() > 0); a.iter().filter_map(|w| w.upgrade()).filter(|w| w.end <= now).collect() };
        for w in late { w.over.store(true, SeqCst); for s in lock(&w.socks).drain(..) { let _ = s.shutdown(std::net::Shutdown::Both); } }
    }); });
    struct Off;
    impl Drop for Off { fn drop(&mut self) { WATCH.with(|w| w.borrow_mut().take()); } }
    let w = std::sync::Arc::new(Watch { end: Instant::now() + secs(limit), over: AtomicBool::new(false), socks: Mutex::new(vec![]) });
    lock(&ALL).push(std::sync::Arc::downgrade(&w));
    WATCH.with(|x| *x.borrow_mut() = Some(w.clone()));
    let _off = Off;
    let r = work();
    if r.is_err() && w.over.load(SeqCst) { Err(E::Dead("odpowiada za wolno".into())) } else { r }
}
fn watch(s: &TcpStream) -> io::Result<()> {
    WATCH.with(|w| {
        let w = w.borrow();
        let Some(w) = w.as_ref() else { return Ok(()) };
        lock(&w.socks).push(s.try_clone()?);
        if w.over.load(SeqCst) { Err(io::ErrorKind::TimedOut.into()) } else { Ok(()) }
    })
}
pub fn tcp(host: &str, port: u16, t: Duration) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "nie znam adresu");
    for a in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, t) {
            Ok(s) => { s.set_read_timeout(Some(t))?; s.set_write_timeout(Some(t))?; let _ = s.set_nodelay(true); watch(&s)?; return Ok(s) }
            Err(e) => last = e,
        }
    }
    Err(last)
}
pub fn tcp_proxy(p: &Proxy, t: Duration) -> R<TcpStream> {
    tcp(&p.host, p.port, t).map_err(|e| E::Dead(match e.kind() {
        _ if is_timeout(&e) => "nie odpowiada (timeout)".into(),
        io::ErrorKind::ConnectionRefused => "odmowa połączenia".into(),
        _ => format!("brak połączenia ({})", io_text(&e)),
    }))
}
/// Sito na długie listy. Większość darmowych proxy w ogóle nie odpowiada, więc setki wątków tylko sprawdzają, czy da się połączyć,
/// a prawdziwy test dostają te, które żyją. Krótka lista idzie od razu do testu.
pub struct Sieve { raw: Mutex<VecDeque<Proxy>>, live: Mutex<VecDeque<Proxy>>, left: AtomicUsize }
pub const LONG: usize = 60;
impl Sieve {
    const HANDS: usize = 600;
    /// first: proxy, które mają iść do testu bez sita.
    pub fn new(first: Vec<Proxy>, items: Vec<Proxy>) -> Sieve {
        let (mut live, mut raw) = (VecDeque::from(first), VecDeque::from(items));
        if raw.len() <= LONG { live.append(&mut raw) }
        Sieve { left: AtomicUsize::new(raw.len().min(Self::HANDS)), raw: raw.into(), live: live.into() }
    }
    pub fn run<'a>(&'a self, sc: &'a std::thread::Scope<'a, '_>, over: &'a (dyn Fn() -> bool + Sync), dead: &'a (dyn Fn(Proxy, E) + Sync)) {
        for _ in 0..self.left.load(SeqCst) {
            let work = move || {
                struct Off<'a>(&'a AtomicUsize);
                impl Drop for Off<'_> { fn drop(&mut self) { self.0.fetch_sub(1, SeqCst); } }
                let _off = Off(&self.left);
                while !over() {
                    if lock(&self.live).len() > 400 { nap(0.05); continue } // testy nie nadążają: nie ma po co biec dalej
                    let Some(p) = ({ lock(&self.raw).pop_front() }) else { break };
                    match tcp_proxy(&p, secs(4.0)) { Ok(_) => lock(&self.live).push_back(p), Err(e) => dead(p, e) }
                }
            };
            if std::thread::Builder::new().stack_size(256 << 10).spawn_scoped(sc, work).is_err() { self.left.fetch_sub(1, SeqCst); }
        }
    }
    /// Następne do prawdziwego testu; None, gdy nic już nie przyjdzie.
    pub fn next(&self, over: &dyn Fn() -> bool) -> Option<Proxy> {
        loop {
            if over() { return None }
            let last = self.left.load(SeqCst) == 0;
            if let Some(p) = lock(&self.live).pop_front() { return Some(p) }
            if last { // sito skończyło; gdyby zabrakło wątków, resztę biorę wprost
                return lock(&self.raw).pop_front();
            }
            nap(0.03);
        }
    }
}
fn exact<const N: usize>(s: &mut TcpStream) -> R<[u8; N]> {
    let mut b = [0; N];
    s.read_exact(&mut b).map_err(|e| if e.kind() == io::ErrorKind::UnexpectedEof { E::Fail("proxy zerwało połączenie".into(), false) } else { E::Io(e) })?;
    Ok(b)
}
fn connect_http(s: &mut TcpStream, p: &Proxy, host: &str, port: u16) -> R<()> {
    let mut q = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if !p.user.is_empty() { q += &format!("Proxy-Authorization: {}\r\n", p.basic()) }
    s.write_all((q + "\r\n").as_bytes())?;
    let mut head = vec![];
    while !head.ends_with(b"\r\n\r\n") {
        let mut c = [0];
        if s.read(&mut c)? == 0 { return Err(E::Fail("proxy zerwało połączenie przy CONNECT".into(), false)) }
        head.push(c[0]);
        if head.len() > 16384 { return Err(E::Fail("zła odpowiedź na CONNECT".into(), false)) }
    }
    match cap(r"^HTTP/\d\.\d\s+(\d{3})", &String::from_utf8_lossy(&head)).map(|m| m[1].clone()).as_deref() {
        None => Err(E::Fail("to nie jest proxy HTTP".into(), false)),
        Some("200") => Ok(()),
        Some("407") => Err(E::Fail("proxy wymaga logowania (407)".into(), true)),
        Some(c) => Err(E::Fail(format!("proxy odrzuca CONNECT ({c})"), true)),
    }
}
fn socks5(s: &mut TcpStream, p: &Proxy, host: &str, port: u16) -> R<()> {
    s.write_all(if p.user.is_empty() { &[5, 1, 0] } else { &[5, 2, 0, 2] })?;
    let [ver, method] = exact::<2>(s)?;
    if ver != 5 { return Err(E::Fail("to nie jest SOCKS5".into(), false)) }
    if method == 2 {
        let (u, w) = (&p.user.as_bytes()[..p.user.len().min(255)], &p.password.as_bytes()[..p.password.len().min(255)]);
        s.write_all(&[&[1, u.len() as u8], u, &[w.len() as u8], w].concat())?;
        if exact::<2>(s)?[1] != 0 { return Err(E::Fail("SOCKS5: zły login/hasło".into(), true)) }
    } else if method != 0 { return Err(E::Fail("SOCKS5: wymaga logowania".into(), true)) }
    s.write_all(&[&[5, 1, 0, 3, host.len() as u8], host.as_bytes(), &port.to_be_bytes()].concat())?;
    let r = exact::<4>(s)?;
    if r[1] != 0 { return Err(E::Fail(format!("SOCKS5 odmawia połączenia (kod {})", r[1]), true)) }
    let n = match r[3] { 1 => 6, 4 => 18, 3 => exact::<1>(s)?[0] as usize + 2, _ => 0 };
    for _ in 0..n { exact::<1>(s)?; }
    Ok(())
}
fn socks4(s: &mut TcpStream, p: &Proxy, host: &str, port: u16) -> R<()> {
    if p.kind == "socks4a" { // nazwę zamienia na adres samo proxy, więc nasz DNS jej nie widzi
        s.write_all(&[&[4, 1], &port.to_be_bytes()[..], &[0, 0, 0, 1], p.user.as_bytes(), &[0], host.as_bytes(), &[0]].concat())?;
        let r = exact::<8>(s)?;
        return if r[0] == 0 && r[1] == 0x5a { Ok(()) } else { Err(E::Fail("SOCKS4 odmawia połączenia".into(), false)) };
    }
    static DNS: OnceLock<Mutex<HashMap<String, [u8; 4]>>> = OnceLock::new();
    let dns = DNS.get_or_init(Default::default);
    let known = lock(dns).get(host).copied();
    let ip = match known {
        Some(ip) => ip,
        None => {
            let ip = (host, port).to_socket_addrs().ok().and_then(|mut a| a.find_map(|x| if let IpAddr::V4(v) = x.ip() { Some(v.octets()) } else { None })).ok_or_else(|| E::Fail(format!("DNS: nie znam {host}"), false))?;
            lock(dns).insert(host.into(), ip);
            ip
        }
    };
    s.write_all(&[&[4, 1], &port.to_be_bytes()[..], &ip, p.user.as_bytes(), &[0]].concat())?;
    let r = exact::<8>(s)?;
    if r[0] != 0 || r[1] != 0x5a { return Err(E::Fail("SOCKS4 odmawia połączenia".into(), false)) }
    Ok(())
}
/// Gniazdo do host:port, prosto albo przez proxy.
pub fn open_socket(p: Option<&Proxy>, host: &str, port: u16, t: Duration, tunnel: bool) -> R<TcpStream> {
    let Some(p) = p else { return Ok(tcp(host, port, t)?) };
    let mut s = tcp_proxy(p, t)?;
    let r = match p.kind.as_str() { "socks5" => socks5(&mut s, p, host, port), "socks4" | "socks4a" => socks4(&mut s, p, host, port), _ if tunnel => connect_http(&mut s, p, host, port), _ => Ok(()) };
    match r { Ok(()) => Ok(s), Err(e @ E::Fail(..)) => Err(e), Err(e) => Err(E::Fail(format!("handshake: {}", e.text()), false)) }
}

enum Wire { Plain(TcpStream), Tls(Box<native_tls::TlsStream<TcpStream>>) }
impl Read for Wire { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { match self { Wire::Plain(s) => s.read(b), Wire::Tls(s) => s.read(b) } } }
impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { match self { Wire::Plain(s) => s.write(b), Wire::Tls(s) => s.write(b) } }
    fn flush(&mut self) -> io::Result<()> { match self { Wire::Plain(s) => s.flush(), Wire::Tls(s) => s.flush() } }
}

// ------------------------------------------------------------------ adresy
pub struct Url { pub https: bool, pub host: String, pub port: u16, pub path: String }
impl Url {
    pub fn parse(u: &str) -> Option<Url> {
        let m = cap(r"(?i)^(https?)://(?:[^/?#@]*@)?(\[[^\]]+\]|[^/?#:]+)(?::(\d+))?([^#]*)", u.trim())?;
        let https = m[1].eq_ignore_ascii_case("https");
        let path = if m[4].starts_with('/') { m[4].clone() } else { format!("/{}", m[4]) };
        // odstępy i litery spoza ASCII serwer musi dostać zakodowane
        let path = path.bytes().map(|b| if b <= 32 || b >= 127 { format!("%{b:02X}") } else { (b as char).to_string() }).collect();
        Some(Url { https, host: m[2].trim_matches(['[', ']']).to_string(), port: if m[3].is_empty() { if https { 443 } else { 80 } } else { m[3].parse().ok()? }, path })
    }
}
pub fn net_loc(u: &str) -> String { cap(r"(?i)^https?://([^/?#]*)", u).map_or(String::new(), |m| m[1].clone()) }
pub fn quote(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => { out.push(x); i += 3 }
            (c, _) => { out.push(c); i += 1 }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn query(path: &str) -> HashMap<String, String> {
    let q = path.split_once('?').map_or("", |x| x.1).split('#').next().unwrap_or("");
    q.split('&').filter(|x| !x.is_empty()).map(|x| { let (k, v) = x.split_once('=').unwrap_or((x, "")); (unquote(&k.replace('+', " ")), unquote(&v.replace('+', " "))) }).collect()
}
pub fn url_join(base: &str, u: &str) -> String {
    if hit(r"(?i)^[a-z][a-z0-9+.-]*:", u) { return u.into() }
    let Some(m) = cap(r"(?i)^([a-z]+:)(//[^/?#]*)([^?#]*)(\?[^#]*)?", base) else { return u.into() };
    if u.is_empty() { return base.into() }
    if u.starts_with("//") { return format!("{}{u}", m[1]) }
    if u.starts_with('?') { return format!("{}{}{}{u}", m[1], m[2], if m[3].is_empty() { "/" } else { &m[3] }) }
    let cut = u.find(['?', '#']).unwrap_or(u.len());
    let full = if u.starts_with('/') { u[..cut].to_string() } else { format!("{}{}", &m[3][..m[3].rfind('/').map_or(0, |i| i + 1)], &u[..cut]) };
    let (mut out, parts) = (Vec::<&str>::new(), full.trim_start_matches('/').split('/').collect::<Vec<_>>());
    for (i, x) in parts.iter().enumerate() {
        match *x { ".." => { out.pop(); if i + 1 == parts.len() { out.push("") } } "." => if i + 1 == parts.len() { out.push("") }, x => out.push(x) }
    }
    format!("{}{}/{}{}", m[1], m[2], out.join("/"), &u[cut..])
}

// ------------------------------------------------------------------ HTTP/1.1
enum Body { Len(u64), Chunk(u64, bool), Close, End }
pub struct Resp { pub status: u16, pub headers: Vec<(String, String)>, wire: Wire, raw: TcpStream, buf: Vec<u8>, pos: usize, body: Body }
impl Resp {
    pub fn header(&self, k: &str) -> &str { self.headers.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map_or("", |h| h.1.as_str()) }
    pub fn timeout(&self, t: Duration) { let _ = self.raw.set_read_timeout(Some(t)); }
    fn fill(&mut self) -> io::Result<bool> {
        if self.pos < self.buf.len() { return Ok(true) }
        self.buf.resize(65536, 0);
        let n = match self.wire.read(&mut self.buf) { Ok(n) => n, Err(e) => { self.buf.clear(); self.pos = 0; return Err(e) } };
        self.buf.truncate(n);
        self.pos = 0;
        Ok(n > 0)
    }
    fn line(&mut self) -> io::Result<String> {
        let mut out = vec![];
        loop {
            if !self.fill()? { return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "śmieci zamiast odpowiedzi HTTP")) }
            let b = self.buf[self.pos];
            self.pos += 1;
            if b == b'\n' { break }
            out.push(b);
            if out.len() > 65536 { return Err(io::Error::new(io::ErrorKind::InvalidData, "śmieci zamiast odpowiedzi HTTP")) }
        }
        if out.last() == Some(&b'\r') { out.pop(); }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
    pub fn read_all(&mut self, max: usize) -> io::Result<Vec<u8>> {
        let mut out = vec![];
        self.take(max as u64).read_to_end(&mut out)?;
        Ok(out)
    }
}
impl Read for Resp {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() { return Ok(0) }
        if let Body::Chunk(0, first) = self.body {
            if !first { self.line()?; }
            let n = u64::from_str_radix(self.line()?.split(';').next().unwrap_or("").trim(), 16).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "śmieci zamiast odpowiedzi HTTP"))?;
            self.body = if n == 0 { Body::End } else { Body::Chunk(n, false) };
        }
        let room = match self.body { Body::End | Body::Len(0) => return Ok(0), Body::Len(n) | Body::Chunk(n, _) => n, Body::Close => u64::MAX };
        match self.fill() {
            Ok(true) => {}
            Ok(false) => return match self.body { Body::Close | Body::Len(_) => { self.body = Body::End; Ok(0) } _ => Err(io::ErrorKind::UnexpectedEof.into()) },
            Err(e) if matches!(self.body, Body::Close) && !is_timeout(&e) => { self.body = Body::End; return Ok(0) }
            Err(e) => return Err(e),
        }
        let n = (self.buf.len() - self.pos).min(b.len()).min(room.min(usize::MAX as u64) as usize);
        b[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        match &mut self.body { Body::Len(x) | Body::Chunk(x, _) => *x -= n as u64, _ => {} }
        Ok(n)
    }
}

/// Jedno zapytanie na świeżym połączeniu, bez podążania za przekierowaniami.
pub fn ask(proxy: Option<&Proxy>, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>, t: Duration) -> R<Resp> {
    static TLS: OnceLock<native_tls::TlsConnector> = OnceLock::new();
    let u = Url::parse(url).ok_or_else(|| E::msg("zły adres"))?;
    let sock = open_socket(proxy, &u.host, u.port, t, u.https)?;
    let raw = sock.try_clone()?;
    let mut wire = if u.https {
        let tls = TLS.get_or_init(|| native_tls::TlsConnector::new().expect("TLS"));
        match tls.connect(&u.host, sock) {
            Ok(s) => Wire::Tls(Box::new(s)),
            Err(_) if proxy.is_some() => return Err(E::Fail("błąd SSL".into(), false)),
            Err(e) => return Err(E::Io(io::Error::new(io::ErrorKind::ConnectionAborted, format!("błąd SSL: {e}")))),
        }
    } else { Wire::Plain(sock) };
    let plain_proxy = proxy.filter(|p| p.kind == "http" && !u.https); // zwykłe HTTP przez proxy: pełny adres
    let mut q = format!("{method} {} HTTP/1.1\r\nHost: {}\r\n", if plain_proxy.is_some() { url.to_string() } else { u.path.clone() }, if matches!(u.port, 80 | 443) { u.host.clone() } else { format!("{}:{}", u.host, u.port) });
    let has = |k: &str| headers.iter().any(|h| h.0.eq_ignore_ascii_case(k));
    if !has("User-Agent") { q += &format!("User-Agent: {UA}\r\n") }
    if !has("Accept") { q += "Accept: */*\r\n" }
    if let Some(p) = plain_proxy.filter(|p| !p.user.is_empty()) { q += &format!("Proxy-Authorization: {}\r\n", p.basic()) }
    for (k, v) in headers { q += &format!("{k}: {v}\r\n") }
    if let Some(b) = body { q += &format!("Content-Length: {}\r\n", b.len()) }
    if !has("Connection") { q += "Connection: close\r\n" }
    q += "Accept-Encoding: identity\r\n\r\n";
    let mut out = q.into_bytes();
    out.extend_from_slice(body.unwrap_or(&[]));
    wire.write_all(&out)?;
    wire.flush()?;
    let mut r = Resp { status: 0, headers: vec![], wire, raw, buf: vec![], pos: 0, body: Body::Close };
    loop {
        let first = r.line()?;
        r.status = cap(r"^HTTP/\d\.\d\s+(\d{3})", &first).and_then(|m| m[1].parse().ok()).ok_or_else(|| E::Io(io::Error::new(io::ErrorKind::InvalidData, "śmieci zamiast odpowiedzi HTTP")))?;
        r.headers.clear();
        loop {
            let l = r.line()?;
            if l.is_empty() { break }
            if let Some((k, v)) = l.split_once(':') { r.headers.push((k.trim().into(), v.trim().into())) }
            if r.headers.len() > 300 { return Err(E::msg("śmieci zamiast odpowiedzi HTTP")) }
        }
        if r.status >= 200 { break } // 100 Continue itp.
    }
    r.body = if method == "HEAD" || matches!(r.status, 204 | 304) { Body::End }
        else if r.header("Transfer-Encoding").to_lowercase().contains("chunked") { Body::Chunk(0, true) }
        else if let Ok(n) = r.header("Content-Length").parse() { Body::Len(n) } else { Body::Close };
    Ok(r)
}
/// Zawsze prosto, z przekierowaniami -> (adres po nich, odpowiedź). Status od 400 w górę to błąd.
pub fn open(url: &str, headers: &[(&str, &str)], body: Option<&[u8]>, timeout: f64) -> R<(String, Resp)> {
    let (mut url, mut body) = (url.to_string(), body);
    for _ in 0..10 {
        let r = ask(None, if body.is_some() { "POST" } else { "GET" }, &url, headers, body, secs(timeout))?;
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) && !r.header("Location").is_empty() {
            url = url_join(&url, r.header("Location"));
            if r.status < 307 { body = None }
            continue;
        }
        return if r.status >= 400 { Err(E::Http(r.status)) } else { Ok((url, r)) };
    }
    Err(E::msg("za dużo przekierowań"))
}
pub fn page(url: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> R<(String, String)> {
    let (u, mut r) = open(url, headers, body, 25.0)?;
    Ok((u, String::from_utf8_lossy(&r.read_all(4_000_000)?).into_owned()))
}

/// Mega czasem odpowiada 402 i każe coś policzyć (X-Hashcash). Oddaje nagłówek z wynikiem.
pub fn solve_hashcash(challenge: &str, stop: &AtomicBool) -> Option<String> {
    static ONE: Mutex<()> = Mutex::new(()); // jedno liczenie naraz, bo to obciąża procesor
    let p: Vec<&str> = challenge.trim().split(':').collect();
    if p.len() != 4 || p[0] != "1" { return None }
    let (easy, token) = (p[1].parse::<u32>().ok()?, p[3]);
    let tok = b64_dec(token).filter(|t| t.len() == 48)?;
    let limit = (((easy as u64 & 63) << 1) + 1).checked_shl((easy >> 6) * 7 + 3)?;
    let _one = lock(&ONE);
    let mut buf = vec![0u8; 4];
    for _ in 0..262_144 { buf.extend_from_slice(&tok) }
    let end = Instant::now() + Duration::from_secs(25);
    let mut n = 0u32;
    while Instant::now() < end && !stop.load(SeqCst) {
        n += 1;
        buf[..4].copy_from_slice(&n.to_be_bytes());
        let d = Sha256::digest(&buf);
        if u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as u64 <= limit { return Some(format!("1:{token}:{}", b64_url(&buf[..4]))) }
    }
    None
}
