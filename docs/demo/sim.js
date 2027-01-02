// Demo na stronie: prawdziwy panel programu, ale nic nie pobiera. Udaje aplikację zamiast platform.js.
(() => {
  const MB = globalThis.MB;
  const subs = new Set();
  const G = 1 << 30, M = 1 << 20;
  const q = new URLSearchParams(location.search), PL = q.get('lang') === 'pl'; // nazwy przykładowych plików: po polsku albo po angielsku
  const dir = PL ? 'D:\\Pobrane' : 'D:\\Downloads';
  let seq = 1, paused = false, smart = false;
  const jobs = [];
  const stats = { done: 214, photos: 187, videos: 27, mp4: 25 };
  const cda = { items: [], finished: [], done: 0, paused: false };
  const add = (name, files) => { const j = { id: 'd' + seq++, name, state: 'run', number: 0, photos: 0, videos: 0, removed: 0, series: null, from: 0, to: 0, error: '', files: files.map(([n, size, done]) => ({ id: seq++, name: n, size, done: done || 0, v: (6 + Math.random() * 9) * M })) }; jobs.push(j); return j; };
  add(PL ? 'Wakacje 2026' : 'Holiday 2026', [[PL ? 'klif o zachodzie.mp4' : 'cliff at sunset.mp4', 1.4 * G, 0.61 * G], [PL ? 'prom.mkv' : 'ferry.mkv', 820 * M, 700 * M], ['IMG_2041.jpg', 9 * M, 2 * M]]);
  jobs[0].base = { got: [24, 13, 1], all: [30, 21, 2], bytes: [6.2 * G, 8.3 * G] }; // tyle już było w tym folderze
  const sumOf = (j) => { const b = j.base || { got: [0, 0, 0], all: [0, 0, 0], bytes: [0, 0] }, k = (f) => (/jpg$/.test(f.name) ? 0 : /(mp4|mkv)$/.test(f.name) ? 1 : 2), got = [...b.got], all = [...b.all]; for (const f of j.files) { all[k(f)]++; if (f.done >= f.size) got[k(f)]++; } const o = (x, n) => ({ photos: x[0], videos: x[1], other: x[2], bytes: n }); return { got: o(got, b.bytes[0] + j.files.reduce((s, f) => s + f.done, 0)), all: o(all, b.bytes[1] + j.files.reduce((s, f) => s + f.size, 0)), bps: paused || j.held || j.state !== 'run' ? 0 : j.files.reduce((s, f) => s + (f.done < f.size ? f.v : 0), 0) * wave() }; };
  add(PL ? 'Projekt.zip' : 'Project.zip', [[PL ? 'Projekt.zip' : 'Project.zip', 360 * M, 40 * M]]);
  setInterval(() => {
    if (paused) return;
    for (const j of jobs.filter((x) => x.state === 'run' && !x.held)) {
      for (const f of j.files) if (f.done < f.size) { f.v = Math.max(2 * M, Math.min(19 * M, f.v + (Math.random() - 0.5) * 3 * M)); f.done = Math.min(f.size, f.done + f.v); if (f.done >= f.size) { stats.done++; if (/jpg$/.test(f.name)) { stats.photos++; j.photos++; } else { stats.videos++; j.videos++; } } }
      if (j.files.every((f) => f.done >= f.size)) { j.state = 'sorted'; j.number = jobs.filter((x) => x.number).length + 1; }
    }
    if (!jobs.some((j) => j.state === 'run')) add((PL ? 'Archiwum ' : 'Archive ') + jobs.length, [[PL ? 'część 1.mp4' : 'part 1.mp4', 640 * M], [PL ? 'część 2.mp4' : 'part 2.mp4', 710 * M]]);
    for (const c of cda.items.filter((x) => !x.held)) { c.done = Math.min(c.size, c.done + c.speed); if (c.done >= c.size && (c.conv = (c.conv || 0) + 9) < 100) { c.speed = 0; c.left = Math.ceil((100 - c.conv) / 9); c.will = (c.fmt === 'mp3' ? 12 : 290) * M; } else if (c.done >= c.size) { cda.items.splice(cda.items.indexOf(c), 1); cda.done++; cda.finished.push({ seq: seq++, id: c.id.slice(3), url: '', name: c.name, named: true, ok: true, path: `${dir}\\${c.site}\\${c.name}.mp4`, error: '', site: c.site, retry: '' }); } }
  }, 1000);
  const wave = () => [0.02, 0.12, 0.32, 0.8, 1.7][Math.floor(Date.now() / 9000) % 5]; // żeby w demo było widać wszystkie zwierzaki
  const sz = (b) => (b >= M ? (b / M).toFixed(1) + ' MB/s' : Math.round(b / 1024) + ' KB/s');
  const bridge = async (path, opts = {}) => {
    const p = path.split('?')[0];
    if (p === '/ping') return { ok: true, defaultPath: dir };
    if (p === '/smartproxy') return { ok: true, enabled: smart, count: 0 };
    if (p === '/hold' || p === '/drop') { const ids = (opts.body || '').split('\n'); for (const x of jobs.filter((x) => ids.includes(x.id))) { if (p === '/hold') x.held = /on=1/.test(path); else jobs.splice(jobs.indexOf(x), 1); } return { ok: true, removed: 1, left: 0 }; }
    if (p === '/control') { paused = /pause/.test(path); return { ok: true }; }
    if (p === '/peek') { // przykładowy folder do okna wyboru
      const v = PL ? ['zachód słońca', 'rejs promem', 'spacer po klifie', 'ognisko', 'dron nad zatoką', 'targ rybny', 'nurkowanie', 'burza', 'droga na szczyt'] : ['sunset', 'ferry trip', 'cliff walk', 'bonfire', 'drone over the bay', 'fish market', 'diving', 'storm', 'way to the top'];
      return { ok: true, name: PL ? 'Wakacje 2026' : 'Holiday 2026', files: [...v.map((name, i) => ({ n: 'v' + i, name: name + '.mp4', dir: PL ? 'Filmy' : 'Clips', kind: 'video', secs: [754, 1312, 95, 418, 233, 61, 2890, 37, 1675][i], size: [410, 720, 58, 240, 133, 35, 1540, 22, 905][i] * M, w: 1920, h: 1080, ts: 1786e6 + i * 5e3, pic: true })),
        ...Array.from({ length: 25 }, (_, i) => ({ n: 'p' + i, name: `IMG_${2041 + i}.jpg`, dir: PL ? 'Zdjęcia' : 'Photos', kind: 'photo', secs: 0, size: (2 + (i * 7) % 5) * M, w: 0, h: 0, ts: 1786e6 + i * 900, pic: true })), { n: 'o0', name: PL ? 'plan podróży.pdf' : 'travel plan.pdf', dir: '', kind: '', secs: 0, size: M, w: 0, h: 0, ts: 1786e6, pic: false }] };
    }
    if (p === '/peekpics') { const hue = (n) => (n.charCodeAt(0) * 7 + Number(n.slice(1)) * 47) % 360; return Object.fromEntries((opts.body || '').split('\n').slice(1).map((n) => [n, 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 90 90"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="hsl(${hue(n)} 60% 62%)"/><stop offset="1" stop-color="hsl(${(hue(n) + 50) % 360} 55% 38%)"/></linearGradient></defs><path fill="url(#a)" d="M0 0h90v90H0z"/><circle cx="${20 + hue(n) % 50}" cy="28" r="9" fill="#fff" opacity=".75"/><path d="M0 ${62 + hue(n) % 9} 24 ${44 + hue(n) % 14} 46 64 66 ${48 + hue(n) % 11} 90 66V90H0z" fill="hsl(${(hue(n) + 70) % 360} 45% 20%)"/></svg>`)])); }
    if (p === '/add') { const j = add('Film z linku', [['Film z linku.mp4', 480 * M]]); return { ok: true, jobs: [j.id] }; }
    if (p === '/rename') { const a = new URLSearchParams(path.split('?')[1]), at = a.get('path'); return { ok: true, place: a.get('name') ? at.replace(/[^\\]+$/, () => a.get('name')) : at }; }
    if (p === '/downloads') {
      const live = jobs.filter((j) => j.state === 'run' && !j.held).flatMap((j) => j.files).filter((f) => f.done < f.size);
      const sum = live.reduce((s, f) => s + f.v, 0) * wave(), left = live.reduce((s, f) => s + f.size - f.done, 0), t = Math.round(left / (sum || 1));
      return { ok: true, paused, speed: paused ? '' : sz(sum), eta: `0:${String(Math.floor(t / 60)).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`, waiting: 0, preparing: 0, prepping: 0, errors: 0, stats, pace: { auto: true, level: 5 }, left: jobs.map(sumOf).reduce((a, x) => ({ files: a.files + ['photos', 'videos', 'other'].reduce((b, k) => b + x.all[k] - x.got[k], 0), photos: a.photos + x.all.photos - x.got.photos, videos: a.videos + x.all.videos - x.got.videos, bytes: a.bytes + x.all.bytes - x.got.bytes, part: a.part }), { files: 0, photos: 0, videos: 0, bytes: 0, part: live.reduce((b, f) => b + f.done, 0) }), skipped: { total: 0, dead: 0 }, notices: [], recent: [],
        items: live.map((f) => ({ id: f.id, job: jobs.find((j) => j.files.includes(f)).id, name: f.name, size: f.size, done: f.done, state: paused ? 'pause' : 'run', speed: sz(f.v * wave()), file: '' })), jobs: jobs.map((x) => { const { files, base, ...j } = x; return { ...j, ...sumOf(x) }; }) };
    }
    return { ok: false, error: 'demo' };
  };
  // zakładka „Strony”: przykładowa lista proxy (adresy z puli do dokumentacji), żadna strona się nie otwiera
  const web = { ok: false, same: true, text: '', auto: true, fresh: true, mask: true, cur: '', running: false, phase: '', total: 0, done: 0, error: '', list: [['203.0.113.24:8080', 'http', 640, 'DE'], ['198.51.100.7:1080', 'socks5', 910, 'NL'], ['203.0.113.88:3128', 'http', 1480, 'US'], ['192.0.2.41:4145', 'socks4', 2300, 'JP'], ['198.51.100.93:8080', 'http', 3900, 'BR']].map(([proxy, kind, ms, cc], i) => ({ id: proxy, proxy, kind, ms, cc, link: ['home', 'mobile', 'host', 'known', 'host'][i], used: i === 1 ? Math.floor(Date.now() / 1000) - 840 : 0, dead: false })) };
  const page = { what: 'page', open: false, url: '', title: '', loading: false, back: false, fwd: false }, tell = (data) => subs.forEach((f) => f({ kind: 'web', data: { ...data } }));
  const pick = (id) => { const x = web.list.find((p) => p.id === id) || web.list.find((p) => !p.used) || web.list.find((p) => p.id !== web.cur); web.cur = x.id; x.used = Math.floor(Date.now() / 1000); };
  const webCall = (m, a) => {
    if (m === 'webState') return { ...web, ok: web.list.length, list: web.list.map((x) => ({ ...x, state: x.id === web.cur ? 'now' : x.used ? 'used' : 'new' })) };
    if (m === 'webSave') { if (a.text !== undefined) web.text = a.text; if (a.auto !== undefined) web.auto = a.auto; if (a.same !== undefined) web.same = a.same; if (a.fresh !== undefined) web.fresh = a.fresh; if (a.mask !== undefined) web.mask = a.mask; }
    if (m === 'webTest') { Object.assign(web, { running: true, phase: 'Testuję proxy…', total: 60, done: 0 }); const t = setInterval(() => { web.done += 6; if (web.done >= web.total || !web.running) { clearInterval(t); web.running = false; web.phase = 'koniec'; } }, 300); }
    if (m === 'webStop') web.running = false;
    if (m === 'webForget') web.list.forEach((x) => { if (x.id !== web.cur) x.used = 0; });
    if (m === 'webPick') { pick(a.id); if (page.open) tell(page); }
    if (m === 'webOpen') { if (!web.cur) pick(''); const u = /^[^\s]+\.[^\s]+$/.test(a.url) ? a.url : 'duckduckgo.com'; Object.assign(page, { open: true, url: /^https?:/.test(u) ? u : 'https://' + u, title: 'demo' }); tell(page); }
    if (m === 'webDo' && a.what === 'close') { page.open = false; tell(page); }
    return { ok: true };
  };
  const call = async (m, a = {}) => {
    if (m.startsWith('web')) return webCall(m, a);
    if (m === 'lang') {
      const code = a.code !== 'auto' && LANGS[a.code] ? a.code : LANGS[(navigator.language || 'en').slice(0, 2)] ? navigator.language.slice(0, 2) : 'en';
      return { code, dict: code === 'pl' ? {} : await (await fetch(`lang/${code}.json`)).json() };
    }
    if (m === 'update') return { state: 'latest', version: '2.6.1', new: '', pct: 0, error: '' };
    if (m === 'counts') { const g = jobs.map((x) => sumOf(x).got), t = (k) => g.reduce((a, x) => a + x[k], 0), n = { photos: t('photos'), videos: t('videos'), files: t('photos') + t('videos') + t('other'), bytes: jobs.reduce((a, x) => a + (x.base ? x.base.bytes[0] : 0) + x.files.reduce((b, f) => b + (f.done >= f.size ? f.size : 0), 0), 0) }; return { now: { ...n, links: 3 + jobs.filter((x) => x.state !== 'run').length }, all: { files: 1893 + n.files, photos: 1512 + n.photos, videos: 341 + n.videos, bytes: 412 * G + n.bytes } }; }
    if (m === 'cdaHold' || m === 'cdaDrop') { const x = cda.items.find((i) => i.id === 'cda' + a.id); if (x && m === 'cdaHold') { x.held = a.on; x.state = a.on ? 'pause' : 'run'; } else if (x) cda.items.splice(cda.items.indexOf(x), 1); return { ok: !!x, left: 0 }; }
    if (m === 'cdaState') return { ...cda, zen: false, ext: { on: true, list: [{ name: 'Chrome', 'version': '1.7.0', want: '1.7.0', fox: false, old: false }] } };
    if (m === 'news') { const get = (f) => fetch(f).then((r) => (r.ok ? r.text() : '')).catch(() => ''); return { en: await get('changelog.md'), pl: await get('changelog.pl.md') }; }
    if (m === 'ytList') return { ok: true, urls: ['aqz-KE-bpKQ', 'eRsGyueVLvQ', 'R6MlUcmOul8'].map((x) => 'https://www.youtube.com/watch?v=' + x) };
    if (m === 'cdaAdd') { const id = 'x' + seq++, site = (MB.host(a.url) || { name: 'CDA' }).name; cda.items.push({ id: 'cda' + id, name: `Film ${seq}`, named: true, done: 0, size: 300 * M, speed: 14 * M, conv: null, fmt: a.fmt || 'mp4', site, state: 'run' }); return { ok: true, id, dir: a.dir, name: '', num: 0 }; }
    if (m === 'episodes') return [5];
    if (m === 'gaps') return { missing: [], have: [1, 2, 3, 4], busy: [], next: 5 };
    if (m === 'proxyInfo') return { proxies: '', link: '', min_kbs: 250 };
    if (m === 'browserTake') return [];
    return { ok: false, error: 'demo' };
  };
  MB.platformReady = Promise.resolve({
    name: 'app', appCall: call, bridge, subscribe: (f) => { subs.add(f); return () => subs.delete(f); },
    settingsGet: async (d) => ({ ...d, sort: true, bypass: true, total: 63, lang: q.get('lang') || 'auto', theme: q.get('theme') || 'megabypass',
      queue: [{ src: 'https://mega.nz/folder/demo1#', status: 'ok', msg: '', title: PL ? 'Wakacje 2026' : 'Holiday 2026', jobs: ['d1'] }, { src: 'https://mega.nz/file/demo2#', status: 'ok', msg: '', title: PL ? 'Projekt.zip' : 'Project.zip', jobs: ['d5'] },
        ...(PL ? ['Koncert', 'Urodziny', 'Góry'] : ['Concert', 'Birthday', 'Mountains']).map((title, n) => ({ src: `https://mega.nz/folder/demo${n + 6}#`, status: 'got', msg: '', title }))].map((x, i) => ({ depth: 0, root: i, visited: [], mega: [], ...x })) }),
    settingsSet: async (v) => { smart = !!v.smartproxy; if (v.theme) parent.postMessage({ mbTheme: v.theme }, '*'); return { ok: true }; },
    nav: async () => { throw new Error('demo'); }, extract: async () => ({ urls: [] }), done: async () => {}, abort: async () => {}, pickFolder: async () => null, openExternal: (u) => window.open(u, '_blank', 'noopener'),
  });
  MB.platformReady.then((p) => { MB.platform = p; });
  addEventListener('message', (e) => { if (e.data && e.data.lang && e.data.lang !== langPref) chooseLang(e.data.lang); if (e.data && e.data.theme) { applyTheme(e.data.theme); paintThemes($('themes'), saveSettings); } });
})();
