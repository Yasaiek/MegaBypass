<p align="center"><img src="docs/img/icon.png" width="96" alt=""></p>
<h1 align="center">MegaBypass</h1>
<p align="center">Paste links, the program downloads the rest: <b>mega.nz</b> files and folders, <b>videos from sites</b>, and links hidden behind <b>shorteners and pastes</b>.<br>Free, open source, no account, no ads. For Windows 10 and 11.</p>
<p align="center"><b>English</b> · <a href="README.pl.md">Polski</a></p>
<p align="center">
  <a href="https://github.com/Yasaiek/MegaBypass/releases/latest/download/MegaBypass-Setup.exe"><b>⬇ Download MegaBypass-Setup.exe</b></a> &nbsp;·&nbsp;
  <a href="https://yasaiek.github.io/MegaBypass/"><b>🌐 Website with a live demo</b></a> &nbsp;·&nbsp;
  <a href="https://github.com/Yasaiek/MegaBypass/issues/new?labels=strona&title=Nowa%20strona%3A%20">Suggest a site</a> &nbsp;·&nbsp;
  <a href="https://github.com/Yasaiek/MegaBypass/issues/new">Report a bug</a>
</p>
<p align="center"><img src="docs/img/home.png" alt="MegaBypass" width="860"></p>

<p align="center"><img src="docs/img/pick.png" alt="MegaBypass" width="860"></p>

## Supported sites

Checked on **23 December 2026**. Sites change often, so please report any that stop working.

| Site | Status | Notes |
| --- | --- | --- |
| **Mega** | ✅ works | files and whole folders, verified after downloading |
| **YouTube** | ✅ works | videos, shorts and playlists; nothing that needs signing in |
| **CDA** | ✅ works | no Premium, no DRM |
| **VK** | ✅ works | public videos |
| **Vidara** | ✅ works | the link is enough |
| **Streamcash** | ✅ works | the link is enough |
| **Yourupload** | ✅ works | the link is enough |
| **Mp4upload** | ✅ works | the link is enough |
| **Vidmoly** | ✅ works | the link is enough |
| **Dtube** | ✅ works | the link is enough |
| **18+ sites** | ✅ works | the link is enough; for adults only |
| **Lulustream** | 🟡 with the extension | the browser with the extension must be running |
| **Byse (Filemoon)**, **Dood** | 🟡 with the extension | play the video, then send it with the extension |

Link shorteners and pastes (linkvertise, work.ink, rentry, pastebin and others) go through bypass.city. If it asks for a captcha, you click it yourself. Videos from other sites can be sent with the browser extension, as long as they have no DRM.

**Your site is missing?** [Suggest it](https://github.com/Yasaiek/MegaBypass/issues/new?labels=strona&title=Nowa%20strona%3A%20) with a sample link.

## What it does

- **Own mega engine** – several connections per file, resumes after a restart, retries on errors, checks every finished file.
- **Quality and format** – videos up to 4K as mp4, mkv, webm, mov or avi, or just the sound as mp3, m4a, opus, ogg, flac or wav. Whatever the site does not offer is converted on your computer, with the percentage, time left and final size on screen.
- **Stop each link on its own** – the rest keep downloading, and a resumed link goes on from the same place. A second button stops a link and deletes its files.
- **Choose files before downloading** – see what is in a mega folder, with thumbnails and video length, sort it and tick what you want.
- **You see what is left** – every link shows how many photos, videos and other files are done and how many remain. The program picks how many files to download at once, or you do.
- **Files sorted your way** – four separate options: a folder per link, photos and videos apart, names 1, 2, 3…, other files deleted. Or none. For links it catches by itself, the program can also ask for a folder name.
- **Downloaded list** – open links again, in your browser or through a proxy, and rename their folders. You can also turn off remembering them.
- **Series mode** – episodes are numbered, gaps are noticed, and a failed episode keeps its number until it is fixed.
- **Proxy tester** – built in, for SmartProxy (see below). Handles huge lists, even 20,000 proxies.
- **Websites through a proxy** – open any site through a proxy of your choice. Proxies that pass the SmartProxy test land here by themselves, it also has its own tester, and every proxy is marked as in use, already used or new.
- **12 languages and 12 themes.**

| Settings | Supported sites |
| --- | --- |
| ![Settings](docs/img/settings.png) | ![Sites](docs/img/sites.png) |

## Installation

1. Download [**MegaBypass-Setup.exe**](https://github.com/Yasaiek/MegaBypass/releases/latest/download/MegaBypass-Setup.exe) and run it.
2. Windows may warn about an unknown publisher, because the file is not signed: *More info* → *Run anyway*. Every release is built from this source by GitHub Actions; the checksum is in `SHA256.txt` next to it.
3. Done. yt-dlp and ffmpeg are inside, nothing else to install, no administrator rights needed. yt-dlp keeps itself up to date, because sites change often.

The program updates itself from the releases on GitHub: it downloads a new version in the background, verifies its checksum and installs it when nothing is downloading and the window is hidden (or when you click *Update*). You can turn this off in the settings.

## Browser extensions

When a link cannot be copied, the extension picks it up from the page and sends it to the program with one click. They are in the `extensions` folder next to the program (*How it works* → *Open the extensions folder*) and [here](extensions).

- **Chrome, Edge, Brave, Opera** – `chrome://extensions` → *Developer mode* → *Load unpacked* → folder `extensions/chrome-edge-brave-opera`.
- **Zen** – in `about:config` set `xpinstall.signatures.required` to `false` (Zen will then accept any unsigned add-on, so be careful what you install), then `about:addons` → gear → *Install Add-on From File* → `extensions/firefox-zen/MegaBypass.xpi`.
- **Firefox** – `about:debugging` → *This Firefox* → *Load Temporary Add-on* → the same file. It disappears when Firefox closes.

It scans a page only when you click its icon, and only while the program is running. If the video starts later, it waits for it on that one tab for up to 10 minutes. If nothing shows up, play the video and click the icon again; if it was already playing, refresh the page.

The extension talks only to the program on your computer (`127.0.0.1`). The menu of the program shows whether it sees the extension and in which browser.

**Since 1.5.0 the extension updates itself**: in Chrome, Edge, Brave and Opera together with the program (load the folder from the installed program), in Zen within a day. Both the program and the extension window show which version you have and which one you should have. To update Zen right away: `about:addons` → gear → *Check for Updates*. Refresh an older one by hand one last time: the reload arrow on `chrome://extensions`, or install `MegaBypass.xpi` again in Zen.

## SmartProxy – at your own risk

Mega gives everyone a limited free transfer quota. SmartProxy can continue through proxies when it runs out. **It is off by default, and you have to accept the risk first:**

- it breaks mega's terms of service and may break the rules of other sites; a site may block your IP address, the link or your account,
- free proxies belong to strangers, who can see your IP address and that you are connecting to mega,
- file contents stay encrypted and every file is verified, so a tampered one is rejected.

Without SmartProxy you lose nothing: the program waits for the quota to reset and downloads the rest.

## Websites through a proxy

The *Websites* tab, right under *Download*. Choose whether to take the same proxies as for downloading or different ones (`ip:port`, the address of a list or a file), click *test proxies* and pick one of the working ones. They are saved only here, the download list stays as it is. The site sees its address and country instead of yours. Speed does not matter, and when a proxy stops responding the program takes the next one.

- This is not a VPN: the owner of the proxy sees your IP address and the names of the sites you open. Do not log in through free proxies and do not enter passwords or card details.
- Sites open in private mode and never fall back to your normal connection when a proxy dies.
- After every proxy change the site gets a new identity: a clean browser, the time zone of the proxy's country, English language, and different graphics, sound and graphics card details. This makes you much harder to recognise, but not impossible (fonts stay the same, for example). If you log in to the same account, the site still knows it is you.
- The type of connection cannot be faked, so the program only recognises it and takes proxies on home connections first. The time zone and connection type come from ip-api.com, asked through the proxy itself.
- Files that a site sends without encryption are not downloaded through a proxy, because someone could swap them.

## Rules

- Download only what you have the right to. You are responsible for the files.
- The program does not solve captchas, break DRM or pretend to be a human.
- No account, no ads, no tracking. The totals in the *Downloaded* tab are only numbers and never leave your computer. Links, the queue and settings stay in `%LOCALAPPDATA%\Sowka\MegaBypassSowka`.
- It is not affiliated with mega or any site it downloads from, and comes without warranty.

## For developers

Written in Rust; the window uses Microsoft Edge WebView2, which is part of Windows. Run from source: [Rust](https://rustup.rs) with the Visual Studio build tools, yt-dlp and ffmpeg (`winget install yt-dlp.yt-dlp`), then `cargo run --release`. The whole build with the installer is in [release.yml](.github/workflows/release.yml). Versions 1.x were written in Python, their source is under the tag [v1.1.2](https://github.com/Yasaiek/MegaBypass/tree/v1.1.2).

| File | What it is |
| --- | --- |
| `src/window.rs`, `src/app.rs` | window, tray and commands from the panel |
| `src/mega.rs`, `src/sort.rs` | the mega engine and sorting |
| `src/films.rs`, `src/hosts.rs`, `MegaBypass/hosty.js` | videos and video sites |
| `src/update.rs`, `installer/` | updates and the installer |
| `MegaBypass/`, `jezyki/` | interface and translations (the key is the Polish text) |
| `extensions/build.py`, `docs/build.py` | rebuild the extensions and the website demo |

## Licence

[GNU GPL 3](LICENSE). The mega engine is modelled on [MegaBasterd](https://github.com/tonikelope/megabasterd) by tonikelope (GPL-3.0). Videos are downloaded by [yt-dlp](https://github.com/yt-dlp/yt-dlp). Some interface texts were machine-translated; corrections are welcome.
