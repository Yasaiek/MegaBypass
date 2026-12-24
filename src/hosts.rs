//! Strony z filmami, których yt-dlp nie zna.
//!
//! Dla każdej strony funkcja, która z kodu filmu robi adres dla yt-dlp. Czyta tylko to, co strona
//! oddaje każdemu bez pytania. Gdy strona chce captchy albo sprawdza przeglądarkę, nic nie obchodzę:
//! film trzeba puścić w swojej przeglądarce, a adres przekaże rozszerzenie.
//! Lista stron i wzory linków: MegaBypass/hosty.js.
use crate::{net::{self, E, R}, util::*};
use sha1::{Digest, Sha1};
use std::sync::OnceLock;

pub const OTHER: &str = "Inne"; // film złapany w przeglądarce na stronie spoza listy
pub const IN_ZEN: &str = "puść film w przeglądarce i wyślij go rozszerzeniem";

pub struct Host { pub key: String, pub name: String, re: String, pub own: bool, pub play: bool, pub via: bool }
pub fn hosts() -> &'static [Host] {
    static H: OnceLock<Vec<Host>> = OnceLock::new();
    H.get_or_init(|| {
        let t = include_str!("../MegaBypass/hosty.js");
        let rows: J = serde_json::from_str(&t[t.find("= [").unwrap() + 2..=t.rfind(']').unwrap()]).expect("hosty.js");
        rows.as_array().unwrap().iter().map(|r| Host { key: js(r, "key").into(), name: js(r, "name").into(), re: format!(r"(?i)^(?:https?://(?:www\.)?{})", js(r, "re")), own: jb(r, "own"), play: jb(r, "play"), via: jb(r, "via") }).collect()
    })
}
pub fn key_of(vid: &str) -> &str { vid.split('-').next().unwrap_or("") }
pub fn code_of(vid: &str) -> &str { vid.split_once('-').map_or("", |x| x.1) }
pub fn host_of(vid: &str) -> Option<&'static Host> { hosts().iter().find(|h| h.key == key_of(vid)) }
/// yt-dlp czyta tę stronę sam.
pub fn is_own(vid: &str) -> bool { host_of(vid).is_some_and(|h| h.own) }
/// Serwer wpuszcza tylko przeglądarkę.
pub fn is_via(vid: &str) -> bool { host_of(vid).is_some_and(|h| h.via) }
/// Film dopiero przez przeglądarkę, więc nazwę czytam osobno.
pub fn is_late(vid: &str) -> bool { host_of(vid).is_some_and(|h| h.via || h.play) }
/// Link -> (klucz strony, kod filmu).
pub fn parse(url: &str) -> Option<(&'static str, String)> { hosts().iter().find_map(|h| cap(&h.re, url).map(|m| (h.key.as_str(), m[1].clone()))) }
/// Nazwa strony z id zadania ("dood-abc..."), None gdy to nie stąd.
pub fn site(vid: &str) -> Option<&'static str> { if key_of(vid) == "inne" { Some(OTHER) } else { host_of(vid).map(|h| h.name.as_str()) } }
/// Id filmu spoza listy: strona + ścieżka filmu, bez zmiennego tokenu z adresu.
pub fn other_id(page: &str, stream: &str) -> String {
    let s = cap(r"(?i)^https?://([^/?#]*)([^?#]*)", stream).unwrap_or(vec![String::new(); 3]);
    let d = Sha1::digest(format!("{}|{}{}", page.split('#').next().unwrap_or(""), s[1], s[2]).as_bytes());
    format!("inne-{}", &hex(&d)[..12])
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Film { pub url: String, pub title: String, pub referer: String, pub origin: String, pub ua: String }
impl Film {
    pub fn json(&self) -> J { serde_json::json!({"url": self.url, "referer": self.referer, "origin": self.origin, "ua": self.ua}) }
}
/// Adres filmu przysłany z przeglądarki: tylko http(s) i nagłówki bez znaków sterujących.
pub fn clean_stream(d: &J) -> Option<Film> {
    d.as_object()?;
    let g = |k: &str| js(d, k).trim().to_string();
    let mut f = Film { url: g("url"), title: String::new(), referer: g("referer"), origin: g("origin"), ua: g("ua") };
    if !hit(r"^https?://[^\s/]+/\S*$", &f.url) { return None }
    if [&f.url, &f.referer, &f.origin, &f.ua].iter().any(|v| v.len() > 8000 || v.chars().any(|c| (c as u32) < 32 || c == '\x7f')) { return None }
    for v in [&mut f.referer, &mut f.origin] { if !hit(r"^https?://", v) { v.clear() } }
    Some(f)
}

// ------------------------------------------------------------------ czytanie stron
type Page = R<(String, String)>;
fn get_with(url: &str, referer: &str, data: Option<&[u8]>, head: &[(&str, &str)]) -> Page {
    let mut h = vec![("Accept-Language", "pl,en;q=0.8")];
    h.extend_from_slice(head);
    if !referer.is_empty() { h.push(("Referer", referer)) }
    net::page(url, &h, data)
}
fn get(url: &str, referer: &str) -> Page { get_with(url, referer, None, &[]) }

pub fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.into() }
    sub_fn(r"&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z]{2,8});", s, |m| {
        let k = &m[1];
        let num = if let Some(h) = k.strip_prefix("#x").or(k.strip_prefix("#X")) { u32::from_str_radix(h, 16).ok() } else { k.strip_prefix('#').and_then(|d| d.parse().ok()) };
        if let Some(c) = num.and_then(char::from_u32) { return c.to_string() }
        match k.as_str() { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", "nbsp" => "\u{a0}", "ndash" => "–", "mdash" => "—", "hellip" => "…", "laquo" => "«", "raquo" => "»", "bdquo" => "„", "ldquo" => "“", "rdquo" => "”", "lsquo" => "‘", "rsquo" => "’", "middot" => "·", "bull" => "•", "oacute" => "ó", "Oacute" => "Ó", "eacute" => "é", "copy" => "©", "reg" => "®", _ => return m[0].clone() }.into()
    })
}
fn find(p: &str, text: &str) -> String { cap(&format!("(?is){p}"), text).map_or(String::new(), |m| unescape(&m[1]).trim().into()) }
pub fn title(text: &str) -> String {
    let mut t = find(r"<title>([^<]*)</title>", text);
    if t.is_empty() || t.starts_with("Loading") { // prawdziwy tytuł wstawia dopiero skrypt
        t = cap(r#"document\.title\s*=\s*("(?:[^"\\]|\\.)*")"#, text).and_then(|m| serde_json::from_str(&m[1]).ok()).unwrap_or_default();
    }
    sub(r"(?i)\s*[-|]\s*(?:Lulustream(?:\.mp4)?|Byse(?: Frontend)?|Filemoon)\s*$|^Byse Frontend$", &t.replace('_', " "), "").trim().into()
}
/// Sam tytuł filmu ze strony, żeby było wiadomo, co się pobiera. Pusty, gdy go nie ma.
pub fn name_of(url: &str) -> String { get(url, "").map_or(String::new(), |p| title(&p.1).chars().take(200).collect()) }

fn changed() -> E { E::Damaged(String::new()) } // strona oddała coś, czego nie rozumiem
fn json(text: &str) -> R<J> { serde_json::from_str(text).map_err(|_| changed()) }
fn out(url: &str, title: &str, referer: &str) -> R<Film> {
    if !hit(r"^https?://", url) { return Err(E::msg(format!("strona coś zmieniła u siebie — trzeba poprawić MegaBypass (albo {IN_ZEN})"))) }
    Ok(Film { url: url.into(), title: title.into(), referer: referer.into(), origin: String::new(), ua: net::UA.into() })
}
fn gone(name: &str) -> E { E::Gone(format!("filmu już nie ma na {name}")) }
fn root(url: &str) -> String { net::url_join(url, "/") }

/// Skrypty skrócone popularnym packerem (eval(function(p,a,c,k,e,d)...) -> zwykły tekst.
fn unpack(text: &str) -> String {
    all(r"(?s)\}\('(.*?)',\s*(\d+),\s*(\d+),\s*'(.*?)'\.split\('\|'\)", text).iter().map(|m| {
        let (base, words): (usize, Vec<&str>) = (m[2].parse().unwrap_or(0), m[4].split('|').collect());
        sub_fn(r"\b\w+\b", &m[1].replace("\\'", "'"), |w| {
            let mut n = 0usize;
            for c in w[0].chars() {
                match "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ".find(c).filter(|d| *d < base) { Some(d) => n = n.saturating_mul(base).saturating_add(d), None => return w[0].clone() }
            }
            words.get(n).filter(|x| !x.is_empty()).map_or(w[0].clone(), |x| x.to_string())
        })
    }).collect::<Vec<_>>().join("\n")
}

// ------------------------------------------------------------------ poszczególne strony
fn vidara(code: &str) -> R<Film> {
    let mut err = None;
    for host in ["https://vidara.to", "https://vidara.so"] {
        let body = serde_json::json!({"filecode": code, "device": "web"}).to_string();
        let r = get_with(&format!("{host}/api/stream"), &format!("{host}/e/{code}"), Some(body.as_bytes()), &[("Content-Type", "application/json"), ("Origin", host)])
            .and_then(|p| json(&p.1)).and_then(|i| out(js(&i, "streaming_url"), js(&i, "title"), &format!("{host}/")));
        match r {
            Ok(f) => return Ok(f),
            Err(E::Http(404)) => return Err(gone("Vidara")),
            Err(e) => err = err.or(Some(e)),
        }
    }
    Err(err.unwrap_or_else(changed))
}
fn lulu(code: &str, get: &dyn Fn(&str, &str) -> Page) -> R<Film> {
    // lulustream.com samo przekierowuje na aktualny adres odtwarzacza
    let (url, mut text) = get(&format!("https://lulustream.com/e/{code}"), "https://lulustream.com/")?;
    if hit(r"(?i)no longer available|has been deleted|file not found", &text) { return Err(gone("Lulustream")) }
    if hit(r"(?i)embed restricted", &text) { return Err(E::msg(format!("ten film działa tylko na stronie, na której jest osadzony — {IN_ZEN}"))) }
    text += &unpack(&text);
    out(&find(r#"sources\s*:\s*\[\s*\{\s*["']?file["']?\s*:\s*["']([^"']+)"#, &text), &title(&text), &root(&url))
}
fn streamcash(code: &str) -> R<Film> {
    let (url, text) = get(&format!("https://streamcash.to/embed/{code}"), "https://streamcash.to/")?;
    let setup = b64_dec(&find(r#"__PCr\s*=\s*["']([^"']+)"#, &text)).and_then(|b| serde_json::from_slice::<J>(&b).ok()).unwrap_or_default();
    out(js(&setup, "src"), &sub(r"\s*\S\s*StreamCash$", &title(&text), ""), &root(&url))
}
fn yourupload(code: &str) -> R<Film> {
    let (url, text) = get(&format!("https://www.yourupload.com/embed/{code}"), "https://www.yourupload.com/")?;
    let src = find(r#"file\s*:\s*["']([^"']+)"#, &text);
    if src.contains("novideo") { return Err(gone("Yourupload")) } // tak strona oznacza skasowane pliki
    out(&if src.is_empty() { src } else { net::url_join(&url, &src) }, title(&text).split('?').next().unwrap_or(""), &url)
}
fn mp4upload(code: &str) -> R<Film> {
    let (_, mut text) = get(&format!("https://www.mp4upload.com/embed-{code}.html"), "https://www.mp4upload.com/")?;
    if hit(r"(?i)video removed|has left the building|file (was deleted|not found)", &text) { return Err(gone("Mp4upload")) }
    text += &unpack(&text);
    let mut src = find(r#"<video[^>]+src=["']([^"']+)"#, &text);
    if src.is_empty() { src = find(r#"src\(?\s*:?\s*["'](https?://[^"']+\.mp4[^"']*)"#, &text) }
    out(&src, &title(&text), "https://www.mp4upload.com/")
}
fn vidmoly(code: &str) -> R<Film> {
    let (url, text) = get(&format!("https://vidmoly.org/embed-{code}.html"), "https://vidmoly.org/")?;
    let src = find(r#"sources\s*:\s*\[\s*\{\s*file\s*:\s*["']([^"']+)"#, &text);
    if src.is_empty() && hit(r"(?i)turnstile|captcha", &text) { return Err(E::msg(format!("Vidmoly chce captchy — {IN_ZEN}"))) }
    if src.is_empty() && hit(r"(?i)not found|deleted|removed|no longer", &text) { return Err(gone("Vidmoly")) }
    out(&src, &title(&text), &root(&url))
}
fn dood(code: &str) -> R<Film> {
    let (url, text) = get(&format!("https://playmogo.com/e/{code}"), "https://playmogo.com/")?;
    if hit(r"(?i)video not found|file not found|not found \|", &text) { return Err(gone("Dood")) }
    let no = || E::msg(format!("Dood nie oddał filmu — {IN_ZEN}"));
    let path = find(r#"["'](/pass_md5/[^"']+)"#, &text);
    if path.is_empty() { return Err(no()) }
    let mut base = get_with(&net::url_join(&url, &path), &url, None, &[("X-Requested-With", "XMLHttpRequest")])?.1.trim().to_string();
    if !base.starts_with("http") { return Err(no()) }
    if !base.contains("cloudflarestorage.") {
        // to samo dokleja odtwarzacz: 10 losowych znaków, token ze ścieżki i czas
        let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let rnd: String = (0..10).map(|_| abc[random() as usize % abc.len()] as char).collect();
        base += &format!("{rnd}?token={}&expiry={}", path.rsplit('/').next().unwrap_or(""), (unix() * 1000.0) as u64);
    }
    out(&base, &sub(r"\s*-\s*DoodStream$", &title(&text), ""), &root(&url))
}
fn dtube(code: &str) -> R<Film> {
    let info = json(&get(&format!("https://api.d.tube/videos/{code}"), "https://play.d.tube/")?.1)?;
    let src = js(&info, "video_url");
    let host = net::net_loc(src);
    // bywa, że podany jest nie ten serwer, na którym film leży
    for nas in [host.as_str(), "nas1.d.tube", "nas2.d.tube"] {
        let test = src.replace(&format!("//{host}/"), &format!("//{nas}/"));
        if !src.is_empty() && get(&test, "https://play.d.tube/").is_ok_and(|p| p.1.trim_start().starts_with("#EXTM3U")) { return out(&test, js(&info, "title"), "https://play.d.tube/") }
    }
    Err(gone("Dtube"))
}
fn resolver(key: &str, code: &str) -> Option<R<Film>> {
    Some(match key { "vidara" => vidara(code), "lulu" => lulu(code, &get), "streamcash" => streamcash(code), "yourupload" => yourupload(code), "mp4upload" => mp4upload(code), "vidmoly" => vidmoly(code), "dood" => dood(code), "dtube" => dtube(code), _ => return None })
}

/// Przeglądarka z rozszerzeniem (server.rs).
pub trait Browser: Send + Sync {
    fn on(&self) -> bool;
    fn wait_on(&self) -> bool;
    fn page(&self, url: &str) -> Page;
    fn local(&self, url: &str) -> String;
}
/// Jak resolve, ale stronę i film czyta za mnie przeglądarka. Adres w wyniku jest lokalny.
pub fn resolve_via(vid: &str, stream: Option<&Film>, b: &dyn Browser) -> R<Film> {
    let name = site(vid).unwrap_or(OTHER);
    if !b.wait_on() { return Err(E::msg(format!("{name} wpuszcza tylko przeglądarkę — włącz przeglądarkę z rozszerzeniem MegaBypass"))) }
    let list = |u: &str| b.page(u).map(|p| p.1.trim_start().starts_with("#EXTM3U"));
    let (mut film, mut why) = (None, None);
    if is_via(vid) && key_of(vid) == "lulu" {
        match lulu(code_of(vid), &|u, _| b.page(u)).and_then(|f| list(&f.url).map(|ok| ok.then_some(f))) {
            Ok(f) => film = f,
            Err(e @ E::Gone(_)) => return Err(e),
            Err(e) => why = Some(e),
        }
    }
    if let (None, Some(s)) = (&film, stream) {
        match list(&s.url) { Ok(true) => film = Some(s.clone()), Ok(false) => {} Err(e) => why = why.or(Some(e)) }
    }
    match (film, why) {
        (Some(f), _) => Ok(Film { url: b.local(&f.url), ..f }),
        (None, Some(e @ E::Msg(_))) => Err(e),
        _ => Err(E::msg(format!("{name} nie oddało filmu — {IN_ZEN}"))),
    }
}
/// Id zadania -> film dla yt-dlp. Adresy szybko wygasają, więc pytam tuż przed pobraniem.
/// stream: adres złapany w przeglądarce; jedyna droga dla stron z "play" i spoza listy, dla reszty zapas.
pub fn resolve(vid: &str, stream: Option<&Film>) -> R<Film> {
    let (key, name) = (key_of(vid), site(vid).unwrap_or(OTHER));
    let r = match resolver(key, code_of(vid)) {
        None => Err(E::msg(format!("{name} oddaje film tylko w przeglądarce — {IN_ZEN}"))),
        Some(r) => r.map_err(|e| match e {
            E::Http(404 | 410) => gone(name),
            E::Http(400) if key == "dtube" => gone(name),
            E::Http(403 | 429 | 503) => E::msg(format!("{name} nie wpuściło aplikacji — {IN_ZEN}")),
            E::Damaged(_) => E::msg(format!("{name} coś zmieniło u siebie — trzeba poprawić MegaBypass (albo {IN_ZEN})")),
            e => e,
        }),
    };
    match (r, stream) { (Err(_), Some(s)) => Ok(s.clone()), (r, _) => r }
}
