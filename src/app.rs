//! Część programu bez okna: ustawienia, języki, polecenia z panelu. Okno jest w window.rs.
use crate::{films::{self, root, Films}, hosts::{self, Browser}, mega::{Engine, Refill}, pages::Pages, proxy::{self, Tester}, recap::Recap, server::Links, slow::Slow, thumbs, update::{self, Updater, VERSION}, util::*, web::{self, Web}, window::{self, Win}};
use include_dir::{include_dir, Dir};
use serde_json::{json, Map};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::Ordering::SeqCst}};

pub const APP_NAME: &str = "MegaBypass by Yasaiek";
pub const APP_ID: &str = "MegaBypassSowka"; // nazwa z pierwszych wersji zostaje: od niej zależy folder z danymi i autostart
pub static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/MegaBypass");
static LANGS: Dir = include_dir!("$CARGO_MANIFEST_DIR/jezyki");

pub fn data_dir() -> PathBuf {
    let p = std::env::var_os("MEGABYPASS_DATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Sowka").join(APP_ID));
    let _ = std::fs::create_dir_all(&p);
    p
}

// ------------------------------------------------------------------ ustawienia
pub struct Settings { path: PathBuf, v: Mutex<Map<String, J>> }
impl Settings {
    fn new(data: &Path) -> Settings {
        let J::Object(mut v) = json!({"folder": "", "total": 0, "clip": false, "autostart": false, "tray": true, "sort": true, "askName": false, "pick": false, "parallel": "auto", "films": "2", "forget": false, "thumbs": true, "bypass": true, "proxyAuto": true, "pageAuto": true, "cdaFolder": "", "anime": false, "animeName": "",
            "filmFormat": "mp4", "filmQuality": "best", "filmRate": "best", "animeStart": {}, "animeSeen": {}, "links": "", "queue": [], "queueRun": false, "win": "", "theme": "megabypass", "deco": true, "lang": "auto",
            "smartproxy": false, "update": true, "lastVersion": "", "webOk": false, "sites": null, "delMode": "all", "delExt": "txt,url,lnk,html,nfo"}) else { unreachable!() };
        let path = data.join("ustawienia.json");
        if let Some(J::Object(old)) = load_json(&path) { v.extend(old) }
        Settings { path, v: Mutex::new(v) }
    }
    pub fn all(&self) -> J { J::Object(lock(&self.v).clone()) }
    pub fn on(&self, k: &str) -> bool { lock(&self.v).get(k).is_some_and(|v| jb(&json!({"x": v}), "x")) }
    pub fn text(&self, k: &str) -> String { lock(&self.v).get(k).and_then(J::as_str).unwrap_or("").into() }
    pub fn update(&self, new: Map<String, J>) {
        let mut v = lock(&self.v);
        v.extend(new);
        let _ = save(&self.path, &serde_json::to_string_pretty(&*v).unwrap_or_default());
    }
    pub fn set(&self, k: &str, v: J) { self.update(Map::from_iter([(k.to_string(), v)])) }
}

// ------------------------------------------------------------------ języki
/// Tłumaczenia z folderu jezyki; kluczem jest polski tekst (tak samo jak w panelu, jezyk.js).
fn choose_lang(want: &str) -> (String, J) {
    const CODES: [&str; 12] = ["pl", "en", "de", "fr", "es", "it", "pt", "ru", "uk", "tr", "ja", "zh"];
    let mut buf = [0u16; 85];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut buf) }.max(1) as usize - 1;
    let system = String::from_utf16_lossy(&buf[..n]).to_lowercase();
    let code = CODES.iter().find(|c| **c == want).or_else(|| CODES.iter().find(|c| system.split('-').next() == Some(**c))).unwrap_or(&"en");
    let dict = LANGS.get_file(format!("{code}.json")).and_then(|f| serde_json::from_slice(f.contents()).ok()).filter(|_| *code != "pl").unwrap_or(json!({}));
    (code.to_string(), dict)
}

// ------------------------------------------------------------------ start z Windows
fn set_autostart(on: bool) -> std::io::Result<()> {
    let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on { return key.set_value(APP_ID, &format!("\"{}\" --tray", std::env::current_exe()?.display())) }
    match key.delete_value(APP_ID) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), r => r }
}

pub struct Core { pub settings: Arc<Settings>, pub data: PathBuf, pub mega: Arc<Engine>, pub films: Arc<Films>, pub links: Arc<Links>, pub proxy: Arc<Tester>, pub web: Arc<Web>, pub pages: Arc<Pages>, pub recap: Arc<Recap>, pub updater: Arc<Updater>, pub hidden_start: bool, pub want_update: std::sync::atomic::AtomicBool, updated_from: Mutex<String>, lang: Mutex<(String, J)> }

pub fn emit(kind: &str, data: J) { window::event(kind, data) }

impl Core {
    pub fn new(data: PathBuf, hidden_start: bool, port: u16) -> Arc<Core> {
        let settings = Arc::new(Settings::new(&data));
        let downloads = window::downloads_dir();
        // adres serwera mega można podmienić tylko w wersji testowej
        let api = if cfg!(debug_assertions) { std::env::var("MEGABYPASS_API").ok() } else { None }.unwrap_or("https://g.api.mega.co.nz/cs".into());
        let mega = Engine::new(&api, data.clone(), downloads.clone(), films::episode_of);
        mega.proxy_ok.store(settings.on("smartproxy"), SeqCst);
        if !data.join("smartproxy.txt").exists() { let old = proxy::old_list(); if !old.is_empty() { mega.set_proxies(&old); } }
        // przed aktualizacją zapisuję, co wstrzymał człowiek: reszta wraca sama
        let held = settings.text("held");
        if !held.is_empty() { settings.set("held", json!("")) }
        if held.contains("mega") { mega.pause() }
        let links = Links::start(port, settings.clone(), Box::new(emit));
        let films = Films::new(&data, downloads, links.clone(), held.contains("films"));
        let recap = Recap::new(&data, Box::new(|s| emit("recap", s)));
        let _ = mega.recap.set(recap.clone());
        let _ = films.recap.set(recap.clone());
        let (m, f, r) = (mega.clone(), films.clone(), recap.clone());
        spawn(move || loop { nap(1.0); r.tick(!m.empty() || f.going(), m.busy() || f.going() && !f.paused()) });
        let slow = Slow::new();
        for s in [&mega.slow, &films.slow] { let w = slow.clone(); let _ = s.set(Box::new(move |id| w.why(id))); }
        let (m, f) = (mega.clone(), films.clone());
        slow.start(move || m.active().into_iter().chain(f.active()).collect());
        let updater = Updater::new(data.join("aktualizacja"), Box::new(|s| window::run(move |w| w.update_state(s))));
        let lang = choose_lang(&settings.text("lang"));
        *mega.lang.write().unwrap() = lang.0.clone();
        let proxy = Tester::new(&data, mega.clone());
        let (t, u, set) = (proxy.clone(), proxy.clone(), settings.clone());
        // tylko gdy użytkownik pozwolił dopisywać proxy bez pytania
        let _ = mega.refill.set(Refill { start: Box::new(move |link| set.on("proxyAuto") && t.refill(link)), on: Box::new(move || u.running()) });
        let web = Web::new(&data);
        let pages = Pages::new(&data, web.clone());
        mega.run();
        let core = Arc::new(Core { proxy, web, pages, recap, settings, data, mega, films, links, updater, hidden_start, want_update: Default::default(), updated_from: Default::default(), lang: Mutex::new(lang) });
        core.set_parallel();
        core
    }
    /// Tekst w wybranym języku.
    pub fn tr(&self, text: &str) -> String { lock(&self.lang).1.get(text).and_then(J::as_str).unwrap_or(text).into() }
    pub fn close(&self) { self.proxy.keep(); self.proxy.stop(); self.pages.stop(); self.pages.save(); self.web.close(); self.films.close(); self.links.close(); self.mega.close(); self.recap.save() }
    /// Przed instalacją nowej wersji wszystko staje i zapisuje postęp. Zwraca, co było już wstrzymane.
    pub fn hold(&self) -> (bool, bool) {
        let was = (self.mega.paused(), self.films.paused());
        self.settings.set("held", json!(format!("{} {}", if was.0 { "mega" } else { "" }, if was.1 { "films" } else { "" })));
        if !self.idle() { emit("log", json!({"type": "info", "text": "wstrzymuję pobieranie na czas aktualizacji"})) }
        self.proxy.keep();
        std::thread::scope(|s| { s.spawn(|| self.films.hold()); self.mega.hold() });
        was
    }
    /// Aktualizacja się nie zaczęła: wraca wszystko, co szło wcześniej.
    pub fn release(&self, was: (bool, bool)) {
        self.settings.set("held", json!(""));
        self.mega.unhold(was.0);
        self.films.pause(was.1);
    }
    pub fn idle(&self) -> bool { !self.mega.busy() && self.films.empty() && !self.proxy.running() && !self.web.running() && !self.pages.running() && !self.web.open.load(SeqCst) }

    /// Porządki zaraz po starcie zwykłej kopii.
    pub fn started(&self) {
        films::update_ytdlp();
        let last = self.settings.text("lastVersion");
        if last != VERSION { self.settings.set("lastVersion", json!(VERSION)); *lock(&self.updated_from) = last }
        self.updater.clean();
        if self.settings.on("autostart") { let _ = set_autostart(true); } // program mógł zmienić miejsce, np. po instalacji
        if self.updater.can_install { // przeglądarka z wersji 1.x: same pliki tymczasowe, zajmowały setki MB
            for d in ["QtWebEngine", "cache", "miniatury"] { crate::sort::delete_tree(&self.data.join(d).to_string_lossy()) }
        }
    }
    pub fn save_settings(&self, values: &J) {
        let before = self.settings.on("autostart");
        let mut v = values.as_object().cloned().unwrap_or_default();
        for k in ["hiddenStart", "updatedFrom", "version", "lastVersion", "win", "held"] { v.remove(k); }
        self.settings.update(v);
        self.mega.proxy_ok.store(self.settings.on("smartproxy"), SeqCst);
        self.set_parallel();
        let now = self.settings.on("autostart");
        if now != before { if let Err(e) = set_autostart(now) { emit("log", json!({"type": "err", "text": format!("autostart: {}", io_text(&e))})) } }
    }

    /// Ile naraz: "auto" albo liczba plików z mega, osobno filmy ze stron.
    fn set_parallel(&self) {
        self.mega.limit.store(self.settings.text("parallel").parse::<usize>().map_or(0, |n| n.clamp(1, crate::mega::TOP)), SeqCst);
        self.films.set_max(self.settings.text("films").parse().unwrap_or(films::MAX));
    }

    /// Polecenie z panelu. Szybkie odpowiadają od razu, reszta idzie w osobnym wątku.
    pub fn call(self: &Arc<Self>, w: &Win, from: window::Page, id: i64, method: &str, a: J) {
        let ok = || json!({"ok": true});
        let me = self.clone();
        let later = |work: Box<dyn FnOnce() -> J + Send>| { spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| json!({"__error": "błąd w programie"}));
            window::reply(from, id, r);
        }); };
        let now = match method {
            "settingsGet" => {
                let mut o = a["defaults"].as_object().cloned().unwrap_or_default();
                if let J::Object(v) = self.settings.all() { o.extend(v) }
                o.insert("hiddenStart".into(), json!(self.hidden_start));
                o.insert("updatedFrom".into(), json!(*lock(&self.updated_from)));
                o.insert("version".into(), json!(self.updater.state()["version"]));
                J::Object(o)
            }
            "settingsSet" => { self.save_settings(&a["values"]); ok() }
            "update" => {
                match js(&a, "do") {
                    "check" => self.updater.check(self.settings.on("update")),
                    "install" => { // sam kliknął: pobierz, jeśli trzeba, i zainstaluj
                        self.want_update.store(true, SeqCst);
                        // także wtedy, gdy jakaś już czeka: przez ten czas mogła wyjść nowsza. Instalacja rusza z update_state (window.rs)
                        if !self.updater.can_install { window::open(&format!("https://github.com/{}/releases/latest", update::REPO)) }
                        else { self.updater.check(true) }
                    }
                    "try" if cfg!(debug_assertions) => window::run(|w| w.update_now()), // testy: bez prawdziwego instalatora
                    _ => {}
                }
                self.updater.state()
            }
            "lang" => {
                let l = choose_lang(js(&a, "code"));
                *self.mega.lang.write().unwrap() = l.0.clone();
                *lock(&self.lang) = l.clone();
                w.retitle();
                json!({"code": l.0, "dict": l.1})
            }
            "bridge" => return later(Box::new(move || {
                let r = me.mega.request(if js(&a, "path").is_empty() { "/ping" } else { js(&a, "path") }, js(&a, "method"), js(&a, "body"));
                if js(&a, "path").starts_with("/reset") { me.recap.forget() }
                r
            })),
            "cdaAdd" => return later(Box::new(move || me.films.add(films::Add { url: js(&a, "url").into(), dir: js(&a, "dir").into(), series: js(&a, "series").into(), skip: jnums(&a, "skip"), stream: hosts::clean_stream(&a["stream"]), title: js(&a, "title").into(), num: ji(&a, "num"), start: ji(&a, "start"), fmt: js(&a, "fmt").into(), quality: js(&a, "quality").into() }))),
            "ytList" => return later(Box::new(move || films::playlist(js(&a, "url")))),
            "browserTake" => json!(self.links.take()),
            "episodes" => return later(Box::new(move || json!(me.films.episodes.take(js(&a, "dir"), js(&a, "series"), &jnums(&a, "skip"), if a.get("count").is_some() { ji(&a, "count").clamp(0, 5000) as usize } else { 1 }, jb(&a, "peek"), ji(&a, "start"))))),
            "gaps" => return later(Box::new(move || me.films.episodes.gaps(js(&a, "dir"), js(&a, "series"), ji(&a, "start"), &jnums(&a, "skip")))),
            "filmHint" => return later(Box::new(move || { // tytuł filmu i numer odcinka, na który wskazuje
                let (nums, series, mut title) = (jnums(&a, "nums"), js(&a, "series"), js(&a, "title").to_string());
                let hint = |t: &str| if t.is_empty() { 0 } else { films::episode_hint(t, series, &nums) };
                let mut num = hint(&title);
                if num == 0 && !js(&a, "url").is_empty() {
                    let name = hosts::name_of(js(&a, "url"));
                    num = hint(&name);
                    if num != 0 || title.is_empty() { title = name }
                }
                json!({"title": title, "num": num})
            })),
            "counts" => self.recap.counts(),
            "notify" => { if !w.active() { w.balloon(&js(&a, "text").chars().take(200).collect::<String>()) } ok() }
            "cdaState" => { let mut s = self.films.state(); s["zen"] = json!(self.links.on()); s["ext"] = self.links.extension(); s }
            "updNews" => return later(Box::new(move || me.updater.news())),
            "news" => json!({"en": include_str!("../CHANGELOG.md"), "pl": include_str!("../CHANGELOG.pl.md")}),
            "cdaPause" => return later(Box::new(move || me.films.pause(jb(&a, "on")))),
            "cdaHold" => return later(Box::new(move || me.films.hold_one(js(&a, "id"), jb(&a, "on")))),
            "cdaDrop" => return later(Box::new(move || me.films.drop_one(js(&a, "id")))),
            "cdaReset" => return later(Box::new(move || me.films.reset())),
            "recap" => { // podsumowanie pobierania
                match js(&a, "do") {
                    "busy" => self.recap.panel(jb(&a, "on")),
                    "fail" => self.recap.fail(js(&a, "key"), js(&a, "name"), js(&a, "why"), ""),
                    "again" => self.recap.again(js(&a, "key")),
                    "close" => if self.recap.close(a["end"].as_f64().unwrap_or(0.0)) && self.want_update.load(SeqCst) && self.updater.is() == "ready" { self.updater.check(true) }, // kliknął aktualizację, a ona czekała
                    _ => {}
                }
                self.recap.state()
            }
            "proxyInfo" => self.proxy.config(),
            "proxySave" => self.proxy.remember(&a),
            "proxyFiles" => { let t = self.tr("Listy proxy"); return window::run(move |w| { let r = w.pick_files(from, &t); window::reply(from, id, r.map_or(J::Null, |p| proxy::read_files(&p))) }) }
            "proxyStart" => self.proxy.start(&a),
            "proxyStop" => { self.proxy.stop(); ok() }
            "proxyState" => self.proxy.state(),
            "proxyRows" => self.proxy.rows(ji(&a, "run") as u64, ji(&a, "from") as usize),
            "proxyApply" => return later(Box::new(move || me.proxy.apply())),
            "proxyLines" => json!(self.proxy.good().join("\n")),
            "pageStart" => self.pages.start(&a),
            "pageStop" => { self.pages.stop(); ok() }
            "pageState" => self.pages.state(),
            "pageApply" => self.pages.apply(),
            "pageLines" => json!(self.pages.lines()),
            "proxyTester" => { window::run(|w| w.show_tester()); ok() }
            "proxyUrl" => return later(Box::new(move || match crate::net::open(js(&a, "url"), &[], None, 20.0).and_then(|(_, mut r)| Ok(r.read_all(5_000_000)?)) { Ok(b) => json!({"ok": true, "text": String::from_utf8_lossy(&b)}), Err(e) => json!({"ok": false, "error": e.text()}) })),
            "megaSame" => self.mega.same_jobs(&a["links"]),
            "webState" => self.web.state(),
            "webSave" => { let r = self.web.remember(&a); if jb(&a, "mask") { let w = self.web.clone(); spawn(move || w.learn_all()) } r }
            "webTest" => self.web.test(&a, &format!("{}\n{}", self.mega.proxy_lines(), a.get("shared").and_then(J::as_str).map_or_else(|| js(&self.proxy.config(), "proxies").to_string(), String::from))),
            "webStop" => { self.web.stop(); ok() }
            "webForget" => self.web.forget(js(&a, "what")),
            "webPick" => {
                let r = self.web.pick(js(&a, "id"));
                if jb(&r, "ok") && self.web.open.load(SeqCst) {
                    w.site_do("hush");
                    let web = self.web.clone();
                    let turn = web.turn();
                    let go = move || window::run(move |w| if w.core_web().turn() == turn { w.site_do("again") }); // liczy się tylko ostatnie kliknięcie
                    if web.unknown().is_none() { go() } else { spawn(move || { web.learn(); go() }) }
                }
                r
            }
            "webOpen" => { // okno ze stroną powstaje w wątku okna, ale poza tym wywołaniem: ma własną pętlę komunikatów
                let Some(url) = web::address(js(&a, "url")) else { return window::reply(from, id, json!({"ok": false, "error": "zły adres"})) };
                if !self.settings.on("webOk") { return window::reply(from, id, json!({"ok": false, "error": "najpierw zaakceptuj ryzyko"})) }
                if !self.web.ready() { let r = self.web.pick(""); if !jb(&r, "ok") { return window::reply(from, id, r) } }
                let go = move || window::run(move |w| { let r = w.site_open(&url); window::reply(from, id, match r { Ok(()) => json!({"ok": true, "url": url}), Err(e) => json!({"ok": false, "error": e}) }) });
                if self.web.open.load(SeqCst) || self.web.unknown().is_none() { return go() }
                let web = self.web.clone();
                return spawn(move || { web.learn(); go() })
            }
            "webDo" => { w.site_do(js(&a, "what")); ok() }
            "webPlace" => { let n = |k: &str| ji(&a, k) as i32; w.site_place(jb(&a, "on"), [n("x"), n("y"), n("w"), n("h")]); ok() }
            "saveText" => { let text = js(&a, "text").to_string(); return window::run(move |w| { let r = w.save_as(from, if js(&a, "name").is_empty() { "proxy_dzialajace.txt" } else { js(&a, "name") }).map(|p| match std::fs::write(&p, &text) { Ok(()) => json!({"ok": true, "path": p}), Err(e) => json!({"ok": false, "error": io_text(&e)}) }); window::reply(from, id, r.unwrap_or(J::Null)) }) }
            "nav" => { let url = js(&a, "url"); if hit(r"(?i)^https?://", url) { w.browse(url); ok() } else { json!({"__error": "zły adres"}) } }
            "extract" => return w.extract(from, id, js(&a, "source")),
            "done" => { w.browse_idle(); ok() }
            "pickFolder" => { let (t, start) = (self.tr("Folder na pobrane pliki"), js(&a, "start").to_string()); return window::run(move |w| { let r = w.pick_folder(from, &t, &start); window::reply(from, id, json!(r)) }) }
            "openExternal" => { window::open(js(&a, "url")); ok() }
            "extensions" => { window::open_folder(&root().join("extensions")); ok() }
            "thumb" => return later(Box::new(move || json!({"url": thumbs::get(js(&a, "path"))}))),
            "browser" => { let on = if jb(&a, "toggle") { !w.browser_shown() } else { jb(&a, "show") }; w.show_browser(on); json!({"shown": on}) }
            "attention" => { w.attention(false); ok() }
            "askName" => { w.ask_name(jb(&a, "tell")); ok() }
            m => json!({"__error": format!("nieznana metoda {m}")}),
        };
        window::reply(from, id, now);
    }
}

// ------------------------------------------------------------------ pliki dla okna
fn mime(name: &str) -> &'static str {
    match ext_of(name).as_str() { "html" => "text/html; charset=utf-8", "js" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "json" => "application/json", "png" => "image/png", "jpg" | "jpeg" | "jfif" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "bmp" => "image/bmp", "avif" => "image/avif", "svg" => "image/svg+xml", "woff2" => "font/woff2", "mp3" => "audio/mpeg", "wav" => "audio/wav", _ => "application/octet-stream" }
}
/// Co panel widzi pod http://mb.localhost: swoje pliki, zdjęcia z dysku (/plik/) i miniatury (/mini/).
pub fn page_file(path: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = crate::net::unquote(path.trim_start_matches('/'));
    if let Some(n) = path.strip_prefix("mini/") { return thumbs::read(n.parse().ok()?).map(|b| (if b.starts_with(b"BM") { "image/bmp" } else { "image/jpeg" }, b)) }
    if let Some(f) = path.strip_prefix("plik/") {
        let kind = mime(f.trim_end_matches(".mctemp"));
        return (kind.starts_with("image/") && (1..40_000_000).contains(&file_size(f))).then(|| std::fs::read(f).ok().map(|b| (kind, b))).flatten();
    }
    UI.get_file(&path).map(|f| (mime(&path), f.contents().to_vec()))
}
