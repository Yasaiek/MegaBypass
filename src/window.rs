//! Okno programu: panel po lewej, strona z captchą po prawej (wysuwa się tylko, gdy trzeba ją kliknąć), ikona przy zegarze.
//! Strony pokazuje WebView2, czyli przeglądarka, która jest już w Windows.
use crate::{app::{self, Core, APP_ID, APP_NAME, UI}, mask::{self, Mask}, util::*};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use serde_json::json;
use std::{cell::{Cell, OnceCell, RefCell}, collections::VecDeque, num::NonZeroIsize, path::{Path, PathBuf}, rc::Rc, sync::{atomic::{AtomicIsize, AtomicU32, Ordering::SeqCst}, Arc, Mutex}};
use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler, DevToolsProtocolEventReceivedEventHandler, HistoryChangedEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler, ServerCertificateErrorDetectedEventHandler, SourceChangedEventHandler};
use windows::{core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::CoTaskMemFree, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Threading::CreateMutexW}, UI::{HiDpi::*, Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, Shell::*, WindowsAndMessaging::*}}};
use wry::{dpi::{PhysicalPosition, PhysicalSize}, http::{Request, Response}, MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

const TASK: u32 = WM_APP;
const TRAY: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2; // druga kopia prosi o pokazanie okna
const POLL: usize = 1; // zegary
const UPDATE: usize = 2;
const EXIT: usize = 3;
const CLIP: usize = 4;
const MEGA: &str = r"(?i)^https?://mega(?:\.co)?\.nz/(?:#F?!|file/|folder/)";
const BAR: i32 = 4; // uchwyt między panelem a stroną

#[derive(Clone, Copy, PartialEq)]
pub enum Page { Panel, Tester }
struct Handle(HWND);
impl HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let h = Win32WindowHandle::new(NonZeroIsize::new(self.0 .0 as isize).ok_or(HandleError::Unavailable)?);
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(h)) })
    }
}
/// Koniec procesu, gdy wszystko jest już zapisane. Zwykłe wyjście zwalnia po kolei biblioteki, a te od WebView2 potrafią
/// się przy tym zablokować na zawsze (inne wątki już nie żyją) i program zostawał w tle.
pub fn leave() -> ! {
    use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    unsafe { let _ = TerminateProcess(GetCurrentProcess(), 0); }
    std::process::exit(0)
}
pub struct Win { hwnd: HWND, icon: HICON, core: Arc<Core>, ui: OnceCell<WebView>, web: OnceCell<WebView>, waking: Cell<bool>, updating: Cell<bool>, clip_tries: Cell<u32>, wanted: RefCell<String>, tester: RefCell<Option<(HWND, WebView)>>, site: RefCell<Option<WebView>>, site_at: Cell<(bool, [i32; 4])>, site_load: Cell<bool>, site_url: RefCell<String>, site_tries: Cell<u32>, site_file: Cell<bool>, site_nav: Cell<u32>, site_seen: Cell<bool>, site_making: Cell<bool>, site_mask: RefCell<(Option<Mask>, PathBuf)>, web_shown: Cell<bool>, side: Cell<i32>, drag: Cell<bool>, busy: Cell<bool>, quitting: Cell<bool>, hinted: Cell<bool>, calm: Cell<i32>, upd_left: Cell<i32>, last_clip: RefCell<String>, last_url: RefCell<String>, data: PathBuf }

type Task = Box<dyn FnOnce(&Rc<Win>) + Send>;
static TASKS: Mutex<VecDeque<Task>> = Mutex::new(VecDeque::new());
static MAIN: AtomicIsize = AtomicIsize::new(0);
static TASKBAR: AtomicU32 = AtomicU32::new(0);
thread_local! { static WIN: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) } }
fn me() -> Option<Rc<Win>> { WIN.try_with(|w| w.borrow().clone()).ok().flatten() }

/// Robota dla wątku okna; można wołać skądkolwiek.
pub fn run(f: impl FnOnce(&Rc<Win>) + Send + 'static) { lock(&TASKS).push_back(Box::new(f)); kick() }
fn kick() { let h = MAIN.load(SeqCst); if h != 0 { unsafe { let _ = PostMessageW(Some(HWND(h as _)), TASK, WPARAM(0), LPARAM(0)); } } }
pub fn event(kind: &str, data: J) { let j = json!({"kind": kind, "data": data}).to_string(); run(move |w| w.js(Page::Panel, &format!("window.__mb&&__mb.event({j})"))) }
pub fn reply(to: Page, id: i64, v: J) { let v = v.to_string(); run(move |w| w.js(to, &format!("__mb.reply({id},{v})"))) }

fn wide(s: &str, out: &mut [u16]) { let n = out.len() - 1; for (o, c) in out[..n].iter_mut().zip(s.encode_utf16()) { *o = c } }
fn shell_open(what: &str) { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL); } }
pub fn open(url: &str) { if hit(r"(?i)^https?://[^\s]+$", url) { shell_open(url) } }
pub fn open_folder(p: &Path) { if p.is_dir() { shell_open(&p.to_string_lossy()) } }
pub fn downloads_dir() -> String {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s }) }.unwrap_or_else(|| join(&std::env::var("USERPROFILE").unwrap_or_default(), "Downloads"))
}
/// Gra albo film na pełnym ekranie, prezentacja: wtedy aktualizacja czeka.
fn busy_screen() -> bool { unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| matches!(s.0, 2..=4)) }

impl Win {
    fn view(&self, p: Page, f: impl FnOnce(&WebView)) { match p { Page::Panel => if let Some(v) = self.ui.get() { f(v) }, Page::Tester => if let Some((_, v)) = &*self.tester.borrow() { f(v) } } }
    pub fn js(&self, p: Page, code: &str) { self.view(p, |v| { let _ = v.evaluate_script(code); }) }
    /// Pytanie do panelu; odpowiedź przychodzi jako JSON.
    pub fn ask(&self, code: &str, f: impl Fn(String) + Send + 'static) { self.view(Page::Panel, |v| { let _ = v.evaluate_script_with_callback(code, f); }) }
    fn dpi(&self, n: i32) -> i32 { n * unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32 / 96 }
    fn shown(&self) -> bool { unsafe { IsWindowVisible(self.hwnd) }.as_bool() }
    pub fn active(&self) -> bool { unsafe { GetForegroundWindow() == self.hwnd } }
    fn client(&self) -> (i32, i32) { let mut r = RECT::default(); unsafe { let _ = GetClientRect(self.hwnd, &mut r); } (r.right, r.bottom) }

    // ---- układ okna
    fn layout(&self) {
        let (w, h) = self.client();
        if w <= 0 || h <= 0 { return } // zminimalizowane
        let (head, on) = (self.dpi(36), self.web_shown.get());
        let side = if on { self.side.get().clamp(self.dpi(260), (w - self.dpi(320)).max(self.dpi(260))) } else { self.dpi(620) };
        let left = if on { (w - side - self.dpi(BAR)).max(0) } else { w };
        let put = |v: Option<&WebView>, x: i32, y: i32, w: i32, h: i32| if let Some(v) = v { let _ = v.set_bounds(Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into() }); };
        put(self.ui.get(), 0, 0, left, h);
        // schowana strona stoi za brzegiem okna, a nie jest ukryta: musi dalej normalnie działać
        put(self.web.get(), left + self.dpi(BAR) + if on { 0 } else { 50 }, head, side, h - head);
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
    pub fn browser_shown(&self) -> bool { self.web_shown.get() }
    pub fn show_browser(&self, on: bool) {
        if self.web_shown.replace(on) == on { return }
        if on && self.web.get().is_none() { self.wake_web(); if !self.busy.get() { self.browse_idle() } }
        if on { self.side.set((self.client().0 / 2).clamp(self.dpi(520), self.dpi(720))) }
        self.layout();
    }
    fn paint(&self) {
        unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut p);
            let (w, h) = self.client();
            let fill = |r: RECT, c: u32| { let b = CreateSolidBrush(COLORREF(c)); FillRect(dc, &r, b); let _ = DeleteObject(b.into()); };
            fill(RECT { left: 0, top: 0, right: w, bottom: h }, 0x120e0e);
            if self.web_shown.get() {
                let x = w - self.side.get().clamp(self.dpi(260), (w - self.dpi(320)).max(self.dpi(260)));
                fill(RECT { left: x - self.dpi(BAR), top: 0, right: x, bottom: h }, 0x342e2d);
                fill(RECT { left: x, top: 0, right: w, bottom: self.dpi(36) }, 0x1e1b1a);
                let f = CreateFontW(-self.dpi(13), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
                let old = SelectObject(dc, f.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0xa09290));
                let mut t: Vec<u16> = self.core.tr("bypass.city — tu klikasz captchę").encode_utf16().collect();
                DrawTextW(dc, &mut t, &mut RECT { left: x + self.dpi(12), top: 0, right: w, bottom: self.dpi(36) }, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
                SelectObject(dc, old);
                let _ = DeleteObject(f.into());
            }
            let _ = EndPaint(self.hwnd, &p);
        }
    }
    pub fn retitle(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }
    /// Schowane okno nie rysuje panelu, więc nie zużywa procesora ani karty graficznej.
    fn sleep(&self) {
        let on = cfg!(debug_assertions) && std::env::var_os("MEGABYPASS_DEBUG_PORT").is_some() || self.shown() && !unsafe { IsIconic(self.hwnd) }.as_bool();
        if let Some(v) = self.ui.get() {
            let _ = v.set_visible(on);
            let _ = v.set_memory_usage_level(if on { MemoryUsageLevel::Normal } else { MemoryUsageLevel::Low });
        }
        self.site_fit();
    }

    /// force: użytkownik sam chce okno. Inaczej aplikacja tylko prosi o uwagę (captcha): nie wyskakuje na wierzch
    /// i nie zabiera miejsca grze, tylko miga na pasku zadań.
    pub fn attention(&self, force: bool) {
        unsafe {
            if force {
                let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                let _ = SetForegroundWindow(self.hwnd);
                return;
            }
            if !self.shown() { let _ = ShowWindow(self.hwnd, SW_SHOWMINNOACTIVE); }
            let _ = FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: self.hwnd, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 });
        }
        self.balloon(&self.core.tr("Captcha do kliknięcia — otwórz MegaBypass."));
    }

    /// Złapany link czeka na nazwę folderu. Okna nie wyciągam na wierzch: miga tylko pasek zadań i wyskakuje dymek przy zegarze.
    pub fn ask_name(&self, tell: bool) {
        if unsafe { GetForegroundWindow() } == self.hwnd && self.shown() { return self.view(Page::Panel, |v| { let _ = v.focus(); }) } // klawiatura mogła zostać na otwartej stronie
        if !tell { return }
        if self.shown() { unsafe { let _ = FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: self.hwnd, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 }); } }
        self.balloon(&self.core.tr("Złapałem link mega. Kliknij i nazwij folder."));
    }

    // ---- ikona przy zegarze
    fn tray(&self, what: NOTIFY_ICON_MESSAGE, text: &str) {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: TRAY, hIcon: self.icon, dwInfoFlags: NIIF_USER | NIIF_LARGE_ICON, hBalloonIcon: self.icon, ..Default::default() };
        wide(APP_NAME, &mut n.szTip);
        if !text.is_empty() { n.uFlags |= NIF_INFO; wide(APP_NAME, &mut n.szInfoTitle); wide(text, &mut n.szInfo) }
        if self.quiet() && what != NIM_DELETE { return }
        unsafe { let _ = Shell_NotifyIconW(what, &n); }
    }
    pub fn balloon(&self, text: &str) { self.tray(NIM_MODIFY, text) }
    /// Testy: bez ikony, dymków i okna.
    fn quiet(&self) -> bool { std::env::var_os("MEGABYPASS_QUIET").is_some() }
    fn menu(&self) {
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(m, MF_STRING, 1, &HSTRING::from(self.core.tr("Pokaż MegaBypass")));
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(m, MF_STRING, 2, &HSTRING::from(self.core.tr("Zakończ")));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd); // bez tego menu nie znika po kliknięciu obok
            let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(m);
            match r.0 { 1 => self.attention(true), 2 => self.quit(), _ => {} }
        }
    }

    // ---- strona robocza (bypass.city, pasty)
    /// Strona robocza powstaje dopiero, gdy jest potrzebna: bez niej program zajmuje mniej pamięci.
    fn wake_web(&self) {
        if self.web.get().is_some() || self.waking.replace(true) { return }
        match work_view(self.hwnd, &self.core.data) {
            Ok(v) => { let _ = self.web.set(v); }
            Err(e) => event("log", json!({"type": "err", "text": format!("strona robocza: {e}")})),
        }
        self.waking.set(false);
        self.layout();
    }
    pub fn browse(&self, url: &str) {
        self.busy.set(true);
        *self.wanted.borrow_mut() = url.into();
        self.wake_web(); // w trakcie tworzenia mogło przyjść kolejne zlecenie, więc biorę ostatnie
        let url = self.wanted.borrow().clone();
        if let Some(v) = self.web.get() { let _ = v.load_url(&url); }
    }
    pub fn browse_idle(&self) {
        self.busy.set(false);
        let t = self.core.tr("Tu pojawi się bypass.city. Gdy strona poprosi o captchę, kliknij ją tutaj.").replace('&', "&amp;").replace('<', "&lt;");
        if let Some(v) = self.web.get() { let _ = v.load_html(&format!(r#"<!doctype html><html><body style="margin:0;height:100vh;display:grid;place-items:center;background:#0e0e12;color:#a2a3b2;font:15px 'Segoe UI',system-ui,sans-serif;text-align:center"><p>{t}</p></body></html>"#)); }
    }
    pub fn extract(&self, to: Page, id: i64, source: &str) {
        let done = move |r: String| {
            let mut v: J = serde_json::from_str::<J>(&r).ok().and_then(|v| serde_json::from_str(v.as_str()?).ok()).filter(J::is_object).unwrap_or(json!({}));
            for (k, d) in [("url", json!("")), ("urls", json!([]))] { if v.get(k).is_none() { v[k] = d } }
            reply(to, id, v);
        };
        if !self.web.get().is_some_and(|v| v.evaluate_script_with_callback(source, done).is_ok()) { reply(to, id, json!({"url": "", "urls": []})) }
    }
    /// Zdarzenia ze strony (kolejka window.__mbq z relay.js) i zmiany adresu.
    fn poll(&self) {
        if !self.busy.get() { return }
        if let Some(v) = self.web.get() {
            let _ = v.evaluate_script_with_callback("(function(){var q=window.__mbq||[];window.__mbq=[];return [location.href,q]})()", |r| {
                let Ok(v) = serde_json::from_str::<J>(&r) else { return };
                let url = v[0].as_str().unwrap_or("").to_string();
                run(move |w| if !url.is_empty() && *w.last_url.borrow() != url { *w.last_url.borrow_mut() = url.clone(); event("url", json!({"url": url})) });
                for m in v[1].as_array().into_iter().flatten() { event(js(m, "kind"), m["data"].clone()) }
            });
        }
    }

    // ---- strona przez proxy (zakładka „Strony”)
    /// Leży na panelu dokładnie w miejscu, które panel jej zostawił. W innej zakładce i w schowanym oknie jest ukryta.
    pub fn site_place(&self, on: bool, at: [i32; 4]) { self.site_at.set((on, at)); self.site_fit() }
    fn site_fit(&self) {
        let (on, [mut x, mut y, mut w, mut h]) = self.site_at.get();
        if let Some(m) = &self.site_mask.borrow().0 { let (a, b) = m.trim(); (x, y, w, h) = (x + a / 2, y + b / 2, w - a, h - b) }
        let awake = cfg!(debug_assertions) && std::env::var_os("MEGABYPASS_DEBUG_PORT").is_some() || self.shown() && !unsafe { IsIconic(self.hwnd) }.as_bool();
        if let Some(v) = &*self.site.borrow() {
            if on { let _ = v.set_bounds(Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into() }); }
            let _ = v.set_visible(on && awake);
        }
    }
    pub fn site_open(&self, url: &str) -> Result<(), String> {
        self.site_tries.set(0);
        if self.site.borrow().is_none() || self.core.web.stale() { return self.site_make(url) }
        self.site_go(url);
        Ok(())
    }
    /// Nowa przeglądarka w trybie prywatnym, a poprzednia znika razem ze wszystkim, co strony w niej zapisały.
    fn site_make(&self, url: &str) -> Result<(), String> {
        *self.site_url.borrow_mut() = url.into();
        if self.site_making.replace(true) { return Ok(()) } // już powstaje i zaraz otworzy ten adres
        self.site_nav.set(self.site_nav.get() + 1); // spóźnione wieści ze starej już się nie liczą
        self.site_load.set(true);
        self.core.web.open.store(true, SeqCst);
        self.site_drop();
        let mask = (self.core.web.mask(), sites_dir(&self.core.data).join(format!("{:x}", random())));
        let made = self.core.web.port().map_err(|e| io_text(&e)).and_then(|port| site_view(self.hwnd, &mask.1, port, mask.0.as_ref()).map_err(|e| e.to_string()));
        *self.site_mask.borrow_mut() = mask;
        self.site_making.set(false);
        match made {
            Ok(v) if self.core.web.open.load(SeqCst) => {
                if self.core.web.stale() { // w trakcie tworzenia ktoś wybrał następne
                    drop(v);
                    let url = self.site_url.borrow().clone();
                    return self.site_make(&url);
                }
                *self.site.borrow_mut() = Some(v);
                self.site_fit();
                let url = self.site_url.borrow().clone();
                self.site_go(&url);
                Ok(())
            }
            Ok(v) => { drop(v); self.site_drop(); Ok(()) } // ktoś ją w tym czasie zamknął
            Err(e) => { self.site_do("close"); Err(e) }
        }
    }
    /// Zamyka przeglądarkę. Jej folder też znika, gdy tylko Windows go puści.
    fn site_drop(&self) {
        let old = self.site.borrow_mut().take();
        if let Some(v) = &old { wipe(v) }
        drop(old);
        let (_, dir) = self.site_mask.take();
        if dir != PathBuf::new() { spawn(move || for _ in 0..40 { nap(0.5); if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() { return } }) }
    }
    /// Strona idzie teraz przez inne proxy. Żeby nie łączyła go z poprzednim, zaczyna od czystej przeglądarki (da się to wyłączyć).
    fn site_moved(&self, url: &str) {
        if !self.core.web.fresh() { return self.site_go(url) }
        let url = if self.core.web.masked() { mask::clean(url) } else { url.into() };
        if self.site_make(&url).is_err() { event("web", json!({"what": "failed"})) }
    }
    fn site_go(&self, url: &str) {
        *self.site_url.borrow_mut() = url.into();
        self.site_load.set(true);
        if let Some(v) = &*self.site.borrow() { let _ = v.load_url(url); }
        self.site_tell();
    }
    pub fn core_web(&self) -> &crate::web::Web { &self.core.web }
    pub fn site_do(&self, what: &str) {
        if what == "close" {
            self.site_drop();
            self.core.web.open.store(false, SeqCst);
            self.site_load.set(false);
            self.site_url.borrow_mut().clear();
            return self.site_tell();
        }
        if what == "hush" { // zaraz przyjdzie nowa przeglądarka: błędy starej już nikogo nie obchodzą
            if !self.core.web.fresh() { return }
            self.site_nav.set(self.site_nav.get() + 1);
            if let Some(v) = &*self.site.borrow() { let _ = unsafe { v.webview().Stop() }; }
            self.site_load.set(true);
            return self.site_tell();
        }
        if what == "dead" { // proxy padło w trakcie, web.rs wybrał już następne
            if self.site_making.get() || self.site.borrow().is_none() || self.site_tries.get() >= 6 { return }
            self.site_tries.set(self.site_tries.get() + 1);
            let url = self.site_url.borrow().clone();
            return self.site_moved(&url);
        }
        self.site_tries.set(0);
        let again = self.site_url.borrow().clone();
        if (what == "again" || what == "reload" && self.core.web.stale()) && !again.is_empty() { return self.site_moved(&again) } // po zmianie proxy, także gdy na ekranie jest strona błędu
        if let Some(v) = &*self.site.borrow() { let w = v.webview(); let _ = unsafe { match what { "back" => w.GoBack(), "forward" => w.GoForward(), "reload" => w.Reload(), "stop" => w.Stop(), _ => Ok(()) } }; }
    }
    /// Adres, tytuł i strzałki dla paska w panelu.
    fn site_tell(&self) {
        if self.site_making.get() { return }
        let s = self.site.borrow();
        let Some(v) = &*s else { return event("web", json!({"what": "page", "open": false})) };
        let (mut url, mut title, mut back, mut fwd) = (PWSTR::null(), PWSTR::null(), BOOL(0), BOOL(0));
        let w = v.webview();
        let (url, title) = unsafe {
            let _ = (w.Source(&mut url), w.DocumentTitle(&mut title), w.CanGoBack(&mut back), w.CanGoForward(&mut fwd));
            (take_pwstr(url), take_pwstr(title))
        };
        let url = if self.site_load.get() || !url.starts_with("http") { self.site_url.borrow().clone() } else { url };
        event("web", json!({"what": "page", "open": true, "url": url, "title": title, "loading": self.site_load.get(), "back": back.as_bool(), "fwd": fwd.as_bool()}));
    }
    fn site_start(&self, url: String) {
        let nav = self.site_nav.get() + 1;
        *self.site_url.borrow_mut() = url;
        self.site_nav.set(nav);
        self.site_load.set(true);
        self.site_file.set(false);
        self.site_seen.set(false);
        self.site_tell();
        // proxy potrafi połączyć i zamilknąć: po 20 sekundach bez ani kawałka strony nie ma na co czekać
        spawn(move || {
            nap(20.0);
            run(move |w| if w.site_nav.get() == nav && w.site_load.get() && !w.site_seen.get() && !w.site_file.get() {
                w.site_nav.set(nav + 1);
                if let Some(v) = &*w.site.borrow() { let _ = unsafe { v.webview().Stop() }; }
                w.site_done(false)
            })
        });
    }
    /// Kliknięty plik zgłasza się najpierw jako nieudana strona, a dopiero po chwili jako pobieranie. Kliknięcie czegoś innego
    /// w trakcie też wygląda jak awaria. Dlatego chwilę czekam, zanim obwinię proxy.
    fn site_doubt(&self) {
        let nav = self.site_nav.get();
        spawn(move || {
            nap(0.5);
            run(move |w| if w.site_file.replace(false) { w.site_stay() } else if w.site_nav.get() == nav { w.site_done(false) })
        });
    }
    /// Zamiast nowej strony był plik albo ktoś przerwał: na ekranie zostaje poprzednia.
    fn site_stay(&self) {
        let mut url = PWSTR::null();
        if let Some(v) = &*self.site.borrow() { let _ = unsafe { v.webview().Source(&mut url) }; }
        let url = take_pwstr(url);
        if url.starts_with("http") { *self.site_url.borrow_mut() = url }
        self.site_load.set(false);
        self.site_tell();
    }
    /// Koniec ładowania. Gdy proxy zawiodło, następne próbuje jeszcze raz, najwyżej sześć razy.
    fn site_done(&self, ok: bool) {
        if !ok {
            self.site_tries.set(self.site_tries.get() + 1);
            if self.site_tries.get() <= 6 && self.core.web.failed() {
                event("web", json!({"what": "switched"}));
                let url = self.site_url.borrow().clone();
                return self.site_moved(&url);
            }
            event("web", json!({"what": "failed"}));
        } else { self.site_tries.set(0) }
        self.site_load.set(false);
        self.site_tell();
    }

    // ---- okna wyboru
    fn owner(&self, p: Page) -> Handle { Handle(match (p, &*self.tester.borrow()) { (Page::Tester, Some((h, _))) => *h, _ => self.hwnd }) }
    pub fn pick_folder(&self, p: Page, title: &str, start: &str) -> Option<String> {
        let mut d = rfd::FileDialog::new().set_title(title).set_parent(&Dialog(self.owner(p)));
        if is_dir(start) { d = d.set_directory(norm(start)) }
        d.pick_folder().map(|p| norm(&p.to_string_lossy()))
    }
    pub fn pick_files(&self, p: Page, title: &str) -> Option<Vec<PathBuf>> { rfd::FileDialog::new().set_title(title).set_parent(&Dialog(self.owner(p))).add_filter("*.txt", &["txt"]).add_filter("*.*", &["*"]).pick_files() }
    pub fn save_as(&self, p: Page, name: &str) -> Option<String> { rfd::FileDialog::new().set_parent(&Dialog(self.owner(p))).set_file_name(name).add_filter("*.txt", &["txt"]).save_file().map(|p| p.to_string_lossy().into_owned()) }

    // ---- schowek
    /// Schowek się zmienił. Czytam chwilę później: otwarty od razu przeszkadzałby programowi, który właśnie kopiuje.
    fn copied(&self) { self.clip_tries.set(12); unsafe { SetTimer(Some(self.hwnd), CLIP, 250, None); } }
    fn clipboard(&self) {
        let stop = || unsafe { let _ = KillTimer(Some(self.hwnd), CLIP); };
        if !self.core.settings.on("clip") { return stop() }
        let text = unsafe {
            if OpenClipboard(Some(self.hwnd)).is_err() { // ktoś go trzyma: zegar spróbuje jeszcze raz
                self.clip_tries.set(self.clip_tries.get().saturating_sub(1));
                if self.clip_tries.get() == 0 { stop() }
                return;
            }
            stop();
            let t = GetClipboardData(13).ok().and_then(|h| { // 13 = tekst Unicode
                let m = HGLOBAL(h.0);
                let p = GlobalLock(m) as *const u16;
                if p.is_null() { return None }
                let max = GlobalSize(m) / 2;
                let s = std::slice::from_raw_parts(p, max.min(20001));
                let t = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]);
                let _ = GlobalUnlock(m);
                Some(t)
            });
            let _ = CloseClipboard();
            t.unwrap_or_default()
        };
        if text.is_empty() || text.chars().count() > 20000 || !text.contains("http") || *self.last_clip.borrow() == text { return }
        *self.last_clip.borrow_mut() = text.clone();
        event("incoming", json!({"text": text}));
    }

    // ---- aktualizacje
    /// Krótko po starcie, potem co 6 godzin. W czasie gry na pełnym ekranie nic nie robi.
    fn update_tick(&self) {
        let (s, up) = (&self.core.settings, &self.core.updater);
        if busy_screen() { self.calm.set(0); return }
        self.upd_left.set(self.upd_left.get() - 1);
        if self.upd_left.get() <= 0 { self.upd_left.set(720); up.check(s.on("update")) }
        // sam instaluję dopiero po 3 minutach spokoju: okno schowane i nic się nie pobiera
        if !s.on("update") || !up.may_auto() || self.shown() || !self.core.idle() || self.core.recap.waiting() { self.calm.set(0); return }
        self.view(Page::Panel, |v| { let _ = v.evaluate_script_with_callback("typeof running === 'undefined' || !!running", |r| run(move |w| {
            w.calm.set(if r == "false" { w.calm.get() + 1 } else { 0 });
            if w.calm.get() >= 6 && !w.shown() && w.core.idle() && !w.core.recap.waiting() { w.update_now() }
        })); });
    }
    pub fn update_state(&self, s: J) {
        let state = js(&s, "state").to_string();
        if matches!(state.as_str(), "latest" | "error") { self.core.want_update.store(false, SeqCst) } // nie ma czego instalować: następna wersja nie może zamknąć programu bez pytania
        event("update", s);
        if state == "ready" && self.core.want_update.load(SeqCst) { self.update_now() }
    }
    pub fn update_now(&self) {
        if self.core.recap.waiting() { return self.core.want_update.store(true, SeqCst) } // najpierw ktoś musi zobaczyć, co się pobrało
        if self.quitting.get() || self.updating.replace(true) { return }
        self.core.want_update.store(false, SeqCst);
        let core = self.core.clone();
        spawn(move || { // najpierw pobieranie staje i zapisuje postęp, dopiero potem rusza instalator
            let was = core.hold();
            run(move |w| {
                w.updating.set(false);
                if w.quitting.get() { return }
                match w.core.updater.launch(w.shown()) {
                    Ok(()) => w.quit(),
                    Err(e) => { let c = w.core.clone(); spawn(move || c.release(was)); w.core.updater.fail(e.text()) }
                }
            });
        });
    }

    // ---- zamykanie
    /// Najpierw panel oddaje linki, kolejkę i ustawienia, dopiero potem wszystko się zamyka.
    pub fn quit(&self) {
        if self.quitting.replace(true) { return }
        self.deadline(10.0, "panel albo silnik nie oddał sterowania");
        self.core.settings.set("win", json!(self.geometry()));
        unsafe { SetTimer(Some(self.hwnd), EXIT, 1500, None); } // panel nie odpowiada: zostaje to, co zapisał na bieżąco
        let asked = self.ui.get().is_some_and(|v| v.evaluate_script_with_callback("typeof exitState === 'function' ? exitState() : ''", |r| run(move |w| {
            if let Some(s) = serde_json::from_str::<J>(&r).ok().and_then(|v| serde_json::from_str::<J>(v.as_str()?).ok()) {
                if s["settings"].is_object() { w.core.save_settings(&s["settings"]) }
                if s["proxy"].is_object() { w.core.proxy.remember(&s["proxy"]); }
            }
            w.finish();
        })).is_ok());
        if !asked { self.finish() }
    }
    fn finish(&self) {
        self.tray(NIM_DELETE, "");
        unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
        self.core.close();
        leave() // bez PostQuitMessage: strona w trakcie tworzenia ma własną pętlę komunikatów i połknęłaby WM_QUIT
    }
    /// Zamykany program nie może zostać w tle: po czasie kończy się sam i zapisuje, gdzie stanął.
    fn deadline(&self, s: f64, why: &'static str) {
        let file = self.core.data.join("zamykanie.txt");
        spawn(move || {
            nap(s);
            let _ = std::fs::write(file, why);
            leave()
        });
    }
    fn geometry(&self) -> String {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe { let _ = GetWindowPlacement(self.hwnd, &mut p); }
        let r = p.rcNormalPosition;
        format!("{},{},{},{},{}", r.left, r.top, r.right, r.bottom, (p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || p.flags.0 & 2 != 0) as i32)
    }

    // ---- osobne okno testera proxy
    pub fn show_tester(&self) {
        if let Some((h, _)) = &*self.tester.borrow() { unsafe { let _ = ShowWindow(*h, SW_RESTORE); let _ = SetForegroundWindow(*h); } return }
        unsafe {
            let title = HSTRING::from(format!("{} — {APP_NAME}", self.core.tr("Tester proxy")));
            let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), &class("Tester"), &title, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, self.dpi(1340), self.dpi(760), None, None, None, None) else { return };
            dress(h, self.icon);
            match view(h, &self.data, Page::Tester, "tester.html", (self.dpi(1340), self.dpi(760))) {
                Ok(v) => { *self.tester.borrow_mut() = Some((h, v)); if !self.quiet() { let _ = ShowWindow(h, SW_SHOW); } fit_tester(h) }
                Err(_) => { let _ = DestroyWindow(h); }
            }
        }
    }
}
fn fit_tester(h: HWND) {
    let Some(w) = me() else { return };
    let mut r = RECT::default();
    unsafe { let _ = GetClientRect(h, &mut r); }
    if r.right > 0 { w.view(Page::Tester, |v| { let _ = v.set_bounds(Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(r.right as u32, r.bottom as u32).into() }); }) }
}
struct Dialog(Handle);
impl HasWindowHandle for Dialog { fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> { self.0.window_handle() } }
impl raw_window_handle::HasDisplayHandle for Dialog { fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, HandleError> { Ok(raw_window_handle::DisplayHandle::windows()) } }

// ------------------------------------------------------------------ widoki
fn browser_args() -> String {
    // panel i strona robocza mają działać także wtedy, gdy okno jest schowane albo zasłonięte
    let mut a = "--disable-features=msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows".to_string();
    if cfg!(debug_assertions) { if let Ok(p) = std::env::var("MEGABYPASS_DEBUG_PORT") { a += &format!(" --remote-debugging-port={p}") } }
    a
}
fn view(parent: HWND, data: &Path, page: Page, file: &str, size: (i32, i32)) -> wry::Result<WebView> {
    let mut ctx = WebContext::new(Some(data.join("webview")));
    let v = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_bounds(Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(size.0.max(1) as u32, size.1.max(1) as u32).into() })
        .with_background_color((14, 14, 18, 255)).with_devtools(cfg!(debug_assertions)).with_additional_browser_args(browser_args()).with_default_context_menus(false).with_browser_accelerator_keys(false).with_hotkeys_zoom(false).with_clipboard(true)
        .with_asynchronous_custom_protocol("mb".into(), |_, q, r| {
            let path = q.uri().path().to_string();
            spawn(move || r.respond(match app::page_file(&path) {
                Some((kind, body)) => Response::builder().header("Content-Type", kind).header("Cache-Control", "no-store").body(body),
                None => Response::builder().status(404).body(vec![]),
            }.unwrap_or_default()));
        })
        .with_ipc_handler(move |m: Request<String>| {
            if !m.uri().to_string().starts_with("http://mb.localhost/") { return }
            let Ok(J::Array(mut a)) = serde_json::from_str::<J>(m.body()) else { return };
            if a.len() != 3 { return }
            let args = a.pop().unwrap_or_default();
            run(move |w| { let core = w.core.clone(); core.call(w, page, a[0].as_i64().unwrap_or(0), a[1].as_str().unwrap_or(""), args) });
        })
        .with_navigation_handler(|u| u.starts_with("http://mb.localhost/") || u.starts_with("mb://"))
        .with_new_window_req_handler(|u, _| { open(&u); NewWindowResponse::Deny })
        .with_url(format!("mb://localhost/{file}"))
        .build_as_child(&Handle(parent))?;
    unsafe {
        let mut t = 0;
        let _ = v.webview().add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, _| { run(move |w| w.view(page, |v| { let _ = v.reload(); })); Ok(()) })), &mut t);
    }
    Ok(v)
}
/// Strona robocza. Linku mega nie otwieram, tylko go łapię; wyskakujące okna i pobierania są blokowane.
fn work_view(parent: HWND, data: &Path) -> wry::Result<WebView> {
    let text = |n: &str| UI.get_file(n).and_then(|f| f.contents_utf8()).unwrap_or("");
    let guard = |n: &str| format!(r"if(/(^|\.)(bypass\.city|adbypass\.org)$/.test(location.hostname)){{{}}}", text(n));
    let mut ctx = WebContext::new(Some(data.join("webview")));
    let v = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_bounds(Rect { position: PhysicalPosition::new(4000, 0).into(), size: PhysicalSize::new(620, 800).into() })
        .with_background_color((14, 14, 18, 255)).with_devtools(cfg!(debug_assertions)).with_additional_browser_args(browser_args()).with_focused(false)
        .with_initialization_script_for_main_only(guard("hook.js"), true).with_initialization_script_for_main_only(guard("relay.js"), true)
        .with_navigation_handler(|u| { if hit(MEGA, &u) { event("url", json!({"url": u})); return false } true })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(|e, u| if matches!(e, PageLoadEvent::Finished) { event("loaded", json!({"url": u})) })
        .build_as_child(&Handle(parent))?;
    unsafe {
        let mut t = 0;
        let _ = v.webview().add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? } Ok(()) })), &mut t);
        let _ = v.webview().add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(|_, _| { run(|w| if let Some(v) = w.web.get() { let _ = v.reload(); }); Ok(()) })), &mut t);
    }
    Ok(v)
}

fn sites_dir(data: &Path) -> PathBuf { data.join("webview-strony") }
/// Zapisane dane stron z tej sesji: ciasteczka, pamięć stron, pliki podręczne.
fn wipe(v: &WebView) { let _ = v.clear_all_browsing_data(); }
/// Strefa czasu dla strony i dla każdej ramki z innej strony. Te działają w osobnych procesach, więc czekają na starcie, aż dostaną swoją.
fn zone(v: &WebView, zone: String) -> windows::core::Result<()> {
    unsafe fn call(w: &ICoreWebView2_11, session: &str, method: &str, args: &str) {
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = w.CallDevToolsProtocolMethodForSession(&HSTRING::from(session), &HSTRING::from(method), &HSTRING::from(args), &done);
    }
    const FRAMES: (&str, &str) = ("Target.setAutoAttach", r#"{"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}"#);
    unsafe {
        let (mut t, w) = (0, v.webview().cast::<ICoreWebView2_11>()?);
        let zone2 = zone.clone();
        w.GetDevToolsProtocolEventReceiver(w!("Target.attachedToTarget"))?.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |w, a| {
            let (Some(w), Some(a)) = (w, a) else { return Ok(()) };
            let mut s = PWSTR::null();
            a.ParameterObjectAsJson(&mut s)?;
            let e: J = serde_json::from_str(&take_pwstr(s)).unwrap_or(J::Null);
            let (w, id) = (w.cast::<ICoreWebView2_11>()?, js(&e, "sessionId"));
            call(&w, id, "Emulation.setTimezoneOverride", &zone2);
            call(&w, id, FRAMES.0, FRAMES.1);
            call(&w, id, "Runtime.runIfWaitingForDebugger", "{}"); // bez tego ramka stałaby w miejscu
            Ok(())
        })), &mut t)?;
        call(&w, "", "Emulation.setTimezoneOverride", &zone);
        call(&w, "", FRAMES.0, FRAMES.1);
    }
    Ok(())
}
/// Okno ze stroną z internetu. Osobne dane (tryb prywatny) i całe połączenie tylko przez nasz serwer proxy: także to, co strona
/// chciałaby wysłać bokiem (WebRTC, QUIC, adresy tego komputera).
fn site_view(parent: HWND, dir: &Path, port: u16, mask: Option<&Mask>) -> wry::Result<WebView> {
    let mut args = format!("--disable-features=msWebOOUI,msPdfOOUI --proxy-server=http://127.0.0.1:{port} --proxy-bypass-list=<-loopback> --force-webrtc-ip-handling-policy=disable_non_proxied_udp --disable-quic");
    if cfg!(debug_assertions) { if let Some(p) = std::env::var("MEGABYPASS_DEBUG_PORT").ok().and_then(|p| p.parse::<u16>().ok()) { args += &format!(" --remote-debugging-port={} --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows", p + 2000) } } // ukryta strona w testach nie może zwalniać
    // folder za każdym razem nowy: w używanym Edge nie pozwala zmienić ustawień, dopóki poprzednia przeglądarka się nie zamknie
    let mut ctx = WebContext::new(Some(dir.into()));
    let mut b = WebViewBuilder::new_with_web_context(&mut ctx);
    if let Some(m) = mask { args += m.args(); b = b.with_initialization_script_for_main_only(m.script(), false) }
    let v = b
        .with_bounds(Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(800, 600).into() })
        .with_visible(false).with_incognito(true).with_theme(wry::Theme::Dark).with_background_color((14, 14, 18, 255)).with_devtools(cfg!(debug_assertions)).with_additional_browser_args(args).with_autoplay(false).with_hotkeys_zoom(true)
        .with_navigation_handler(|u| {
            if hit(MEGA, &u) { event("web", json!({"what": "mega", "url": u})); return false }
            let ok = hit(r"(?i)^(https?://|about:|blob:|data:)", &u);
            if ok && hit(r"(?i)^https?://", &u) { run(move |w| w.site_start(u)) }
            ok
        })
        .with_document_title_changed_handler(|_| run(|w| w.site_tell()))
        // przez obce proxy nieszyfrowany plik mógłby zostać podmieniony
        .with_download_started_handler(|u, p| {
            let ok = !hit(r"(?i)^http://", &u);
            run(|w| w.site_file.set(true));
            event("web", json!({"what": if ok { "download" } else { "nodownload" }, "file": p.file_name().map(|f| f.to_string_lossy().into_owned())}));
            ok
        })
        .with_download_completed_handler(|_, p, ok| event("web", json!({"what": if ok { "downloaded" } else { "downfail" }, "file": p.map(|p| p.to_string_lossy().into_owned())})))
        .build_as_child(&Handle(parent))?;
    if let Some(m) = mask { let _ = zone(&v, m.zone()); }
    unsafe {
        let (mut t, w) = (0, v.webview());
        let _ = w.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? } Ok(()) })), &mut t);
        let _ = w.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(|_, _| { run(|w| w.site_do("reload")); Ok(()) })), &mut t);
        let _ = w.add_ContentLoading(&ContentLoadingEventHandler::create(Box::new(|_, _| { run(|w| {
            w.site_seen.set(true);
            // strona bez własnego tła zakłada, że pod spodem jest biało; do tej chwili było ciemno, żeby nie błyskało
            if w.site_url.borrow().starts_with("http") { if let Some(v) = &*w.site.borrow() { let _ = v.set_background_color((255, 255, 255, 255)); } }
        }); Ok(()) })), &mut t);
        let _ = w.add_SourceChanged(&SourceChangedEventHandler::create(Box::new(|_, _| { run(|w| w.site_tell()); Ok(()) })), &mut t);
        let _ = w.add_HistoryChanged(&HistoryChangedEventHandler::create(Box::new(|_, _| { run(|w| w.site_tell()); Ok(()) })), &mut t);
        let _ = w.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(|_, a| {
            let Some(a) = a else { return Ok(()) };
            let (mut ok, mut why, mut http) = (BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS(0), 0);
            a.IsSuccess(&mut ok)?;
            a.WebErrorStatus(&mut why)?;
            if let Ok(a) = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>() { let _ = a.HttpStatusCode(&mut http); }
            // przerwane przez kliknięcie czegoś innego to nie awaria, a 404 to też odpowiedź strony
            if why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { let ok = ok.as_bool() || http > 0; run(move |w| if ok { w.site_done(true) } else { w.site_doubt() }) } else { run(|w| w.site_stay()) }
            Ok(())
        })), &mut t);
        // nowe karty otwieram w tym samym miejscu, a okna, których nikt nie kliknął, wcale
        let _ = w.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, a| {
            let Some(a) = a else { return Ok(()) };
            let (mut by_user, mut u) = (BOOL(0), PWSTR::null());
            a.IsUserInitiated(&mut by_user)?;
            a.Uri(&mut u)?;
            a.SetHandled(true)?;
            let u = take_pwstr(u);
            if by_user.as_bool() && hit(r"(?i)^https?://", &u) { run(move |w| if let Some(v) = &*w.site.borrow() { let _ = v.load_url(&u); }) }
            Ok(())
        })), &mut t);
        // zły certyfikat = ktoś po drodze podgląda stronę; nie daję przycisku „wejdź mimo to”
        if let Ok(w) = w.cast::<ICoreWebView2_14>() {
            let _ = w.add_ServerCertificateErrorDetected(&ServerCertificateErrorDetectedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)? } Ok(()) })), &mut t);
        }
    }
    Ok(v)
}

// ------------------------------------------------------------------ Windows
/// Osobne dane = osobna kopia programu (testy nie ruszają tej używanej na co dzień).
fn class(kind: &str) -> HSTRING { HSTRING::from(format!("{APP_ID}{kind}{}", std::env::var("MEGABYPASS_DATA").map_or(String::new(), |d| hex(d.as_bytes()).chars().rev().take(40).collect()))) }
fn dress(h: HWND, icon: HICON) {
    unsafe {
        let dark = 1i32;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        for k in [0, 1] { SendMessageW(h, WM_SETICON, Some(WPARAM(k)), Some(LPARAM(icon.0 as isize))); }
    }
}
/// Miejsce okna z ostatniego razu; rozumie też zapis z wersji 1.x (saveGeometry z Qt).
fn placement(s: &str, scale: i32) -> Option<(RECT, bool)> {
    let v: Vec<i32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
    let (r, max) = if v.len() == 5 { (RECT { left: v[0], top: v[1], right: v[2], bottom: v[3] }, v[4] != 0) } else {
        let b = b64_dec(s).filter(|b| b.len() > 45 && b.starts_with(&[1, 0xd9, 0xd0, 0xcb]))?;
        let n = |i: usize| i32::from_be_bytes(b[i..i + 4].try_into().unwrap()) * scale / 96;
        (RECT { left: n(24), top: n(28) - 31 * scale / 96, right: n(32), bottom: n(36) }, b[44] != 0)
    };
    (r.right - r.left > 300 && r.bottom - r.top > 200 && r.right - r.left < 20000 && unsafe { !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() }).then_some((r, max))
}
unsafe extern "system" fn tester_proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match m {
        WM_SIZE => fit_tester(h),
        WM_MOVE => if let Some(w) = me() { w.view(Page::Tester, |v| { let _ = v.controller().NotifyParentWindowPositionChanged(); }) },
        WM_SETFOCUS => if let Some(w) = me() { w.view(Page::Tester, |v| { let _ = v.focus(); }) },
        WM_CLOSE => { if let Some(w) = me() { w.core.proxy.stop(); let old = w.tester.borrow_mut().take(); drop(old) } let _ = DestroyWindow(h); return LRESULT(0) }
        _ => {}
    }
    DefWindowProcW(h, m, a, b)
}
unsafe extern "system" fn main_proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let Some(w) = me() else { return DefWindowProcW(h, m, a, b) };
    let x = (b.0 & 0xffff) as i16 as i32;
    let bar = || { let (total, _) = w.client(); let left = total - w.side.get() - w.dpi(BAR); w.web_shown.get() && (left - 2..left + w.dpi(BAR) + 2).contains(&x) };
    match m {
        TASK => { while let Some(t) = { let mut q = lock(&TASKS); q.pop_front() } { t(&w) } }
        TRAY => match (b.0 & 0xffff) as u32 { WM_LBUTTONUP | NIN_BALLOONUSERCLICK => w.attention(true), WM_RBUTTONUP => w.menu(), _ => {} },
        SHOW => w.attention(true),
        WM_SIZE => { w.layout(); w.sleep() }
        WM_SHOWWINDOW => run(|w| w.sleep()),
        WM_MOVE => for v in [w.ui.get(), w.web.get(), w.site.borrow().as_ref()].into_iter().flatten() { let _ = v.controller().NotifyParentWindowPositionChanged(); },
        WM_SETFOCUS => { w.view(Page::Panel, |v| { let _ = v.focus(); }); return LRESULT(0) }
        WM_DPICHANGED => { let r = &*(b.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); w.layout() }
        WM_PAINT => { w.paint(); return LRESULT(0) }
        WM_ERASEBKGND => { dark(h, a); return LRESULT(1) }
        WM_LBUTTONDOWN => if bar() { w.drag.set(true); SetCapture(h); },
        WM_MOUSEMOVE => { if bar() || w.drag.get() { SetCursor(LoadCursorW(None, IDC_SIZEWE).ok()); } if w.drag.get() { let (t, _) = w.client(); w.side.set((t - x).clamp(w.dpi(260), (t - w.dpi(320)).max(w.dpi(260)))); w.layout() } }
        WM_LBUTTONUP => if w.drag.replace(false) { let _ = ReleaseCapture(); },
        WM_CLIPBOARDUPDATE => w.copied(),
        WM_TIMER => match a.0 { POLL => w.poll(), UPDATE => w.update_tick(), CLIP => w.clipboard(), EXIT => { let _ = KillTimer(Some(h), EXIT); w.finish() } _ => {} },
        WM_CLOSE => {
            if !w.core.settings.on("tray") { w.quit() } else {
                let _ = ShowWindow(h, SW_HIDE);
                if !w.hinted.replace(true) { w.balloon(&w.core.tr("Działam dalej w tle. Ikona jest przy zegarze.")) }
            }
            return LRESULT(0);
        }
        WM_ENDSESSION => if a.0 != 0 { w.core.settings.set("win", json!(w.geometry())); w.core.close() }, // Windows się zamyka
        m if m != 0 && m == TASKBAR.load(SeqCst) => w.tray(NIM_ADD, ""), // Eksplorator wstał od nowa
        _ => {}
    }
    DefWindowProcW(h, m, a, b)
}
/// Ciemne tło od pierwszej klatki, zanim panel zdąży się narysować.
unsafe fn dark(h: HWND, dc: WPARAM) {
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let b = CreateSolidBrush(COLORREF(0x120e0e));
    FillRect(HDC(dc.0 as _), &r, b);
    let _ = DeleteObject(b.into());
}
/// Okienko, które wry kładzie na całym oknie na czas startu przeglądarki. Jego własne nic nie maluje i przez kilka sekund
/// świeci na biało, więc rejestruję tę samą klasę pierwszy, z ciemnym tłem. Fokus przekazuje dalej tak jak oryginał.
unsafe extern "system" fn holder_proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    if m == WM_SETFOCUS { if let Ok(c) = GetWindow(h, GW_CHILD) { let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(c)); } }
    if m == WM_ERASEBKGND { dark(h, a); return LRESULT(1) }
    DefWindowProcW(h, m, a, b)
}
fn load_icon() -> HICON { unsafe { CreateIconFromResourceEx(UI.get_file("icon128.png").map_or(&[][..], |f| f.contents()), true, 0x30000, 0, 0, LR_DEFAULTCOLOR) }.unwrap_or_default() }

/// Jedna kopia naraz: druga tylko pokazuje okno pierwszej. true = już działa.
pub fn already_running() -> bool {
    unsafe {
        std::mem::forget(CreateMutexW(None, false, &class("Jedna"))); // trzymam do końca programu
        if GetLastError() != ERROR_ALREADY_EXISTS { return false }
        for _ in 0..50 { // pierwsza kopia może dopiero wstawać
            if let Ok(h) = FindWindowW(&class("Okno"), None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(h), SHOW, WPARAM(0), LPARAM(0));
                break;
            }
            nap(0.1);
        }
        true
    }
}
fn fatal(text: &str) -> ! { if std::env::var_os("MEGABYPASS_QUIET").is_none() { unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP_NAME), MB_ICONERROR); } } std::process::exit(1) }

/// Całe życie okna. ready dostaje je, gdy wszystko już stoi.
pub fn start(core: Arc<Core>, hidden: bool, ready: impl FnOnce(&Rc<Win>)) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID));
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        TASKBAR.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst);
        let (inst, icon) = (HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0), load_icon());
        for (name, f) in [("Okno", main_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), ("Tester", tester_proc)] {
            let c = class(name);
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(f), hInstance: inst, hIcon: icon, hIconSm: icon, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hbrBackground: CreateSolidBrush(COLORREF(0x120e0e)), lpszClassName: PCWSTR(c.as_ptr()), ..Default::default() });
        }
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_HREDRAW | CS_VREDRAW, lpfnWndProc: Some(holder_proc), hInstance: inst, lpszClassName: w!("WRY_WEBVIEW"), ..Default::default() });
        let scale = GetDpiForSystem().max(96) as i32;
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let (dw, dh) = ((1560 * scale / 96).min(aw), (940 * scale / 96).min(ah));
        let centre = RECT { left: area.left + (aw - dw) / 2, top: area.top + (ah - dh) / 2, right: area.left + (aw + dw) / 2, bottom: area.top + (ah + dh) / 2 };
        let (r, max) = placement(&core.settings.text("win"), scale).unwrap_or((centre, false));
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), &class("Okno"), &HSTRING::from(APP_NAME), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst), None) else { fatal("Nie udało się otworzyć okna.") };
        dress(hwnd, icon);
        let data = core.data.clone();
        { let d = sites_dir(&core.data); spawn(move || { let _ = std::fs::remove_dir_all(d); }) } // resztki po nagłym zamknięciu
        let win = Rc::new(Win { hwnd, icon, core, ui: OnceCell::new(), web: OnceCell::new(), waking: Cell::new(false), updating: Cell::new(false), clip_tries: Cell::new(0), wanted: RefCell::new(String::new()), tester: RefCell::new(None), site: RefCell::new(None), site_at: Cell::new((false, [0; 4])), site_load: Cell::new(false), site_url: RefCell::default(), site_tries: Cell::new(0), site_file: Cell::new(false), site_nav: Cell::new(0), site_seen: Cell::new(false), site_making: Cell::new(false), site_mask: RefCell::default(), web_shown: Cell::new(false), side: Cell::new(600), drag: Cell::new(false), busy: Cell::new(false), quitting: Cell::new(false), hinted: Cell::new(false), calm: Cell::new(0), upd_left: Cell::new(1), last_clip: RefCell::default(), last_url: RefCell::default(), data: data.clone() });
        WIN.with(|w| *w.borrow_mut() = Some(win.clone()));
        if !hidden && !win.quiet() {
            // pokazuję dopiero zamalowane okno, żeby nie błysnęło na biało
            let cloak = |on: i32| { let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &on as *const _ as _, 4); };
            cloak(1);
            let _ = ShowWindow(hwnd, if max { SW_SHOWMAXIMIZED } else { SW_SHOW });
            let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW);
            cloak(0);
            let _ = SetForegroundWindow(hwnd);
        }
        match view(hwnd, &data, Page::Panel, "panel.html", win.client()) {
            Ok(v) => { let _ = win.ui.set(v); }
            Err(e) => fatal(&format!("MegaBypass potrzebuje składnika Microsoft Edge WebView2, a nie udało się go uruchomić.\n\nZainstaluj go ze strony: https://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n({e})")),
        }
        win.layout();
        win.sleep();
        win.tray(NIM_ADD, "");
        let _ = AddClipboardFormatListener(hwnd);
        SetTimer(Some(hwnd), POLL, 350, None);
        MAIN.store(hwnd.0 as isize, SeqCst);
        ready(&win);
        kick(); // to, co przyszło, zanim okno wstało
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
pub fn start_updates(w: &Win) { unsafe { SetTimer(Some(w.hwnd), UPDATE, 30_000, None); } }
