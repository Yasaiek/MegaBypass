//! Filmy z cda.pl, VK i stron z hosts.rs przez yt-dlp: zawsze bez proxy, w wybranej jakości i formacie. Do tego numery odcinków.
use crate::{convert as kw, hosts::{self, Browser, Film, IN_ZEN}, net::{E, R}, slow::Live, sort::{self as so, Counter}, util::*};
use serde_json::json;
use std::{collections::{HashMap, HashSet, VecDeque}, path::PathBuf, process::Stdio, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex, OnceLock}, time::{Duration, Instant}};

// ------------------------------------------------------------------ narzędzia obok programu
/// Folder, który widzi użytkownik: tam, gdzie leży program.
pub fn root() -> &'static PathBuf {
    static R: OnceLock<PathBuf> = OnceLock::new();
    R.get_or_init(|| std::env::var("MEGABYPASS_ROOT").map(PathBuf::from).ok().or_else(|| Some(std::env::current_exe().ok()?.parent()?.into())).unwrap_or_default())
}
pub fn own_tool(name: &str) -> PathBuf { root().join("tools").join(format!("{name}.exe")) }
/// yt-dlp / ffmpeg: dołączone do programu, z PATH albo z miejsca, gdzie wkłada je winget.
pub fn find_tool(name: &str) -> Option<String> {
    let (own, exe) = (own_tool(name), format!("{name}.exe"));
    let text = |p: PathBuf| p.is_file().then(|| p.to_string_lossy().into_owned());
    text(own).or_else(|| std::env::split_paths(&std::env::var_os("PATH")?).find_map(|d| text(d.join(&exe)))).or_else(|| {
        let winget = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft").join("WinGet");
        text(winget.join("Links").join(&exe)).or_else(|| {
            let packs = winget.join("Packages").to_string_lossy().into_owned();
            names(&packs).iter().filter(|n| n.to_lowercase().starts_with("yt-dlp")).flat_map(|n| so::collect(&join(&packs, n), false)).find(|f| base_name(f).eq_ignore_ascii_case(&exe))
        })
    })
}
fn tool(name: &str) -> String { find_tool(name).unwrap_or_else(|| name.into()) }
/// Strony ciągle się zmieniają, więc dołączony yt-dlp sam się odświeża (z oficjalnych wydań na GitHubie).
pub fn update_ytdlp() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let exe = own_tool("yt-dlp");
    let mut last = lock(&LAST);
    if !exe.is_file() || last.is_some_and(|t| t.elapsed().as_secs() < 3600) { return }
    *last = Some(Instant::now());
    spawn(move || { let mut c = hidden(&exe.to_string_lossy()); c.args(["--ignore-config", "-U"]); let _ = run(c, 300.0); });
}

// ------------------------------------------------------------------ odcinki
/// Numer odcinka z nazwy pliku albo -1.
pub fn episode_of(name: &str, series: &str) -> i64 {
    let s = sub(r"\[[^\]]*\]|\([^)]*\)", &split_ext(name).0.replace('_', " "), " ");
    let mut s = sub(r"\s+", &s, " ").trim().to_string();
    if s.to_lowercase().starts_with(&series.to_lowercase()) { s = s.chars().skip(series.chars().count()).collect::<String>().trim().into() } // liczba w samym tytule serii to nie numer odcinka
    [r"(?i)s\d{1,2}\s*e(\d{1,4})(?!\d)", r"(?i)(?<![^\W\d_])(?:odc(?:inek)?|ep(?:isode|izod)?|e)[\s.#-]*(\d{1,4})(?!\d)", r"(?:^|\s)-\s*(\d{1,4})(?:v\d)?(?=\s|$)", r"^(\d{1,4})$"]
        .iter().find_map(|p| cap(p, &s)).and_then(|m| m[1].parse().ok()).unwrap_or(-1)
}
/// Który z numerów nums zdradza tytuł filmu ("Kyoufu8 WEB HEVC" -> 8). 0, gdy żaden albo kilka.
pub fn episode_hint(text: &str, series: &str, nums: &[i64]) -> i64 {
    let n = episode_of(&format!("{text}.x"), series);
    if nums.contains(&n) { return n }
    let text = if series.is_empty() { text.into() } else { sub(&format!("(?i){}", escape(series)), text, " ") };
    let found: HashSet<i64> = all(r"(?<!\d)(\d{1,4})(?![\dpx])", &text).iter().filter_map(|m| m[1].parse().ok()).filter(|n| nums.contains(n)).collect();
    if found.len() == 1 { *found.iter().next().unwrap() } else { 0 }
}
/// Najwyższy odcinek w folderze + 1 albo od wybranego numeru, z pominięciem trwających.
#[derive(Default)]
pub struct Episodes { busy: Mutex<HashMap<(String, String), HashSet<i64>>> } // (folder, seria) -> numery nadane trwającym pobieraniom
impl Episodes {
    fn have(folder: &str, series: &str) -> HashSet<i64> { names(folder).iter().filter(|n| so::is_video(n)).map(|n| episode_of(n, series)).filter(|n| *n >= 0).collect() }
    fn taken(folder: &str, series: &str, num: i64) -> bool {
        let stem = format!("{series} odc. {num}.").to_lowercase();
        names(folder).iter().any(|n| n.to_lowercase().starts_with(&stem))
    }
    fn with<T>(&self, folder: &str, series: &str, f: impl FnOnce(&mut HashSet<i64>) -> T) -> T { f(lock(&self.busy).entry((path_key(folder), series.to_lowercase())).or_default()) }
    /// Puste foldery robocze = nic się tu nie pobiera, więc żaden numer nie jest zajęty.
    fn forget(folder: &str, busy: &mut HashSet<i64>) { if ["_pobieranie", "_pobieranie_cda"].iter().all(|d| names(&join(folder, d)).is_empty()) { busy.clear() } }
    pub fn release(&self, folder: &str, series: &str, num: i64) { self.with(folder, series, |b| { b.remove(&num); }) }
    pub fn reserve(&self, folder: &str, series: &str, num: i64) { self.with(folder, series, |b| { b.insert(num); }) }
    /// Czy film z tym numerem odcinka już tu leży (pod dowolną nazwą).
    pub fn present(folder: &str, series: &str, num: i64) -> bool { Self::taken(folder, series, num) || Self::have(folder, series).contains(&num) }
    /// Kolejne wolne numery; peek tylko podgląda, niczego nie rezerwuje.
    pub fn take(&self, folder: &str, series: &str, skip: &[i64], count: usize, peek: bool, start: i64) -> Vec<i64> {
        self.with(folder, series, |busy| {
            Self::forget(folder, busy);
            let c = Counter::new(Self::have(folder, series), start);
            let (mut n, mut out) = (c.first, vec![]);
            while out.len() < count {
                if !busy.contains(&n) && !skip.contains(&n) && !Self::taken(folder, series, n) { out.push(n) }
                n = c.over(n + 1);
            }
            if !peek { busy.extend(&out) }
            out
        })
    }
    /// Brakujące odcinki między pierwszym a ostatnim w folderze (od wybranego numeru, bez właśnie pobieranych) oraz następny.
    pub fn gaps(&self, folder: &str, series: &str, start: i64, skip: &[i64]) -> J {
        let have = Self::have(folder, series);
        let mut busy: Vec<i64> = self.with(folder, series, |b| { Self::forget(folder, b); b.iter().copied().collect() });
        busy.sort();
        let mine = || have.iter().copied().filter(|n| *n >= start);
        let missing: Vec<i64> = match (mine().min(), mine().max()) { (Some(a), Some(b)) => (a..b).filter(|n| !have.contains(n) && !busy.contains(n)).collect(), _ => vec![] };
        let mut all: Vec<i64> = have.iter().copied().collect();
        all.sort();
        json!({"missing": missing, "have": all, "busy": busy, "next": self.take(folder, series, skip, 1, true, start)[0]})
    }
}

// ------------------------------------------------------------------ kolejka
pub const MAX: usize = 2; // ile filmów naraz, gdy nikt nie wybrał inaczej
const HELP: &str = "zainstaluj w PowerShell:  winget install yt-dlp.yt-dlp";

#[derive(Default)]
struct M { name: String, named: bool, title: String, stream: Option<Film>, run: bool, parts: HashMap<String, (i64, i64)>, speed: f64, conv: Option<i64>, left: Option<i64>, will: i64, pid: u32, stop: bool, held: bool, out: String }
struct Job { id: String, vid: String, fmt: String, quality: String, url: String, dir: String, series: String, num: i64, m: Mutex<M> }
impl Job {
    fn tmp(&self) -> String { join(&join(&self.dir, "_pobieranie_cda"), &self.id) }
    fn stopped(&self) -> bool { lock(&self.m).stop }
    fn started(&self, pid: u32) {
        let late = { let mut m = lock(&self.m); m.pid = pid; m.stop };
        if late { kill_tree(pid) } // pauza albo reset w chwili startu
    }
}
#[derive(Default)]
struct S { jobs: Vec<Arc<Job>>, finished: VecDeque<J>, seq: i64, done: i64, paused: bool, closing: bool }
#[derive(Default)]
pub struct Add { pub url: String, pub dir: String, pub series: String, pub skip: Vec<i64>, pub stream: Option<Film>, pub title: String, pub num: i64, pub start: i64, pub fmt: String, pub quality: String }
pub struct Films { max: AtomicUsize, browser: Arc<dyn Browser>, pub episodes: Episodes, s: Mutex<S>, path: PathBuf, downloads: String, pub slow: OnceLock<Box<dyn Fn(&str) -> String + Send + Sync>>, adding: Mutex<()>, resetting: AtomicBool, pub recap: OnceLock<Arc<crate::recap::Recap>> }

pub fn site(vid: &str) -> &'static str { if vid.starts_with("vk") { "VK" } else { hosts::site(vid).unwrap_or("CDA") } }
/// Link -> (id, adres dla yt-dlp). Id z VK zaczyna się od "vk", z CDA od cyfry, reszta np. "dood-kod".
pub fn parse(url: &str) -> Option<(String, String)> {
    let url = hosts::unescape(url.trim());
    if let Some(m) = cap(r"(?i)cda\.pl/(?:video|[0-9]+x[0-9]+)/([0-9][0-9a-z]*)", &url) { let c = m[1].to_lowercase(); return Some((c.clone(), format!("https://www.cda.pl/video/{c}"))) }
    if let Some((key, code)) = hosts::parse(&url) { // wielkość liter w kodzie filmu ma znaczenie
        return Some((format!("{key}-{code}"), if key == "yt" { format!("https://www.youtube.com/watch?v={code}") } else { url }));
    }
    if !hit(r"(?i)^https?://(?:[\w-]+\.)?(?:vk\.com|vk\.ru|vkvideo\.ru)/", &url) { return None }
    let vid = if hit(r"(?i)/video_ext\.php\?", &url) { // osadzony player: yt-dlp go nie czyta, więc idę na zwykłą stronę tego samego filmu
        format!("{}_{}", cap(r"[?&]oid=(-?\d+)", &url)?[1], cap(r"[?&]id=(\d+)", &url)?[1])
    } else { cap(r"(?i)[/=](?:video|clip)(-?\d+_\d+)", &url)?[1].clone() };
    let key = cap(r"(?i)[?&]list=((?:ln-)?[0-9a-z]+)", &url).map_or(String::new(), |k| format!("?list={}", k[1])); // klucz do filmu niepublicznego
    Some((format!("vk{vid}"), format!("https://vk.com/video{vid}{key}")))
}
/// Ten sam film w innym formacie to osobne zadanie.
fn job_id(vid: &str, fmt: &str, quality: &str) -> String { if (fmt, quality) == ("mp4", "best") { vid.into() } else { format!("{vid}~{fmt}-{quality}") } }

impl Films {
    pub fn new(data: &std::path::Path, downloads: String, browser: Arc<dyn Browser>, paused: bool) -> Arc<Films> {
        let f = Arc::new(Films { max: AtomicUsize::new(MAX), browser, episodes: Default::default(), s: Default::default(), path: data.join("cda_kolejka.json"), downloads, slow: OnceLock::new(), adding: Mutex::new(()), resetting: AtomicBool::new(false), recap: OnceLock::new() });
        for j in load_json(&f.path).as_ref().and_then(J::as_array).into_iter().flatten() { // niedokończone z poprzedniego razu
            if js(j, "id").is_empty() || js(j, "url").is_empty() || js(j, "dir").is_empty() { continue }
            let job = f.push(js(j, "id"), js(j, "url"), js(j, "dir"), js(j, "series"), ji(j, "num"), hosts::clean_stream(&j["stream"]), js(j, "title"), js(j, "fmt"), js(j, "quality"));
            lock(&job.m).held = jb(j, "held");
            if !js(j, "series").is_empty() { f.episodes.reserve(js(j, "dir"), js(j, "series"), ji(j, "num")) }
        }
        lock(&f.s).paused = paused;
        f.pump();
        f
    }
    #[allow(clippy::too_many_arguments)]
    fn push(&self, vid: &str, url: &str, dir: &str, series: &str, num: i64, stream: Option<Film>, title: &str, fmt: &str, quality: &str) -> Arc<Job> {
        let vid = vid.split('~').next().unwrap_or("");
        let (fmt, quality) = kw::clean(fmt, quality);
        let name = if !series.is_empty() { format!("{series} odc. {num}") } else if !title.is_empty() { title.into() } else { format!("film z {} {}", site(vid), sub(r"^(vk|[a-z][a-z0-9]*-)", vid, "")) };
        let j = Arc::new(Job { id: job_id(vid, &fmt, &quality), vid: vid.into(), fmt, quality, url: url.into(), dir: dir.into(), series: series.into(), num,
            m: Mutex::new(M { name, named: !series.is_empty() || !title.is_empty(), title: title.into(), stream, ..Default::default() }) }); // named = false: jeszcze nie wiem, co to za film
        lock(&self.s).jobs.push(j.clone());
        j
    }
    fn save(&self) {
        let rows: Vec<J> = lock(&self.s).jobs.iter().map(|j| {
            let m = lock(&j.m);
            json!({"id": j.id, "url": j.url, "dir": j.dir, "series": j.series, "num": j.num, "stream": m.stream.as_ref().map(Film::json), "title": m.title, "fmt": j.fmt, "quality": j.quality, "held": m.held})
        }).collect();
        let _ = save(&self.path, &J::Array(rows).to_string());
    }
    /// num: numer odcinka, gdy link naprawia wcześniejszy, nieudany (0 = następny wolny).
    /// stream: adres filmu złapany w przeglądarce, title: tytuł karty, gdy strona nie poda własnego.
    pub fn add(self: &Arc<Self>, a: Add) -> J {
        let bad = |s: String| json!({"ok": false, "error": s});
        let Some((vid, page)) = parse(&a.url).or_else(|| a.stream.as_ref().map(|s| (hosts::other_id(&a.url, &s.url), a.url.clone()))) else { return bad("nie znam tej strony z filmami".into()) };
        let (fmt, quality) = kw::clean(&a.fmt, &a.quality);
        let id = job_id(&vid, &fmt, &quality);
        if find_tool("yt-dlp").is_none() { return bad(format!("brakuje yt-dlp — {HELP}")) }
        if find_tool("ffmpeg").is_none() { return bad(format!("brakuje ffmpeg (łączy obraz z dźwiękiem) — {HELP}")) }
        let dir = norm(&if a.dir.is_empty() { join(&self.downloads, site(&vid)) } else { a.dir.clone() });
        if !is_abs(&dir) { return bad(format!("folder musi być pełną ścieżką: {dir}")) }
        if let Err(e) = std::fs::create_dir_all(&dir) { return bad(format!("nie mogę utworzyć folderu {dir} ({})", io_text(&e))) }
        let _one = lock(&self.adding);
        let known = lock(&self.s).jobs.iter().find(|j| j.id == id).cloned();
        let job = match known {
            Some(j) => {
                let fresh = { let mut m = lock(&j.m); let f = a.stream.is_some() && m.stream != a.stream; if f { m.stream = a.stream } f }; // świeższy adres z przeglądarki
                if fresh { self.save() }
                j
            }
            None => {
                let num = if a.series.is_empty() { 0 } else if a.num != 0 {
                    if Episodes::present(&dir, &a.series, a.num) { return json!({"ok": false, "error": format!("{} odc. {} już jest w folderze, więc nic nie zmieniam", a.series, a.num), "have": true}) }
                    self.episodes.reserve(&dir, &a.series, a.num);
                    a.num
                } else { self.episodes.take(&dir, &a.series, &a.skip, 1, false, a.start)[0] };
                let title: String = sub(r"\s+", &a.title, " ").trim().chars().take(200).collect();
                let j = self.push(&vid, &page, &dir, &a.series, num, a.stream, &title, &fmt, &quality);
                if !a.series.is_empty() { let _ = std::fs::create_dir_all(j.tmp()); }
                self.save();
                j
            }
        };
        let name = if job.series.is_empty() { String::new() } else { lock(&job.m).name.clone() };
        self.pump();
        json!({"ok": true, "id": id, "dir": job.dir, "name": name, "num": job.num})
    }
    /// Ile filmów naraz. Te, które już idą, dokończą się.
    pub fn set_max(self: &Arc<Self>, n: usize) { if self.max.swap(n.clamp(1, 4), SeqCst) != n { self.pump() } }
    fn pump(self: &Arc<Self>) {
        let s = lock(&self.s);
        if s.paused || s.closing || self.resetting.load(SeqCst) { return }
        let mut free = self.max.load(SeqCst).saturating_sub(s.jobs.iter().filter(|j| lock(&j.m).run).count());
        for j in &s.jobs {
            if free == 0 { break }
            let mut m = lock(&j.m);
            if m.run || m.held { continue }
            (m.run, m.stop, m.speed) = (true, false, 0.0);
            free -= 1;
            let (me, j) = (self.clone(), j.clone());
            spawn(move || me.work(&j));
        }
    }

    /// Jedno podejście yt-dlp -> (kod wyjścia, gotowy plik). via: film czyta przeglądarka, a ja biorę go od niej.
    fn load(&self, job: &Job, via: bool, log: &mut VecDeque<String>) -> R<(i32, String)> {
        let tmp = job.tmp();
        let ready = join(&tmp, "pobrane.txt"); // film już ściągnięty, została sama zamiana formatu
        if let Some(p) = std::fs::read_to_string(&ready).ok().filter(|p| is_file(p)) { return Ok((0, p)) }
        let own = hosts::is_own(&job.vid);
        let known = if own { None } else { hosts::site(&job.vid) };
        let (mut url, mut extra, mut out) = (job.url.clone(), Vec::<String>::new(), "%(title)s [%(id)s].%(ext)s".to_string());
        let mut more = |v: &[&str]| extra.extend(v.iter().map(|s| s.to_string()));
        if own {
            out = "%(title)s.%(ext)s".into();
            let deno = find_tool("deno").map_or("node".into(), |d| format!("deno:{d}")); // YouTube bez silnika JavaScript oddaje tylko część jakości
            more(&["--js-runtimes", &deno, "--match-filters", "!is_live"]);
            if kw::is_audio(&job.fmt) { // tytuł i wykonawca w pliku, bez opisu i adresu
                more(&["--embed-metadata", "--no-embed-chapters"]);
                for t in ["comment", "description", "synopsis", "purl"] { more(&["--parse-metadata", &format!(":(?P<meta_{t}>)")]) }
            }
        }
        if let Some(known) = known { // strona, której yt-dlp nie zna: adres filmu biorę sam, tuż przed pobraniem
            let (named, stream) = { let m = lock(&job.m); (m.named, m.stream.clone()) };
            if !named && hosts::is_late(&job.vid) {
                let t = hosts::name_of(&job.url);
                if !t.is_empty() { let mut m = lock(&job.m); (m.title, m.name, m.named) = (t.clone(), t, true) }
            }
            let film = if via { hosts::resolve_via(&job.vid, stream.as_ref(), &*self.browser)? } else { hosts::resolve(&job.vid, stream.as_ref())? };
            url = film.url;
            let own_title = lock(&job.m).title.clone();
            let title = sub(r"(?i)\.(mp4|mkv|avi|mov|webm|m4v|ts)$", if film.title.is_empty() { &own_title } else { &film.title }, "");
            if !title.is_empty() && job.series.is_empty() { let mut m = lock(&job.m); (m.name, m.named) = (title.clone(), true) }
            // yt-dlp nie widzi tytułu, więc wpisuję go do nazwy pliku sam
            let safe = sub(r"\s+", &sub(r#"[<>:"/\\|?*$\x00-\x1f]+"#, &title, " "), " "); // "$NAZWA" yt-dlp zamieniłby na zmienną systemu
            let safe: String = safe.trim_matches([' ', '.', '~']).chars().take(90).collect();
            let safe = safe.trim_matches([' ', '.']);
            out = format!("{} [{}].%(ext)s", if safe.is_empty() { known } else { safe }.replace('%', "%%"), hosts::code_of(&job.vid));
            // film w kawałkach: po 4 naraz; brak kawałka = błąd, a nie dziurawy film
            more(&["--user-agent", if film.ua.is_empty() { crate::net::UA } else { &film.ua }, "-N", "4", "--abort-on-unavailable-fragments"]);
            if via { more(&["--socket-timeout", "130"]) } // wolny kawałek z przeglądarki to jeszcze nie błąd
            for (k, v) in [("Referer", &film.referer), ("Origin", &film.origin)] { if !v.is_empty() { more(&["--add-headers", &format!("{k}:{v}")]) } }
        }
        if job.stopped() { return Ok((1, String::new())) }
        let (r, w) = std::io::pipe()?;
        let mut c = hidden(&tool("yt-dlp"));
        c.args(["--ignore-config", "--no-playlist", "--no-warnings", "--encoding", "utf-8", "--proxy", "", "--ffmpeg-location", &tool("ffmpeg")]) // zawsze prosto, bez proxy (także systemowego)
            .args(kw::request(&job.fmt, &job.quality))
            .args(["--windows-filenames", "--trim-filenames", "120", "--no-mtime", "-P", &join(&tmp, "gotowe"), "-P", &format!("temp:{tmp}"), "-o", if job.series.is_empty() { &out } else { "film.%(ext)s" }])
            .args(&extra)
            .args(["--newline", "--progress", "--progress-template", "download:MBP|%(info.format_id)s|%(progress.downloaded_bytes|0)s|%(progress.total_bytes,progress.total_bytes_estimate|0)s|%(progress.speed|0)s",
                "--print", "before_dl:MBT|%(title)s", "--print", "after_move:MBF|%(filepath)s", "--", &url])
            .env("PYTHONUTF8", "1").stdout(Stdio::from(w.try_clone()?)).stderr(Stdio::from(w));
        let mut p = c.spawn()?;
        drop(c); // inaczej moja kopia rury nigdy by się nie zamknęła
        job.started(p.id());
        let mut path = String::new();
        for line in kw::lines(r) {
            let line = line.trim();
            if let Some(x) = line.strip_prefix("MBP|") {
                let f: Vec<&str> = x.split('|').collect();
                let n = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok());
                if let (Some(a), Some(b)) = (n(1), n(2)) { let mut m = lock(&job.m); m.parts.insert(f[0].into(), (a as i64, b as i64)); m.speed = n(3).unwrap_or(m.speed) }
            } else if let Some(x) = line.strip_prefix("MBT|") {
                if job.series.is_empty() && known.is_none() && !x.is_empty() { let mut m = lock(&job.m); (m.name, m.named) = (x.into(), true) }
            } else if let Some(x) = line.strip_prefix("MBF|") { path = x.into() } else if !line.is_empty() {
                log.push_back(line.into());
                if log.len() > 15 { log.pop_front(); }
            }
        }
        let mut code = p.wait()?.code().unwrap_or(1);
        if code == 0 && path.is_empty() {
            if own { return Err(E::msg("transmisja na żywo jeszcze trwa")) }
            code = 1;
        }
        if code == 0 && !job.stopped() { std::fs::write(&ready, &path)? }
        Ok((code, path))
    }
    /// Pobrany plik -> wybrany format. None, gdy ktoś w tym czasie wcisnął pauzę.
    fn convert(&self, job: &Job, src: &str) -> R<Option<String>> {
        let work = || -> R<Option<String>> {
            let info = kw::probe(src, &tool("ffprobe"))?;
            let Some(args) = kw::plan(&ext_of(src), &job.fmt, &job.quality, &info)? else { return Ok(Some(src.into())) };
            let dir = join(&job.tmp(), "zamiana");
            std::fs::create_dir_all(&dir)?;
            let out = join(&dir, &format!("{}.{}", split_ext(base_name(src)).0, job.fmt));
            { let mut m = lock(&job.m); (m.speed, m.conv, m.left, m.will) = (0.0, Some(0), None, 0) }
            let code = kw::convert(src, &out, &args, &tool("ffmpeg"), info.length, &|p| job.started(p), &|n, left, will| { let mut m = lock(&job.m); (m.conv, m.left, m.will) = (Some(n), left, will) })?;
            if job.stopped() { return Ok(None) }
            if code != 0 { return Err(E::msg("ffmpeg zakończył się błędem")) }
            Ok(Some(out))
        };
        let r = work();
        lock(&job.m).conv = None;
        r.or_else(|e| {
            if job.stopped() { return Ok(None) }
            let kept = self.deliver(job, src)?; // nie wyrzucam tego, co już się pobrało
            Err(E::msg(format!("nie udało się zamienić na {} ({}) — zostawiam oryginał: {kept}", job.fmt, e.text())))
        })
    }
    /// Gotowy plik z folderu roboczego na swoje miejsce; niczego nie nadpisuje.
    fn deliver(&self, job: &Job, src: &str) -> R<String> {
        let (stem, ext) = split_ext(base_name(src));
        let (mut n, mut num) = (1, job.num);
        loop {
            let name = if job.series.is_empty() { if n > 1 { format!("{stem} ({n}){ext}") } else { format!("{stem}{ext}") } } else {
                while Episodes::taken(&job.dir, &job.series, num) { num = self.episodes.take(&job.dir, &job.series, &[], 1, false, 0)[0] }
                let name = format!("{} odc. {num}", job.series);
                lock(&job.m).name = name.clone();
                name + ext
            };
            let dst = join(&job.dir, &name);
            match so::move_file(src, &dst) {
                Ok(()) => { if num != job.num { self.episodes.release(&job.dir, &job.series, num) } return Ok(dst) }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }
    /// Film w zwykłej postaci (mp4, najwyższa jakość), który leży już w folderze, a jego nazwa ma kod filmu.
    fn already(&self, job: &Job) -> Option<String> {
        if !job.series.is_empty() || job.id != job.vid || hosts::is_own(&job.vid) { return None }
        let code = if hosts::site(&job.vid).is_some() { hosts::code_of(&job.vid) } else { job.vid.trim_start_matches("vk") };
        let end = format!(" [{code}].mp4");
        names(&job.dir).iter().find(|n| n.ends_with(&end)).map(|n| join(&job.dir, n))
    }
    fn work(self: &Arc<Self>, job: &Arc<Job>) {
        let mut log = VecDeque::new();
        let mut via = hosts::is_via(&job.vid);
        let mut go = || -> R<(i32, String)> {
            if let Some(p) = self.already(job) { return Ok((0, p)) }
            let (mut code, mut path) = self.load(job, via, &mut log)?;
            if code != 0 && !via && !job.stopped() && lock(&job.m).stream.is_some() && self.browser.on() && log.iter().any(|l| hit(r"HTTP Error (401|403)", l)) {
                // adres działa w przeglądarce, a mnie serwer nie wpuszcza: niech pobierze ona
                log.clear();
                via = true;
                (code, path) = self.load(job, true, &mut log)?;
            }
            if code == 0 && !job.stopped() { if let Some(p) = self.convert(job, &path)? { path = self.deliver(job, &p)?; lock(&job.m).out = path.clone() } }
            Ok((code, path))
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut go)).unwrap_or_else(|_| Err(E::msg("błąd w programie")));
        let (ok, path, reason) = match r {
            Ok((c, p)) => (c == 0, p, String::new()),
            Err(E::Msg(s) | E::Gone(s)) => (false, String::new(), s),
            Err(E::Io(e)) if e.raw_os_error().is_none_or(|c| c >= 10000) => { log.push_back("ERROR: Connection".into()); (false, String::new(), String::new()) }
            Err(e) => { log.push_back(format!("ERROR: {}", e.text())); (false, String::new(), String::new()) }
        };
        let stop = {
            let mut m = lock(&job.m);
            (m.pid, m.speed) = (0, 0.0);
            if m.stop { m.run = false } // pauza: zostaje w kolejce, .part czeka na wznowienie
            m.stop
        };
        if !stop {
            let (name, named, caught) = { let m = lock(&job.m); (m.name.clone(), m.named, m.stream.is_some() && !hosts::is_own(&job.vid)) };
            let text = log.iter().cloned().collect::<Vec<_>>().join("\n");
            let error = if ok { String::new() } else if !reason.is_empty() { reason } else { why(&text, site(&job.vid), caught, via) };
            self.episodes.release(&job.dir, &job.series, job.num);
            if let Some(r) = self.recap.get() {
                if ok { r.again(&job.id); r.file(so::kind_of(&path), file_size(&path), site(&job.vid)); r.link() } else { r.fail(&job.id, &name, &error, site(&job.vid)) }
            }
            let mut s = lock(&self.s);
            if let Some(i) = s.jobs.iter().position(|j| Arc::ptr_eq(j, job)) {
                s.jobs.remove(i);
                s.seq += 1;
                s.done += ok as i64;
                let row = json!({"seq": s.seq, "id": job.id, "url": job.url, "name": name, "conv": job.fmt, "named": named, "ok": ok, "path": path, "size": if path.is_empty() { 0 } else { file_size(&path) }, "error": error, "retry": again(&error), "site": site(&job.vid)});
                s.finished.push_back(row);
                if s.finished.len() > 60 { s.finished.pop_front(); }
            }
            drop(s);
            self.save();
            self.clean(job);
        }
        self.pump();
    }
    fn clean(&self, job: &Job) { let t = job.tmp(); so::delete_tree(&t); so::rmdir(dir_name(&t)) }
    fn halt(&self) {
        let pids: Vec<u32> = lock(&self.s).jobs.iter().filter_map(|j| { let mut m = lock(&j.m); m.run.then(|| { m.stop = true; m.pid }) }).filter(|p| *p != 0).collect();
        for p in pids { kill_tree(p) }
    }
    pub fn pause(self: &Arc<Self>, on: bool) -> J {
        lock(&self.s).paused = on;
        if on { self.halt() } else { self.pump() }
        json!({"ok": true, "paused": on})
    }
    /// Zatrzymuje albo wznawia jeden film; to, co się pobrało, zostaje.
    pub fn hold_one(self: &Arc<Self>, id: &str, on: bool) -> J {
        let Some(j) = lock(&self.s).jobs.iter().find(|j| j.id == id).cloned() else { return json!({"ok": false, "error": "tego linku nie ma już w kolejce"}) };
        let pid = { let mut m = lock(&j.m); m.held = on; if on && m.run { m.stop = true; m.pid } else { 0 } };
        if pid != 0 { kill_tree(pid) }
        self.save();
        self.pump();
        json!({"ok": true})
    }
    /// Zatrzymuje jeden film i usuwa wszystko, co z niego zapisał.
    pub fn drop_one(self: &Arc<Self>, id: &str) -> J {
        let r = self.hold_one(id, true);
        if !jb(&r, "ok") { return r }
        let Some(j) = lock(&self.s).jobs.iter().find(|j| j.id == id).cloned() else { return json!({"ok": false, "error": "tego linku nie ma już w kolejce"}) };
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end && lock(&j.m).run { nap(0.05) }
        lock(&self.s).jobs.retain(|x| !Arc::ptr_eq(x, &j));
        self.save();
        if !j.series.is_empty() { self.episodes.release(&j.dir, &j.series, j.num) }
        let out = lock(&j.m).out.clone();
        let (had, mut left) = (!out.is_empty() && is_file(&out), 0);
        if had && so::remove(&out).is_err() { left += 1 }
        let _ = so::patient(|| if is_dir(&j.tmp()) { std::fs::remove_dir_all(j.tmp()) } else { Ok(()) });
        left += so::collect(&j.tmp(), true).len();
        so::rmdir(dir_name(&j.tmp()));
        self.pump();
        json!({"ok": true, "removed": (had && left == 0) as i64, "left": left})
    }
    pub fn paused(&self) -> bool { lock(&self.s).paused }
    /// Staje i czeka, aż yt-dlp puści pliki.
    pub fn hold(self: &Arc<Self>) {
        self.pause(true);
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end && lock(&self.s).jobs.iter().any(|j| lock(&j.m).run) { nap(0.05) }
    }
    pub fn reset(self: &Arc<Self>) -> J {
        self.resetting.store(true, SeqCst); // nic nowego nie rusza, dopóki sprzątam
        self.halt();
        let end = Instant::now() + Duration::from_secs(6);
        while Instant::now() < end && lock(&self.s).jobs.iter().any(|j| lock(&j.m).run) { nap(0.1) }
        let old = { let mut s = lock(&self.s); (s.done, s.paused) = (0, false); std::mem::take(&mut s.jobs) };
        self.save();
        for j in &old { if !j.series.is_empty() { self.episodes.release(&j.dir, &j.series, j.num) } self.clean(j) }
        self.resetting.store(false, SeqCst);
        self.pump();
        json!({"ok": true, "removed": old.len()})
    }
    /// Wyjście z aplikacji: kolejka jest zapisana, dokończy się przy następnym starcie.
    pub fn close(&self) { lock(&self.s).closing = true; self.halt() }
    pub fn empty(&self) -> bool { lock(&self.s).jobs.is_empty() }
    /// Coś jest w kolejce i nie zostało zatrzymane osobnym przyciskiem.
    pub fn going(&self) -> bool { lock(&self.s).jobs.iter().any(|j| !lock(&j.m).held) }
    /// Co się teraz naprawdę pobiera, dla slow.rs: bez czekających, zamiany formatu i łączenia gotowych części.
    pub fn active(&self) -> Vec<Live> {
        let s = lock(&self.s);
        if s.paused { return vec![] }
        s.jobs.iter().filter_map(|j| {
            let m = lock(&j.m);
            let (done, size) = m.parts.values().fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
            let id = format!("cda{}", j.id);
            (m.run && m.conv.is_none() && done > 0 && !(size > 0 && size <= done)).then(|| Live { id: id.clone(), group: id, done: done as u64, proxy: false })
        }).collect()
    }
    pub fn state(&self) -> J {
        let s = lock(&self.s);
        let items: Vec<J> = s.jobs.iter().map(|j| {
            let m = lock(&j.m);
            let (done, size) = m.parts.values().fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
            let id = format!("cda{}", j.id);
            json!({"name": m.name, "named": m.named, "done": done, "size": size, "speed": m.speed, "site": site(&j.vid), "conv": m.conv, "left": m.left, "will": m.will, "fmt": j.fmt,
                "slow": self.slow.get().map_or(String::new(), |f| f(&id)), "held": m.held, "state": if s.paused || m.held { "pause" } else if m.run { "run" } else { "wait" }, "id": id})
        }).collect();
        json!({"items": items, "finished": s.finished, "done": s.done, "paused": s.paused})
    }
}
/// Playlista z YouTube -> linki do filmów, po kolei.
pub fn playlist(url: &str) -> J {
    let bad = |s: &str| json!({"ok": false, "error": s});
    let Some(m) = cap(r"(?i)^https?://(?:(?:www|m|music)\.)?youtube\.com/(?:playlist|embed/videoseries)/?\?(?:\S*&)?list=([\w-]+)", url) else { return bad("to nie jest playlista z YouTube") };
    let mut c = hidden(&tool("yt-dlp"));
    c.args(["--ignore-config", "--no-warnings", "--encoding", "utf-8", "--proxy", "", "--flat-playlist", "--playlist-end", "1000", "--print", "MBL|%(id)s", "--", &format!("https://www.youtube.com/playlist?list={}", m[1])]);
    let Ok((_, out, _)) = run(c, 120.0) else { return bad("nie udało się odczytać playlisty") };
    let urls: Vec<String> = out.lines().filter_map(|x| cap(r"^MBL\|([\w-]{11})$", x.trim())).map(|m| format!("https://www.youtube.com/watch?v={}", m[1])).collect();
    json!({"ok": !urls.is_empty(), "error": if urls.is_empty() { "playlista jest pusta, prywatna albo już jej nie ma" } else { "" }, "urls": urls})
}
/// Co dalej z nieudanym: "zen" – spróbuję sam, gdy przeglądarka działa; "soon" – sam, za chwilę; "play" – film trzeba puścić
/// w przeglądarce; "" – ponawianie nic nie da (np. film skasowany).
fn again(error: &str) -> &'static str {
    if hit(r"włącz przeglądarkę|przez przeglądarkę przerwane", error) { "zen" } else if hit(r"problem z połączeniem|chwilowy kłopot|odświeżam yt-dlp", error) { "soon" } else if error.contains(IN_ZEN) { "play" } else { "" }
}
/// Błąd yt-dlp po ludzku.
pub fn why(text: &str, site: &str, caught: bool, via: bool) -> String {
    if via && hit(r"HTTP Error (502|503)|fragment \d+ not found", text) { return "pobieranie przez przeglądarkę przerwane — zostaw ją włączoną".into() }
    if caught && hit(r"HTTP Error (401|403|404|410)", text) { return format!("adres z przeglądarki już wygasł — {IN_ZEN}") }
    let other = site == hosts::OTHER; // bez nazwy strony
    if other {
        for (p, msg) in [(r"HTTP Error (404|410)|said:.*(removed|disabled|deleted|no longer|not available|unavailable)", "filmu już nie ma na tej stronie"), (r"said:.*private", "film jest prywatny"), (r"said:.*(premium|purchase|paid)", "film jest płatny"),
            (r"HTTP Error (429|5\d\d)", "strona ma chwilowy kłopot z serwerem"), (r"HTTP Error 403", "strona odmówiła dostępu do filmu"), (r"getaddrinfo|timed out|Connection|Unable to connect", "problem z połączeniem ze stroną")] {
            if hit(&format!("(?i){p}"), text) { return msg.into() }
        }
    }
    if site == "CDA" && hit("(?i)premium", text) { return "film tylko dla CDA Premium".into() }
    for (p, msg) in [(r"\[vk\].*(Access (denied|restricted)|private|registered users|log in|No video formats)", "film z VK jest prywatny, ukryty albo tylko dla zalogowanych"), (r"\[vk\].*(removed|deleted|not available)", "filmu już nie ma na VK"),
        (r"\[youtube\].*not a bot", "YouTube chce potwierdzenia, że to nie bot — spróbuj później"), (r"\[youtube\].*confirm your age", "film tylko dla zalogowanych (ograniczenie wieku)"), (r"\[youtube\].*(members.only|join this channel)", "film tylko dla wspierających kanał"),
        (r"\[youtube\].*(private video|video is private)", "film jest prywatny"), (r"\[youtube\].*(live event will begin|premieres in)", "film jeszcze nie miał premiery"), (r"\[youtube\].*(unavailable|removed|terminated|no longer available)", "filmu już nie ma na YouTube"),
        (r"HTTP Error (404|410)", "filmu już nie ma na {}"), (r"HTTP Error (429|5\d\d)", "{} ma chwilowy kłopot z serwerem"), (r"\bDRM\b", "film jest zabezpieczony (DRM), nie da się go pobrać"), (r"geo.?restrict|not available (from|in) your", "film niedostępny w Twoim kraju"),
        (r"No space left|not enough space|brak miejsca", "brak miejsca na dysku"), (r"HTTP Error 403", "{} odmówiło dostępu do filmu"), (r"getaddrinfo|timed out|Connection|Unable to connect", "problem z połączeniem z {}")] {
        if hit(&format!("(?i){p}"), text) { return msg.replace("{}", site) }
    }
    if hit(r"(?i)Unable to extract|No video formats|Unsupported URL", text) {
        if own_tool("yt-dlp").is_file() { update_ytdlp(); return format!("{site} coś zmieniło — odświeżam yt-dlp") }
        return format!("{site} coś zmieniło — zaktualizuj yt-dlp:  winget upgrade yt-dlp.yt-dlp");
    }
    let Some(err) = text.lines().rev().find(|l| l.starts_with("ERROR")) else { return "yt-dlp zakończył się błędem".into() };
    let err = if other { sub(r"^ERROR:\s*(?:\[[^\]]+\]\s*)?(?:[\w-]+:\s+)?(?:\w+ said:\s*)?", err, "") } else { sub(r"^ERROR:\s*", err, "") };
    err.chars().take(200).collect()
}
