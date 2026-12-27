#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! MegaBypass by Yasaiek: wklejasz linki -> bypass.city (także przez pasty z kolejnym linkiem) -> link mega
//! -> własny silnik (mega.rs) pobiera do wybranego folderu. Interfejs: folder MegaBypass. Języki: folder jezyki.
mod app;
#[cfg(debug_assertions)]
mod compare;
mod convert;
mod films;
mod hosts;
mod mask;
mod mega;
mod net;
mod pace;
mod pages;
mod proxy;
mod recap;
mod server;
mod slow;
mod sort;
mod thumbs;
mod update;
mod util;
mod web;
mod window;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    #[cfg(debug_assertions)]
    if a.get(1).is_some_and(|x| x == "--compare") { return compare::main(&a[2], &a[3]) }
    if let Some(i) = a.iter().position(|x| x == "--selftest") { return selftest(a.get(i + 1).map_or("selftest.json", |s| s)) }
    if window::already_running() { return }
    let hidden = a.iter().any(|x| x == "--tray");
    let port = std::env::var("MEGABYPASS_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(server::PORT);
    let core = app::Core::new(app::data_dir(), hidden, port);
    let c = core.clone();
    window::start(core, hidden, |w| { window::start_updates(w); util::spawn(move || c.started()) });
    window::leave();
}

/// Sprawdzenie gotowego programu (installer/check.py): osobne dane, bez okna i bez sieci. Wynik trafia do pliku.
fn selftest(out: &str) {
    use serde_json::json;
    use util::*;
    let data = std::env::temp_dir().join(format!("megabypass-test-{:x}", random()));
    let _ = std::fs::create_dir_all(&data);
    let _ = std::fs::write(data.join("ustawienia.json"), r#"{"lang": "de", "bypass": false}"#);
    std::env::set_var("MEGABYPASS_DATA", &data);
    std::env::set_var("MEGABYPASS_QUIET", "1");
    let core = app::Core::new(data.clone(), true, 0);
    let (c, out) = (core.clone(), out.to_string());
    window::start(core, true, move |_| spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut panel = String::new();
        for _ in 0..60 {
            let tx = tx.clone();
            window::run(move |w| w.ask("typeof restored !== 'undefined' && restored ? document.querySelector('[data-tab=settings]').textContent.trim() : ''", move |r| { let _ = tx.send(r); }));
            panel = rx.recv_timeout(secs(5.0)).ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
            if !panel.is_empty() { break }
            nap(0.5);
        }
        let tool = |n: &str, arg: &str| { let mut p = hidden(&films::own_tool(n).to_string_lossy()); p.arg(arg); run(p, 60.0).ok().and_then(|r| r.1.lines().next().map(String::from)).unwrap_or_default() };
        let key: Vec<u8> = (0..32).collect();
        let mut r = json!({"version": update::VERSION, "panel": panel, "engine": jb(&c.mega.request("/ping", "GET", ""), "ok"), "mac": hex(&mega::split_key(&key).0), "ytdlp": tool("yt-dlp", "--version"), "ffmpeg": tool("ffmpeg", "-version"), "ffprobe": tool("ffprobe", "-version"), "deno": tool("deno", "--version"),
            "extensions": films::root().join("extensions/firefox-zen/MegaBypass.xpi").is_file()});
        r["ok"] = json!(js(&r, "panel") == "Einstellungen" && js(&r, "mac") == "10".repeat(16) && ["engine", "ytdlp", "ffmpeg", "ffprobe", "deno", "extensions"].iter().all(|k| jb(&r, k)));
        let _ = std::fs::write(&out, r.to_string());
        window::run(|w| w.quit());
    }));
    let _ = std::fs::remove_dir_all(&data);
    window::leave();
}
