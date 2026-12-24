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
  add(PL ? 'Projekt.zip' : 'Project.zip', [[PL ? 'Projekt.zip' : 'Project.zip', 360 * M, 40 * M]]);
  setInterval(() => {
    if (paused) return;
    for (const j of jobs.filter((x) => x.state === 'run')) {
      for (const f of j.files) if (f.done < f.size) { f.v = Math.max(2 * M, Math.min(19 * M, f.v + (Math.random() - 0.5) * 3 * M)); f.done = Math.min(f.size, f.done + f.v); if (f.done >= f.size) { stats.done++; if (/jpg$/.test(f.name)) { stats.photos++; j.photos++; } else { stats.videos++; j.videos++; } } }
      if (j.files.every((f) => f.done >= f.size)) { j.state = 'sorted'; j.number = jobs.filter((x) => x.number).length + 1; }
    }
    if (!jobs.some((j) => j.state === 'run')) add((PL ? 'Archiwum ' : 'Archive ') + jobs.length, [[PL ? 'część 1.mp4' : 'part 1.mp4', 640 * M], [PL ? 'część 2.mp4' : 'part 2.mp4', 710 * M]]);
    for (const c of [...cda.items]) { c.done = Math.min(c.size, c.done + c.speed); if (c.done >= c.size && (c.conv = (c.conv || 0) + 9) < 100) { c.speed = 0; c.left = Math.ceil((100 - c.conv) / 9); c.will = (c.fmt === 'mp3' ? 12 : 290) * M; } else if (c.done >= c.size) { cda.items.splice(cda.items.indexOf(c), 1); cda.done++; cda.finished.push({ seq: seq++, id: c.id.slice(3), url: '', name: c.name, named: true, ok: true, path: `${dir}\\${c.site}\\${c.name}.mp4`, error: '', site: c.site, retry: '' }); } }
  }, 1000);
  const wave = () => [0.02, 0.12, 0.32, 0.8, 1.7][Math.floor(Date.now() / 9000) % 5]; // żeby w demo było widać wszystkie zwierzaki
  const sz = (b) => (b >= M ? (b / M).toFixed(1) + ' MB/s' : Math.round(b / 1024) + ' KB/s');
  const bridge = async (path) => {
    const p = path.split('?')[0];
    if (p === '/ping') return { ok: true, defaultPath: dir };
    if (p === '/smartproxy') return { ok: true, enabled: smart, count: 0 };
    if (p === '/control') { paused = /pause/.test(path); return { ok: true }; }
    if (p === '/add') { const j = add('Film z linku', [['Film z linku.mp4', 480 * M]]); return { ok: true, jobs: [j.id] }; }
    if (p === '/downloads') {
      const live = jobs.filter((j) => j.state === 'run').flatMap((j) => j.files).filter((f) => f.done < f.size);
      const sum = live.reduce((s, f) => s + f.v, 0) * wave(), left = live.reduce((s, f) => s + f.size - f.done, 0), t = Math.round(left / (sum || 1));
      return { ok: true, paused, speed: paused ? '' : sz(sum), eta: `0:${String(Math.floor(t / 60)).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`, waiting: 0, preparing: 0, prepping: 0, errors: 0, stats, skipped: { total: 0, dead: 0 }, notices: [], recent: [],
        items: live.map((f) => ({ id: f.id, name: f.name, size: f.size, done: f.done, state: paused ? 'pause' : 'run', speed: sz(f.v * wave()), file: '' })), jobs: jobs.map(({ files, ...j }) => j) };
    }
    return { ok: false, error: 'demo' };
  };
  const call = async (m, a = {}) => {
    if (m === 'lang') {
      const code = a.code !== 'auto' && LANGS[a.code] ? a.code : LANGS[(navigator.language || 'en').slice(0, 2)] ? navigator.language.slice(0, 2) : 'en';
      return { code, dict: code === 'pl' ? {} : await (await fetch(`lang/${code}.json`)).json() };
    }
    if (m === 'update') return { state: 'latest', version: '2.0.6', new: '', pct: 0, error: '' };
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
      queue: [{ src: 'https://mega.nz/folder/demo1#', status: 'ok', msg: '', title: PL ? 'Wakacje 2026' : 'Holiday 2026', jobs: ['d1'] }, { src: 'https://mega.nz/file/demo2#', status: 'ok', msg: '', title: PL ? 'Projekt.zip' : 'Project.zip', jobs: ['d5'] }].map((x, i) => ({ depth: 0, root: i, visited: [], mega: [], ...x })) }),
    settingsSet: async (v) => { smart = !!v.smartproxy; if (v.theme) parent.postMessage({ mbTheme: v.theme }, '*'); return { ok: true }; },
    nav: async () => { throw new Error('demo'); }, extract: async () => ({ urls: [] }), done: async () => {}, abort: async () => {}, pickFolder: async () => null, openExternal: (u) => window.open(u, '_blank', 'noopener'),
  });
  MB.platformReady.then((p) => { MB.platform = p; });
  addEventListener('message', (e) => { if (e.data && e.data.lang && e.data.lang !== langPref) chooseLang(e.data.lang); if (e.data && e.data.theme) { applyTheme(e.data.theme); paintThemes($('themes'), saveSettings); } });
})();
