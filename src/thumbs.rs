//! Miniatury: najpierw systemowa z Windows (dla gotowych plików), potem klatka z ffmpeg. Trzymane w pamięci, nie na dysku.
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
    let img = { let _one = lock(&ONE); (if part { None } else { shell(path) }).or_else(|| frame(path)) };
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
/// Pierwsza klatka filmu (także niedokończonego) albo zdjęcie, którego nie pokaże okno -> JPG.
fn frame(path: &str) -> Option<Vec<u8>> {
    let mut p = hidden(&find_tool("ffmpeg")?).args(["-v", "error", "-nostdin", "-threads", "2", "-i", path, "-frames:v", "1", "-an", "-vf", "scale=260:-2", "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe", "pipe:1"])
        .creation_flags(NO_WINDOW | LOW).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut o = p.stdout.take()?;
    let t = std::thread::spawn(move || { let mut b = vec![]; let _ = std::io::Read::read_to_end(&mut o, &mut b); b });
    let end = Instant::now() + Duration::from_secs(6);
    while p.try_wait().ok()?.is_none() {
        if Instant::now() > end { let _ = p.kill(); let _ = p.wait(); return None }
        nap(0.02);
    }
    t.join().ok().filter(|b| b.len() > 200)
}
