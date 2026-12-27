// Osobne okno testera proxy: wszystkie ustawienia, tabela wyników i zapis działających.
const $ = (id) => document.getElementById(id);
const NUMS = ['threads', 'timeout', 'seconds', 'max_mb', 'speed_slots', 'min_kbs'], CHECKS = ['fast', 'api', 'baseline', 'ssl'], TEXTS = ['link', 'proxies', 'kind', 'fmt'];
const STATUS = { ok: ['OK', 0], slow: ['wolne', 1], limit: ['limit 509', 2], error: ['błąd', 3], dead: ['martwe', 4] };
const speed = (v) => (v == null ? '–' : v >= 1048576 ? (v / 1048576).toFixed(2) + ' MB/s' : (v / 1024).toFixed(0) + ' KB/s');
const size = (n) => (!n ? '–' : n >= 1048576 ? (n / 1048576).toFixed(1) + ' MB' : (n / 1024).toFixed(0) + ' KB');
const ms = (v) => (v == null ? '–' : v.toFixed(0) + ' ms');
const COLS = [
  ['proxy', 'Proxy', '', (r) => (r.base ? T('bez proxy') : r.proxy), (r) => r.proxy],
  ['src', 'Plik', '', (r) => r.source, (r) => r.source.toLowerCase()],
  ['kind', 'Typ', '', (r) => r.kind, (r) => r.kind],
  ['api', 'API', 'n', (r) => (r.api != null ? ms(r.api) : r.apiErr ? '✗' : '–'), (r) => r.api ?? 1e12],
  ['ttfb', 'Początek', 'n', (r) => ms(r.ttfb), (r) => r.ttfb ?? 1e12],
  ['speed', 'Prędkość', 'n', (r) => speed(r.speed), (r) => -(r.speed || 0)],
  ['got', 'Pobrano', 'n', (r) => size(r.got), (r) => -r.got],
  ['status', 'Wynik', '', (r) => T(STATUS[r.status][0]), (r) => STATUS[r.status][1]],
  ['note', 'Uwagi', '', (r) => T(r.note), (r) => r.note],
];
let P, rows = [], run = 0, col = '', rev = false, total = 0, phase = '', going = false;
const SHOWN = 500; // przy wielkich listach tabela pokazuje początek, a licznik i zapis obejmują wszystko
// w trybie „najszybciej” program sam dobiera te liczby
const paintFast = () => { for (const k of ['threads', 'timeout', 'seconds', 'max_mb', 'speed_slots']) $(k).disabled = $('fast').checked; };
const say = (t) => { $('status').textContent = T(t); };

function collect() {
  const o = {};
  for (const k of [...NUMS, ...TEXTS]) o[k] = $(k).value;
  for (const k of CHECKS) o[k] = $(k).checked;
  return o;
}
const keep = () => P.appCall('proxySave', collect());
const countList = () => { const n = $('proxies').value.split('\n').filter((l) => l.trim() && !/^\s*[#;]/.test(l)).length; $('count').textContent = n || ''; };
function head() {
  $('head').replaceChildren(...COLS.map(([k, name, cls]) => {
    const th = document.createElement('th'), b = document.createElement('button');
    th.className = cls; b.type = 'button'; b.textContent = T(name) + (col === k ? (rev ? ' ▾' : ' ▴') : '');
    th.setAttribute('aria-sort', col === k ? (rev ? 'descending' : 'ascending') : 'none');
    b.onclick = () => { rev = col === k && !rev; col = k; head(); paint(); };
    th.append(b);
    return th;
  }));
}
function paint() {
  const by = (keys) => (a, b) => { for (const k of keys) { const x = k(a), y = k(b); if (x !== y) return x < y ? -1 : 1; } return 0; };
  const key = (n) => COLS.find((c) => c[0] === n)[4];
  const list = rows.filter((r) => !r.base).sort(by(col ? [key(col)] : [key('status'), key('speed'), key('ttfb')]));
  if (col && rev) list.reverse();
  $('rows').textContent = '';
  for (const r of [...rows.filter((x) => x.base), ...list.slice(0, SHOWN)]) {
    const tr = document.createElement('tr');
    if (r.base) tr.className = 'base';
    for (const [k, , cls, show] of COLS) { const td = document.createElement('td'); td.textContent = show(r); td.className = cls + (k === 'status' ? ' s-' + r.status : ''); tr.append(td); }
    $('rows').append(tr);
  }
  if (list.length > SHOWN) { const tr = document.createElement('tr'), td = document.createElement('td'); td.colSpan = COLS.length; td.textContent = T(`…i jeszcze ${list.length - SHOWN}`); tr.append(td); $('rows').append(tr); }
  const n = (s) => rows.filter((r) => !r.base && r.status === s).length;
  $('fill').style.width = total ? (100 * rows.filter((r) => !r.base).length) / total + '%' : '0';
  if (phase) $('status').textContent = [T(phase), `${rows.filter((r) => !r.base).length} / ${total}`, ...Object.keys(STATUS).map((s) => `${T(STATUS[s][0])} ${n(s)}`)].join('  ·  ');
}
async function tick() {
  const s = await P.appCall('proxyRows', { run, from: rows.length }).catch(() => null);
  if (s) {
    if (s.run !== run) { run = s.run; rows = []; if (s.from) return tick(); }
    const fresh = s.rows.length || s.phase !== phase || s.running !== going;
    rows.push(...s.rows);
    ({ phase, total } = s);
    going = s.running;
    if (fresh) paint();
    if (s.error && !s.running) say(s.error);
    $('start').disabled = s.running; $('stop').disabled = !s.running;
  }
}
const good = () => rows.filter((r) => !r.base && (r.status === 'ok' || (r.status === 'slow' && $('alsoSlow').checked))).sort((a, b) => (b.speed || 0) - (a.speed || 0))
  .map((r) => ({ MegaBasterd: r.mb, 'ip:port': r.plain })[$('fmt').value] || r.url);
const add = (t) => { if (!t) return; const box = $('proxies'); box.value = (box.value.trim() + '\n' + t.trim()).trim() + '\n'; box.scrollTop = box.scrollHeight; countList(); keep(); };

(async () => {
  P = await MB.platformReady;
  const s = await P.settingsGet({});
  const l = await P.appCall('lang', { code: s.lang });
  setLang(l.code, l.dict);
  const c = await P.appCall('proxyInfo', {});
  for (const k of [...NUMS, ...TEXTS]) $(k).value = c[k] ?? '';
  for (const k of CHECKS) $(k).checked = !!c[k];
  countList(); head(); paintFast();
  $('fast').addEventListener('change', paintFast);
  say('Wklej link i listę proxy, potem Start.');
  for (const k of [...NUMS, ...TEXTS, ...CHECKS]) $(k).addEventListener('change', keep);
  $('proxies').addEventListener('input', countList);
  $('files').onclick = async () => { const r = await P.appCall('proxyFiles', {}); if (r) { add(r.text); if (r.errors.length) say(r.errors[0]); } };
  $('url').onclick = () => { $('urlBox').hidden = !$('urlBox').hidden; $('urlText').focus(); };
  $('urlGo').onclick = async () => { say('Pobieram listę…'); const r = await P.appCall('proxyUrl', { url: $('urlText').value.trim() }); if (r.ok) { add(r.text); $('urlBox').hidden = true; say('Lista wczytana.'); } else say('Nie udało się pobrać listy: ' + r.error); };
  $('paste').onclick = async () => add(await navigator.clipboard.readText().catch(() => ''));
  $('wipe').onclick = () => { $('proxies').value = ''; countList(); keep(); };
  $('start').onclick = async () => { const r = await P.appCall('proxyStart', collect()); if (r.ok) tick(); else { phase = ''; say(r.error); } };
  $('stop').onclick = () => { say('Zatrzymuję…'); P.appCall('proxyStop', {}); };
  $('copy').onclick = async () => { const g = good(); if (!g.length) return say('Nie ma jeszcze żadnego działającego proxy.'); await navigator.clipboard.writeText(g.join('\r\n')); say(`Skopiowano proxy: ${g.length}`); };
  $('save').onclick = async () => { const g = good(); if (!g.length) return say('Nie ma jeszcze żadnego działającego proxy.'); const r = await P.appCall('saveText', { text: g.join('\n') + '\n' }); if (r) say(r.ok ? `Zapisano: ${r.path}` : `Nie udało się zapisać: ${r.error}`); };
  tick(); setInterval(tick, 700);
})();
