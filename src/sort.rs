//! Układanie pobranych plików z mega: foldery 1, 2, 3..., Zdjęcia i Filmy, nazwy 1, 2, 3..., sprzątanie, a w serii "Seria odc. N".
//! Same operacje na dysku, bez sieci. Niczego gotowego nie nadpisuje.
use crate::{net::{E, R}, util::*};
use serde_json::json;
use std::{collections::{HashMap, HashSet}, io, sync::{atomic::{AtomicI64, Ordering::SeqCst}, Arc, Mutex, OnceLock}};

pub const STAGING: &str = "_pobieranie";
const OLD: [&str; 3] = ["Zdjęcia", "Filmy", "Inne"];
pub const OPTIONS: [&str; 4] = ["folders", "split", "rename", "clean"];
const NAMES: [(&str, &str, &str); 12] = [("pl", "Zdjęcia", "Filmy"), ("en", "Photos", "Videos"), ("de", "Fotos", "Videos"), ("fr", "Photos", "Vidéos"), ("es", "Fotos", "Vídeos"), ("it", "Foto", "Video"),
    ("pt", "Fotos", "Vídeos"), ("ru", "Фото", "Видео"), ("uk", "Фото", "Відео"), ("tr", "Fotoğraflar", "Videolar"), ("ja", "写真", "動画"), ("zh", "照片", "视频")];
const PHOTO: &str = " jpg jpeg jfif png gif webp bmp tif tiff heic heif avif raw cr2 cr3 nef arw dng orf rw2 ";
const VIDEO: &str = " mp4 mkv avi mov wmv webm m4v flv mpg mpeg ts m2ts mts 3gp vob ogv divx rmvb asf f4v ";
const SUBS: &str = " srt ass ssa vtt sub idx sup txt ";
const PROGRAM: &str = " exe dll msi sys jar pak vpk gma bsp vmt vtf mdl lua unity3d uasset ";

fn within(list: &str, ext: &str) -> bool { !ext.is_empty() && !ext.contains(' ') && list.contains(&format!(" {ext} ")) }
pub fn names_for(code: &str) -> (String, String) {
    let n = NAMES.iter().find(|n| n.0 == code).unwrap_or(&NAMES[1]);
    (n.1.into(), n.2.into())
}
fn is_sub_name(n: &str) -> bool { NAMES.iter().any(|x| x.1 == n || x.2 == n) }
pub fn is_temp(p: &str) -> bool { let p = p.to_lowercase(); p.ends_with(".mctemp") || p.ends_with(".chunk") }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Photo, Video, Other }
impl Kind { pub fn name(self) -> &'static str { match self { Kind::Photo => "photo", Kind::Video => "video", Kind::Other => "" } } }
pub fn kind_of(name: &str) -> Kind {
    let e = ext_of(name);
    if within(PHOTO, &e) { Kind::Photo } else if within(VIDEO, &e) { Kind::Video } else { Kind::Other }
}
/// "TXT, .url;html" -> {"txt", "url", "html"}
pub fn formats_of(text: &str) -> HashSet<String> {
    text.to_lowercase().split(|c: char| c.is_whitespace() || ",;.*".contains(c)).filter(|x| hit(r"^[a-z0-9_-]{1,12}$", x)).map(String::from).collect()
}

/// Co zrobić z plikami jednego linku i co już zrobiono.
#[derive(Clone, Default)]
pub struct Layout {
    pub base: String,
    pub staging: String,
    pub folders: bool,
    /// Nazwa folderu wpisana przez użytkownika; zajmuje miejsce numeru.
    pub folder: String,
    pub split: bool,
    pub rename: bool,
    pub clean: bool,
    pub names: (String, String),
    pub formats: HashSet<String>,
    pub number: Arc<AtomicI64>,
    pub photos: i64,
    pub videos: i64,
    pub removed: i64,
    pub series: String,
    pub ep: i64,
    pub start: i64,
    pub skip: Vec<i64>,
    pub missing: HashSet<String>,
    pub first: i64,
    pub last: i64,
}
/// Numery zajęte przez inne linki w tym samym miejscu.
pub type Taken<'a> = &'a dyn Fn(&str) -> Vec<i64>;

/// Czy ten plik jest do usunięcia: wybrane formaty albo, bez wyboru, wszystko poza zdjęciami i filmami.
pub fn unwanted(j: &Layout, name: &str) -> bool {
    j.clean && if j.formats.is_empty() { kind_of(name) == Kind::Other } else { j.formats.contains(&ext_of(name)) }
}
/// Czy z tego może być jeden folder w Windows (bez wychodzenia wyżej i bez nazwy folderu roboczego).
pub fn folder_ok(n: &str) -> bool { n.chars().count() <= 100 && !hit(r#"[<>:"/\\|?*\x00-\x1f]|[. ]$|^ "#, n) && !hit(r"(?i)^(con|prn|aux|nul|com\d|lpt\d)(\.|$)", n) && !n.eq_ignore_ascii_case(STAGING) }
/// Nowa nazwa folderu w tym samym miejscu -> nowa ścieżka. Niczego nie nadpisuje i nie łączy; pusta nazwa tylko sprawdza, czy folder jest.
pub fn rename_folder(path: &str, name: &str) -> Result<String, String> {
    let path = norm(path);
    let (base, old) = (dir_name(&path).to_string(), base_name(&path).to_string());
    if !is_abs(&path) || !is_abs(&base) || old.is_empty() || !is_dir(&path) { return Err("tego folderu już nie ma".into()) }
    if name.is_empty() || name == old { return Ok(path) }
    if !folder_ok(name) || !folder_ok(&old) { return Err("niedozwolone znaki w nazwie folderu".into()) }
    let new = join(&base, name);
    let mut c = lock(counters());
    match patient(|| rename_new(&path, &new)) {
        Ok(()) => { let k = path_key(&path); c.next.retain(|p, _| *p != k && !p.starts_with(&format!("{k}\\"))); Ok(new) }
        Err(e) if matches!(e.raw_os_error(), Some(80 | 183)) || is_dir(&new) && path_key(&new) != path_key(&path) => Err("taki folder już jest, wpisz inną nazwę".into()),
        Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => Err("folder jest otwarty w innym programie, zamknij go i spróbuj jeszcze raz".into()),
        Err(e) => Err(format!("nie mogę zmienić nazwy folderu ({})", io_text(&e))),
    }
}
/// Kolejność po ludzku: Odcinek 2 przed Odcinek 10.
fn natural(s: &str) -> Vec<(u8, u128, String)> {
    all(r"\d+|\D+", &s.to_lowercase()).into_iter().map(|m| match m[0].parse() { Ok(n) => (0, n, String::new()), _ => (1, 0, m[0].clone()) }).collect()
}
pub fn collect(folder: &str, temp: bool) -> Vec<String> {
    let (mut out, mut dirs) = (vec![], vec![]);
    for n in names(folder) {
        let p = join(folder, &n);
        if is_dir(&p) { if !std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_symlink()) { dirs.push(p) } } else if temp || !is_temp(&n) { out.push(p) }
    }
    for d in dirs { out.extend(collect(&d, temp)) }
    out
}
pub fn delete_tree(p: &str) { if !p.is_empty() { let _ = std::fs::remove_dir_all(p); } }
/// Usuwa tylko pusty folder.
pub fn rmdir(p: &str) { let _ = std::fs::remove_dir(p); }
/// Antywirus, miniatura albo odtwarzacz potrafią na chwilę trzymać plik, wtedy próbuję jeszcze raz.
pub fn patient<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..19 {
        match work() { Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => nap(0.25), r => return r }
    }
    work()
}
pub fn remove(p: &str) -> io::Result<()> { patient(|| std::fs::remove_file(p)) }
/// Zmienia nazwę bez nadpisywania: gdy cel istnieje, zwraca AlreadyExists (system sprawdza to za mnie, bez wyścigu).
fn rename_new(src: &str, dst: &str) -> io::Result<()> {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS}};
    unsafe { MoveFileExW(&HSTRING::from(long(src)), &HSTRING::from(long(dst)), MOVE_FILE_FLAGS(0)) }.map_err(|_| io::Error::last_os_error())
}
fn long(p: &str) -> String { if p.len() > 240 && is_abs(p) && !p.starts_with("\\\\") { format!("\\\\?\\{}", norm(p)) } else { p.into() } }
pub fn move_file(src: &str, dst: &str) -> io::Result<()> {
    if exists(dst) { return Err(io::ErrorKind::AlreadyExists.into()) }
    match patient(|| rename_new(src, dst)) {
        Err(e) if e.raw_os_error() == Some(17) => { // inny dysk
            let half = format!("{dst}.mctemp");
            std::fs::copy(src, &half)?;
            rename_new(&half, dst)?;
            remove(src)
        }
        r => r,
    }
}

// ------------------------------------------------------------------ foldery z numerami
/// Numery folderów i plików nadaje naraz tylko jeden wątek; w środku: folder -> następny numer pliku.
#[derive(Default)]
struct Counters { next: HashMap<String, i64>, migrated: HashSet<String> }
fn counters() -> &'static Mutex<Counters> { static C: OnceLock<Mutex<Counters>> = OnceLock::new(); C.get_or_init(Default::default) }

/// Folder usunięty razem z linkiem zaczyna numery od nowa.
pub fn forget_gone() { lock(counters()).next.retain(|p, _| is_dir(p)) }

fn number(s: &str) -> Option<i64> { if (1..=9).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None } }
fn stem_number(name: &str) -> i64 { number(split_ext(name).0).unwrap_or(-1) }
fn dirs(p: &str) -> Vec<String> { names(p).into_iter().filter(|n| is_dir(&join(p, n))).collect() }
fn next_number(base: &str, taken: &[i64]) -> i64 { dirs(base).iter().filter_map(|d| number(d)).chain(taken.iter().copied()).max().unwrap_or(0).max(0) + 1 }

/// Plik do folderu pod kolejnym numerem -> nowa ścieżka.
fn put(c: &mut Counters, src: &str, folder: &str) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let key = path_key(folder);
    let mut n = c.next.get(&key).copied().unwrap_or_else(|| names(folder).iter().map(|x| stem_number(x)).max().unwrap_or(0).max(0) + 1);
    loop {
        let dst = join(folder, &format!("{n}{}", split_ext(src).1));
        n += 1;
        match move_file(src, &dst) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
            Ok(()) => { c.next.insert(key, n); return Ok(dst) }
        }
    }
}
/// Plik do folderu pod własną nazwą; zajęta dostaje (2), (3)...
fn put_named(src: &str, folder: &str, name: &str) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let (stem, ext) = split_ext(name);
    let mut k = 1;
    loop {
        let dst = join(folder, &if k > 1 { format!("{stem} ({k}){ext}") } else { name.to_string() });
        match move_file(src, &dst) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => k += 1,
            r => return r.map(|_| dst),
        }
    }
}
/// Główny folder linku (albo sam roboczy, gdy link był pojedynczym plikiem).
pub fn mega_root(staging: &str) -> String {
    let d = dirs(staging);
    if d.len() == 1 && !names(staging).iter().any(|n| !is_temp(n) && is_file(&join(staging, n))) { join(staging, &d[0]) } else { staging.into() }
}

/// Zdjęcie albo film na swoje miejsce. last = false: o png z głównego folderu zdecyduje dopiero koniec linku.
pub fn sort_file(j: &mut Layout, f: &str, last: bool, taken: Taken) -> io::Result<Option<String>> {
    let (name, kind) = (base_name(f).to_string(), kind_of(f));
    if unwanted(j, &name) || kind == Kind::Other && !last { return Ok(None) }
    let tidy = j.split || j.rename;
    let root = if !last || !tidy { mega_root(&j.staging) } else { String::new() };
    if !last && (!tidy || j.clean && j.formats.is_empty() && ext_of(&name) == "png" && root != j.staging && path_key(&root) == path_key(dir_name(f))) {
        return Ok(None); // układ folderów i plansze png ocenię dopiero, gdy jest cały link
    }
    let mut place = j.base.clone();
    if j.folders && !j.folder.is_empty() { place = join(&place, &j.folder) } else if j.folders {
        let _c = lock(counters());
        if j.number.load(SeqCst) == 0 { j.number.store(next_number(&j.base, &taken(&j.base)), SeqCst) }
        place = join(&place, &j.number.load(SeqCst).to_string());
    }
    if !tidy {
        let from = if root != j.staging && j.folders { &root } else { &j.staging };
        let here = norm(dir_name(f));
        let rel = here.get(norm(from).len()..).unwrap_or("").trim_matches('\\').to_string();
        if !rel.is_empty() { place = join(&place, &rel) }
    } else if kind != Kind::Other && j.split { place = join(&place, if kind == Kind::Photo { &j.names.0 } else { &j.names.1 }) }
    let dst = if j.rename && kind != Kind::Other { put(&mut lock(counters()), f, &place)? } else { put_named(f, &place, &name)? };
    match kind { Kind::Photo => j.photos += 1, Kind::Video => j.videos += 1, Kind::Other => {} }
    Ok(Some(dst))
}
/// Cały folder linku: zdjęcia i filmy na miejsce, reszta (txt, dwie pierwsze plansze png) do usunięcia.
pub fn clear_link(j: &mut Layout, folder: &str, root: &str, png_rule: bool, temp: bool, taken: Taken, moved: &dyn Fn(&str)) -> io::Result<()> {
    let mut files = collect(folder, temp);
    if png_rule {
        let cut: Vec<String> = files.iter().filter(|x| path_key(dir_name(x)) == path_key(root) && ext_of(x) == "png").take(2).cloned().collect();
        for f in cut { remove(&f)?; files.retain(|x| *x != f); j.removed += 1 }
    }
    for f in files {
        match if is_temp(&f) { None } else { sort_file(j, &f, true, taken)? } {
            Some(d) => moved(&d),
            None => { remove(&f)?; j.removed += 1 }
        }
    }
    delete_tree(folder);
    Ok(())
}

// ------------------------------------------------------------------ seria
/// Od którego odcinka liczyć i co już leży w folderze: over(n) przeskakuje nad zajętym ciągiem.
pub struct Counter { pub first: i64, low: i64, top: i64, any: bool }
impl Counter {
    pub fn new(have: impl IntoIterator<Item = i64>, start: i64) -> Counter {
        let have: Vec<i64> = have.into_iter().filter(|n| *n >= start.max(0)).collect();
        let (low, top) = (have.iter().min().copied().unwrap_or(0), have.iter().max().copied().unwrap_or(0));
        let mut c = Counter { first: 0, low, top, any: !have.is_empty() };
        c.first = if start > 0 { c.over(start) } else { top.max(0) + 1 };
        c
    }
    pub fn over(&self, n: i64) -> i64 { if self.any && (self.low..=self.top).contains(&n) { self.top + 1 } else { n } }
}
pub fn is_video(name: &str) -> bool { within(VIDEO, &ext_of(name)) }
static SERIES: Mutex<()> = Mutex::new(());

/// Filmy z linku -> "Seria odc. N", napisy z nazwą swojego odcinka, reszta pod własną nazwą.
/// busy: numery nadane innym, trwającym linkom tej serii.
pub fn finish_series(j: &mut Layout, episode_of: &dyn Fn(&str, &str) -> i64, busy: &[i64], moved: &dyn Fn(&str)) -> io::Result<()> {
    let _one = lock(&SERIES);
    let (base, series) = (j.base.clone(), j.series.clone());
    let mut gone = j.missing.clone(); // tych mega nie oddało, ich numery zostają wolne
    let (mut videos, mut rest) = (vec![], vec![]);
    for f in collect(&j.staging, true) {
        if is_temp(&f) { gone.insert(sub(r"(?is)\.mctemp.*$", &f, "")); } else if is_video(&f) { videos.push(f) } else { rest.push(f) }
    }
    gone.retain(|g| !videos.contains(g));
    videos.extend(gone.iter().filter(|g| is_video(g)).cloned());
    videos.sort_by_key(|v| natural(v));
    let taken = |n: i64| { let stem = format!("{series} odc. {n}.").to_lowercase(); names(&base).iter().any(|x| x.to_lowercase().starts_with(&stem)) };
    let blocked: HashSet<i64> = j.skip.iter().chain(busy).copied().filter(|n| *n != j.ep).collect();
    let c = Counter::new(names(&base).iter().filter(|x| is_video(x)).map(|x| episode_of(x, &series)), j.start);
    let over = |n: i64| if j.ep != 0 { n } else { c.over(n) };
    let mut n = if j.ep != 0 { j.ep } else { c.first };
    let mut stems: HashMap<String, i64> = HashMap::new();
    let (mut first, mut last, mut count) = (j.first, j.last, 0);
    for v in videos {
        loop {
            n = over(n);
            while blocked.contains(&n) || taken(n) { n = over(n + 1) }
            if gone.contains(&v) { break }
            let dst = join(&base, &format!("{series} odc. {n}{}", split_ext(&v).1));
            match move_file(&v, &dst) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => { n += 1; continue }
                r => r?,
            }
            moved(&dst);
            stems.insert(split_ext(base_name(&v)).0.to_lowercase(), n);
            count += 1;
            if first == 0 { first = n }
            last = n;
            break;
        }
        n += 1;
    }
    (j.first, j.last) = (first, last);
    j.videos += count;
    for f in rest {
        let mut name = base_name(&f).to_string();
        if within(SUBS, &ext_of(&name)) {
            let low = name.to_lowercase();
            if let Some(s) = stems.keys().filter(|s| low.starts_with(&format!("{s}."))).max_by_key(|s| s.len()) {
                let tail: String = name.chars().skip(s.chars().count()).collect();
                name = format!("{series} odc. {}{tail}", stems[s]);
            } else if stems.len() == 1 && ext_of(&name) != "txt" { name = format!("{series} odc. {}.{}", j.first, ext_of(&name)) }
        }
        moved(&put_named(&f, &base, &name)?);
    }
    delete_tree(&j.staging);
    rmdir(dir_name(&j.staging));
    Ok(())
}

// ------------------------------------------------------------------ stary układ i ręczne sortowanie
/// Układ z pierwszej wersji (Zdjęcia/nazwa, Filmy/nazwa, Inne/nazwa) -> foldery z numerami. Raz na folder.
pub fn migrate_old(base: &str, taken: Taken) -> io::Result<()> {
    let mut c = lock(counters());
    if !c.migrated.insert(path_key(base)) { return Ok(()) }
    for d in dirs(base).iter().filter(|d| number(d).is_some()) {
        for s in dirs(&join(base, d)).iter().filter(|s| is_sub_name(s)) {
            let p = join(&join(base, d), s);
            for x in names(&p) {
                let f = join(&p, &x);
                if is_file(&f) && !is_temp(&f) && stem_number(&x) < 0 { put(&mut c, &f, &p)?; }
            }
        }
    }
    let mut old: Vec<String> = [0, 1].iter().flat_map(|k| dirs(&join(base, OLD[*k]))).collect();
    old.sort();
    old.dedup();
    for name in &old {
        let num = next_number(base, &taken(base)).to_string();
        let mut cut = 0;
        for (kind, dir) in [(Kind::Photo, OLD[0]), (Kind::Video, OLD[1])] {
            let src = join(&join(base, dir), name);
            for f in collect(&src, false) {
                if kind == Kind::Photo && cut < 2 && dir_name(&f) == src && ext_of(&f) == "png" { std::fs::remove_file(&f)?; cut += 1 }
                else if kind_of(&f) == kind { put(&mut c, &f, &join(&join(base, &num), dir))?; }
            }
            rmdir_empty(&src);
        }
        delete_tree(&join(&join(base, OLD[2]), name));
    }
    if !old.is_empty() { for k in OLD { rmdir(&join(base, k)) } }
    Ok(())
}
fn rmdir_empty(p: &str) { for d in dirs(p) { rmdir_empty(&join(p, &d)) } rmdir(p) }

/// Każdy podfolder wskazanego folderu to jeden link. run = false tylko liczy. busy: foldery robocze trwających pobrań.
pub fn manual_sort(path: &str, run: bool, busy: &[String], taken: Taken, sub_names: (String, String), formats: HashSet<String>) -> R<J> {
    let bad = |s: &str| Ok(json!({"ok": false, "error": s}));
    if path.is_empty() { return bad("nie wybrano folderu") }
    if !is_abs(path) || !is_dir(path) { return bad("nie ma takiego folderu") }
    let folder = norm(path);
    let key = path_key(&folder);
    let home = path_key(&std::env::var("USERPROFILE").unwrap_or_default());
    if dir_name(&key) == key.trim_end_matches('\\') || key.len() <= 3 || key == home || key == dir_name(&home) { return bad("to za szeroki folder (cały dysk albo folder użytkownika) — wybierz folder z pobranymi") }
    for b in busy.iter().map(|b| path_key(b)) {
        let under = |x: &str, y: &str| x.starts_with(&format!("{}\\", y.trim_end_matches('\\')));
        if under(&b, &key) && dir_name(dir_name(&b)) != key || key == b || under(&key, &b) || key == dir_name(&b) { return bad("w tym folderze coś się właśnie pobiera — poczekaj do końca") }
    }
    let (mut links, mut folders, mut photos, mut videos, mut other, mut skipped, mut renamed) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    if run { lock(counters()).migrated.remove(&key); migrate_old(&folder, taken).map_err(E::from)? }
    for d in dirs(&folder).iter().filter(|d| number(d).is_some()) {
        for s in dirs(&join(&folder, d)).iter().filter(|s| is_sub_name(s)) { renamed += names(&join(&join(&folder, d), s)).iter().filter(|x| stem_number(x) < 0).count() as i64 }
    }
    let loose = |staging: &str| Layout { base: folder.clone(), staging: staging.into(), folders: true, split: true, rename: true, clean: true, names: sub_names.clone(), formats: formats.clone(), ..Default::default() };
    let mut single = vec![];
    let mut kids = names(&folder);
    kids.sort_by_key(|n| n.to_lowercase());
    for name in kids {
        let p = join(&folder, &name);
        if !is_dir(&p) { if kind_of(&name) != Kind::Other && !is_temp(&name) { single.push(p) } continue }
        if number(&name).is_some() || name == STAGING { continue }
        let files = collect(&p, true);
        let kinds: Vec<Kind> = files.iter().map(|f| if is_temp(f) { Kind::Other } else { kind_of(f) }).collect();
        let count = |k: Kind| kinds.iter().filter(|x| **x == k).count() as i64;
        if !run && OLD.contains(&name.as_str()) { // stary układ, przerobi go migrate_old
            if name == OLD[2] { other += files.len() as i64 } else { photos += count(Kind::Photo); videos += count(Kind::Video); links += dirs(&p).len() as i64 }
            continue;
        }
        if files.iter().any(|f| within(PROGRAM, &ext_of(f))) || kinds.iter().all(|k| *k == Kind::Other) { skipped += 1; continue }
        links += 1;
        let (root, mut t) = (mega_root(&p), loose(&p));
        if !run {
            let drop: Vec<bool> = files.iter().map(|f| is_temp(f) || unwanted(&t, f)).collect();
            let png = if formats.is_empty() { files.iter().filter(|f| dir_name(f) == root && ext_of(f) == "png").count().min(2) as i64 } else { 0 };
            let keep = |k: Kind| kinds.iter().zip(&drop).filter(|(x, d)| **x == k && !**d).count() as i64;
            photos += keep(Kind::Photo) - png;
            videos += keep(Kind::Video);
            other += drop.iter().filter(|d| **d).count() as i64 + png;
            continue;
        }
        clear_link(&mut t, &p, &root, formats.is_empty(), true, taken, &|_| {}).map_err(E::from)?;
        photos += t.photos; videos += t.videos; other += t.removed;
        folders += (t.number.load(SeqCst) > 0) as i64;
    }
    if !single.is_empty() { // luzem: tylko zdjęcia i filmy, niczego nie usuwam
        links += 1;
        let mut t = Layout { formats: HashSet::new(), ..loose(&folder) };
        for f in single {
            if run { sort_file(&mut t, &f, true, taken).map_err(E::from)?; } else if kind_of(&f) == Kind::Photo { photos += 1 } else { videos += 1 }
        }
        if run { photos += t.photos; videos += t.videos; folders += 1 }
    }
    Ok(json!({"ok": true, "done": run, "links": links, "folders": folders, "photos": photos, "videos": videos, "other": other, "skipped": skipped, "renamed": renamed}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_names() {
        for n in ["Wakacje 2026", "写真", "a.b", "1"] { assert!(folder_ok(n), "{n}") }
        for n in ["..", ".", "a/b", "a\\b", "a:b", "x.", "x ", " x", "CON", "nul.txt", "_pobieranie", "a\nb"] { assert!(!folder_ok(n), "{n}") }
    }
    #[test]
    fn renaming() {
        let d = std::env::temp_dir().join(format!("mbren{:x}", random())).to_string_lossy().into_owned();
        for p in ["3", "4", "Zajęty"] { std::fs::create_dir_all(join(&d, p)).unwrap(); std::fs::write(join(&join(&d, p), "a.txt"), p).unwrap() }
        let text = |p: &str| std::fs::read_to_string(join(&join(&d, p), "a.txt")).unwrap_or_default();
        assert_eq!(rename_folder(&join(&d, "3"), "").unwrap(), join(&d, "3"));
        assert_eq!(rename_folder(&join(&d, "3"), "Wakacje 2026").unwrap(), join(&d, "Wakacje 2026"));
        assert_eq!((text("Wakacje 2026"), text("3")), ("3".into(), String::new()));
        assert_eq!(rename_folder(&join(&d, "Wakacje 2026"), "wakacje 2026").unwrap(), join(&d, "wakacje 2026")); // sama wielkość liter
        for bad in ["..", "a\\b", "Zajęty", "_pobieranie"] { assert!(rename_folder(&join(&d, "4"), bad).is_err(), "{bad}") }
        assert_eq!((text("4"), text("Zajęty")), ("4".into(), "Zajęty".into()));
        assert!(rename_folder(&join(&d, "nie ma"), "x").is_err() && rename_folder("C:\\", "x").is_err() && rename_folder("4", "x").is_err());
        delete_tree(&d);
    }
    #[test]
    fn named_folder() {
        let d = std::env::temp_dir().join(format!("mbname{:x}", random())).to_string_lossy().into_owned();
        let run = |tidy: bool, id: &str| {
            let st = join(&join(&d, STAGING), id);
            std::fs::create_dir_all(join(&st, "Z mega\\w środku")).unwrap();
            for f in ["Z mega\\a.jpg", "Z mega\\w środku\\b.mp4"] { std::fs::write(join(&st, f), id).unwrap() }
            let mut l = Layout { base: d.clone(), staging: st.clone(), folders: true, folder: "Moje".into(), split: tidy, rename: tidy, names: names_for("pl"), ..Default::default() };
            let root = mega_root(&st);
            clear_link(&mut l, &st, &root, false, false, &|_| vec![], &|_| {}).unwrap();
            assert_eq!(l.number.load(SeqCst), 0);
        };
        let list = || { let mut v: Vec<String> = collect(&d, true).iter().map(|f| f[d.len() + 1..].to_string()).collect(); v.sort(); v };
        run(false, "x");
        assert_eq!(list(), ["Moje\\a.jpg", "Moje\\w środku\\b.mp4"]);
        run(false, "y"); // drugi raz ta sama nazwa: dochodzi, nic nie nadpisuje
        assert_eq!(list(), ["Moje\\a (2).jpg", "Moje\\a.jpg", "Moje\\w środku\\b (2).mp4", "Moje\\w środku\\b.mp4"]);
        run(true, "z");
        assert!(list().contains(&"Moje\\Zdjęcia\\1.jpg".to_string()) && list().contains(&"Moje\\Filmy\\1.mp4".to_string()), "{:?}", list());
        delete_tree(&d);
    }
}
