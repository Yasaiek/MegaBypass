//! Miniatury: najpierw systemowa z Windows (dla gotowych plików), potem jasna klatka z ffmpeg. Trzymane w pamięci, nie na dysku.
use crate::{films::find_tool, util::*};
use std::{collections::{HashMap, VecDeque}, os::windows::process::CommandExt, process::Stdio, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}};
use windows::{core::HSTRING, Win32::{Foundation::SIZE, Graphics::Gdi::*, System::Com::*, UI::Shell::*}};

#[derive(Default)]
struct Store { seq: u64, all: VecDeque<(u64, Vec<u8>)>, by_path: HashMap<String, u64> }
static STORE: Mutex<Option<Store>> = Mutex::new(None);
static WAITING: AtomicUsize = AtomicUsize::new(0);

pub fn read(id: u64) -> Option<Vec<u8>> { lock(&STORE).as_ref()?.all.iter().find(|x| x.0 == id).map(|x| x.1.clone()) }
/// Adres miniatury dla panelu albo None.
pub fn get(path: &str) -> Option<String> {
    static ONE: Mutex<()> = Mutex::new(()); // po kolei, żeby nie zająć całego procesora
    if !is_file(path) { return None }
    let url = |id: u64| Some(format!("/mini/{id}"));
    if let Some(id) = lock(&STORE).as_ref().and_then(|s| s.by_path.get(path).copied()) { return url(id) }
    if WAITING.fetch_add(1, SeqCst) >= 8 { WAITING.fetch_sub(1, SeqCst); return None }
    let part = path.to_lowercase().ends_with(".mctemp");
    let img = { let _one = lock(&ONE); (if part { None } else { shell(path).filter(|b| !black(b)) }).or_else(|| frame(path, part)) };
    WAITING.fetch_sub(1, SeqCst);
    let img = img?;
    let mut g = lock(&STORE);
    let s = g.get_or_insert_with(Default::default);
    s.seq += 1;
    let id = s.seq;
    s.all.push_back((id, img));
    if !part { s.by_path.insert(path.into(), id); }
    if s.all.len() > 60 { if let Some((old, _)) = s.all.pop_front() { s.by_path.retain(|_, v| *v != old) } }
    url(id)
}
/// Ta sama miniatura, którą pokazuje Eksplorator -> obrazek BMP.
fn shell(path: &str) -> Option<Vec<u8>> {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| {
            let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(norm(path)), None).ok()?;
            let bmp = f.GetImage(SIZE { cx: 260, cy: 260 }, SIIGBF_BIGGERSIZEOK | SIIGBF_THUMBNAILONLY).ok()?;
            let r = pixels(bmp);
            let _ = DeleteObject(bmp.into());
            r
        })();
        if com.is_ok() { CoUninitialize() }
        r
    }
}
unsafe fn pixels(bmp: HBITMAP) -> Option<Vec<u8>> {
    let mut b = BITMAP::default();
    if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)) == 0 || b.bmWidth <= 0 || b.bmHeight <= 0 || b.bmWidth > 4096 || b.bmHeight > 4096 { return None }
    let (w, h) = (b.bmWidth, b.bmHeight);
    let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let size = (w * h * 4) as usize;
    let mut out = vec![0u8; 54 + size];
    let dc = GetDC(None);
    let rows = GetDIBits(dc, bmp, 0, h as u32, Some(out[54..].as_mut_ptr() as *mut _), &mut i, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if rows != h { return None }
    out[..2].copy_from_slice(b"BM");
    for (at, v) in [(2, 54 + size as u32), (10, 54), (14, 40), (18, w as u32), (22, h as u32), (26, 1 | 32 << 16)] { out[at..at + 4].copy_from_slice(&v.to_le_bytes()) }
    Some(out)
}
/// Czy obrazek jest prawie cały czarny (BMP z pixels()).
fn black(b: &[u8]) -> bool {
    let (all, dark) = b[54..].chunks_exact(4).fold((0, 0), |(n, d), p| (n + 1, d + (p[0].max(p[1]).max(p[2]) < 32) as usize));
    dark * 100 > all * DARK
}
const DARK: usize = 85; // od tylu procent czarnych punktów klatka się nie nadaje
/// Klatka filmu (także niedokończonego) albo zdjęcie, którego nie pokaże okno -> JPG.
/// Filmy często zaczynają się od czarnego ekranu, więc biorę pierwszą jasną klatkę kluczową.
fn frame(path: &str, part: bool) -> Option<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(8);
    let long = length(path);
    let spots = if part { ready(path) } else { vec![0.2, 0.5, 0.0] };
    for s in spots {
        let t = s * long.unwrap_or(0.0);
        if t < 1.0 && s > 0.0 { continue }
        if let Some(b) = shot(path, t, true, end) { return Some(b) }
    }
    if part { None } else { shot(path, 0.0, false, end.max(Instant::now() + Duration::from_secs(3))) } // cały ciemny film albo zwykłe zdjęcie
}
/// Miejsca w niedokończonym pliku (0–1), z których da się coś pokazać. Plik idzie w kilku połączeniach naraz, więc ma dziury.
fn ready(path: &str) -> Vec<f64> {
    let Some(d) = load_json(std::path::Path::new(&format!("{path}.chunk"))) else { return vec![0.0] };
    let size = ji(&d, "size").max(1) as f64;
    let mut holes: Vec<(f64, f64)> = jlist(&d, "left").iter().filter_map(|x| Some((x[0].as_f64()?, x[1].as_f64()?))).collect();
    holes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut at, mut full) = (0.0, vec![]);
    for (a, b) in holes { if a > at { full.push((at, a)) } at = b + 1.0; }
    if size > at { full.push((at, size)) }
    let start = full.first().filter(|x| x.0 == 0.0).map_or(0.0, |x| x.1); // ciągły początek jest najpewniejszy
    let far = full.iter().rev().find(|x| x.0 > 0.0 && x.1 - x.0 > 1e6 && x.1 < size).map(|x| (x.0 + x.1) / 2.0);
    let mut out = vec![start * 0.8];
    if let Some(f) = far { if start < 64e6 { out.insert(0, f) } else { out.push(f) } }
    out.push(0.0);
    out.into_iter().map(|x| x / size).collect()
}
/// Długość filmu w sekundach.
fn length(path: &str) -> Option<f64> {
    static KNOWN: Mutex<Vec<(String, f64)>> = Mutex::new(vec![]); // podgląd odświeża się w trakcie pobierania, a długość jest ta sama
    if let Some(x) = lock(&KNOWN).iter().find(|x| x.0 == path) { return Some(x.1) }
    let mut c = hidden(&find_tool("ffprobe")?);
    c.args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path]);
    let d = String::from_utf8_lossy(&pipe(c, Instant::now() + Duration::from_secs(3))?).trim().parse().ok().filter(|d| (1.0..1e6).contains(d))?;
    let mut k = lock(&KNOWN);
    if k.len() > 40 { k.remove(0); }
    k.push((path.into(), d));
    Some(d)
}
fn shot(path: &str, t: f64, bright: bool, end: Instant) -> Option<Vec<u8>> {
    let mut c = hidden(&find_tool("ffmpeg")?);
    c.args(["-v", "error", "-nostdin", "-threads", "2"]);
    if bright { c.args(["-skip_frame", "nokey", "-flags", "-output_corrupt", "-err_detect", "explode", "-ss", &format!("{t:.2}"), "-t", if t > 0.0 { "20" } else { "240" }]); }
    let look = format!("scale=260:-2,blackframe=0:32,metadata=select:key=lavfi.blackframe.pblack:value={DARK}:function=less");
    c.args(["-i", path, "-frames:v", "1", "-an", "-sn", "-dn", "-vf", if bright { &look } else { "scale=260:-2" }, "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe", "pipe:1"]);
    pipe(c, end).filter(|b| b.len() > 200)
}
/// Uruchamia narzędzie i oddaje to, co wypisało, o ile zdąży.
fn pipe(mut c: std::process::Command, end: Instant) -> Option<Vec<u8>> {
    if Instant::now() > end { return None }
    let mut p = c.creation_flags(NO_WINDOW | LOW).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut o = p.stdout.take()?;
    let t = std::thread::spawn(move || { let mut b = vec![]; let _ = std::io::Read::read_to_end(&mut o, &mut b); b });
    while p.try_wait().ok()?.is_none() {
        if Instant::now() > end { let _ = p.kill(); let _ = p.wait(); return None }
        nap(0.02);
    }
    t.join().ok()
}
