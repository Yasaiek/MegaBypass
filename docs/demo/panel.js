// MegaBypass by Yasaiek – panel aplikacji. Teksty są po polsku; T() z jezyk.js tłumaczy je przy wyświetlaniu.
const $ = (id) => document.getElementById(id);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const LABEL = {
  wait: 'czeka', run: 'bypass.city…', captcha: 'kliknij captchę', read: 'czytam pastę…', send: 'wysyłam…',
  ok: 'pobieram', chain: 'idę dalej', err: 'błąd', other: 'brak mega', hold: 'czeka', off: 'pominięty', dup: 'anulowany', cda: 'pobieram film', got: 'pobrane', ask: 'który odcinek?', name: 'czeka na Ciebie',
};
const FINISHED = ['err', 'other', 'chain', 'off', 'got', 'dup'];

let P = null;
const items = [];
const rows = new Map();
let nextId = 1;
let running = false;
let stopReq = false;
let bridgeOk = false;
let defaultPath = '';
let delivering = false;
let sent = 0; // linki mega oddane do pobrania
let total = 0;

// ------------------------------------------------------------------- efekty
// Zamiast konfetti: krótkie, spokojne podświetlenie elementu.
const fx = {
  at(el) {
    if (!el) return;
    el.classList.remove('glow');
    void el.offsetWidth;
    el.classList.add('glow');
    setTimeout(() => el.classList.remove('glow'), 900);
  },
  rain() { this.at($('cardDl')); },
};

let lastToast = '';
let lastToastAt = 0;
function toast(text, kind = '') {
  text = T(text);
  const now = Date.now();
  if (text === lastToast && now - lastToastAt < 4000) return; // bez powtórek
  lastToast = text;
  lastToastAt = now;
  const box = $('toasts');
  while (box.childElementCount >= 3) box.firstElementChild.remove(); // najwyżej 3 naraz
  const t = document.createElement('div');
  t.className = 'toast ' + kind;
  t.textContent = text;
  box.append(t);
  setTimeout(() => t.classList.add('out'), 3500);
  setTimeout(() => t.remove(), 4000);
}


document.addEventListener('pointerdown', (e) => {
  const b = e.target.closest('button');
  if (!b || b.disabled) return;
  const r = b.getBoundingClientRect();
  const d = Math.max(r.width, r.height);
  const s = document.createElement('span');
  s.className = 'ripple';
  s.style.cssText = `width:${d}px;height:${d}px;left:${e.clientX - r.left - d / 2}px;top:${e.clientY - r.top - d / 2}px`;
  b.append(s);
  setTimeout(() => s.remove(), 650);
});

// --------------------------------------------------------------------- logi
const TAGS = { info: '·', step: '›', ok: '✔', warn: '!', err: '✖', link: '⛓' };
function log(kind, text) {
  const box = $('log');
  const ln = document.createElement('div');
  ln.className = 'ln ' + kind;
  const t = document.createElement('span');
  t.className = 't';
  t.textContent = new Date().toLocaleTimeString('pl-PL', { hour12: false }); // zawsze 24 h, żeby kolumna była równa
  const tag = document.createElement('span');
  tag.className = 'tag';
  tag.textContent = TAGS[kind] || '·';
  const tx = document.createElement('span');
  tx.className = 'tx';
  tx.textContent = T(text);
  ln.append(t, tag, tx);
  const stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 30;
  box.append(ln);
  while (box.childElementCount > 400) box.firstElementChild.remove();
  if (stick) box.scrollTop = box.scrollHeight;
}
// 1 link · 2 linki · 5 linków
const pl = (n, one, few, many) => {
  const d = n % 10, h = n % 100;
  return n === 1 ? one : d >= 2 && d <= 4 && !(h >= 12 && h <= 14) ? few : many;
};
const short = (u) => { const s = String(u).replace(/^https?:\/\//, ''); return s.length > 58 ? s.slice(0, 55) + '…' : s; };

// -------------------------------------------------------------------- widok
/** Co to za film: "Naruto odc. 5", tytuł strony z Zen albo tytuł od strony z filmem. Pusty, gdy nie wiadomo. */
const nameOf = (it) => String(it.name || it.title || '').trim();
const pageOf = (it) => (it.page && MB.norm(it.page) !== MB.norm(it.src) ? it.page : '');
/** Do logów i powiadomień: nazwa odcinka, a gdy jej nie ma – link. */
const label = (it) => nameOf(it) || short(pageOf(it) || it.src);

function rowFor(it) {
  let li = rows.get(it.id);
  if (li) return li;
  li = document.createElement('li');
  li.dataset.depth = String(Math.min(it.depth, 6));
  const ico = document.createElement('span'); ico.className = 'ico';
  const src = document.createElement('span'); src.className = 'src'; src.textContent = it.src; src.title = it.src;
  const chip = document.createElement('span'); chip.className = 'chip';
  const from = document.createElement('div'); from.className = 'from';
  const msg = document.createElement('div'); msg.className = 'msg';
  li.append(ico, src, chip, from, msg, stopParts(it), ...foldParts(it, li));
  rows.set(it.id, li);
  const list = $('list');
  const idx = items.indexOf(it);
  const before = items.slice(idx + 1).map((x) => rows.get(x.id)).find((x) => x && x.parentElement === list);
  list.insertBefore(li, before || null);
  return li;
}

/** Pod nieudanym filmem: "ponów" i "podmień link". */
function paintFix(li, it) {
  let box = li.querySelector('.fix');
  const kind = it.status === 'ask' ? 'ask' : failed(it) ? 'err' : '';
  if (box && (kind !== 'err' || box.dataset.kind !== kind)) { box.remove(); box = null; }
  if (!kind || box) return;
  box = document.createElement('div');
  box.className = 'fix';
  box.dataset.kind = kind;
  const btn = (text, f) => { const b = document.createElement('button'); b.type = 'button'; b.className = 'mini'; b.textContent = T(text); b.addEventListener('click', f); box.append(b); return b; };
  if (kind === 'ask') { paintAsk(box, it, btn); li.append(box); return; }
  btn('ponów', () => { it.tries = 0; retry(it); });
  const swap = btn('podmień link', () => {
    swap.remove();
    const inp = document.createElement('input');
    inp.type = 'text'; inp.spellcheck = false;
    inp.placeholder = T('wklej inny link do tego filmu') + (it.num ? ` (${T(`odc. ${it.num}`)})` : '');
    const go = () => {
      const url = MB.parseInput(inp.value)[0];
      if (!url) return;
      const no = replace(it, { url });
      if (no) { toast(no, 'warn'); inp.select(); }
    };
    inp.addEventListener('paste', () => setTimeout(go, 0));
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') go(); });
    box.append(inp);
    inp.focus();
  });
  li.append(box);
}

/** Na górze to, co trwa i co dodano ostatnio, potem nieudane, a na dole zakończone, od najnowszych (dają się zwinąć). Linki wklejone razem zostają w swojej kolejności. */
let arrangeTimer = 0;
function arrange() {
  arrangeTimer = 0;
  const list = $('list');
  if (list.contains(document.activeElement) && /^(INPUT|SELECT)$/.test(document.activeElement.tagName)) { arrangeSoon(1500); return; } // ktoś tam właśnie pisze
  const groups = [], by = new Map();
  let batch = 0, last = 0;
  for (const it of items) {
    let g = by.get(it.root);
    if (!g) {
      const at = it.addedAt || 0;
      if (at - last > 1500 || at < last) batch++;
      last = at;
      g = { its: [], batch, n: groups.length, open: false };
      by.set(it.root, g); groups.push(g);
    }
    g.its.push(it);
    if (!FINISHED.includes(it.status)) g.open = true;
  }
  groups.sort((a, b) => b.open - a.open || b.batch - a.batch || (a.open ? a.n - b.n : b.n - a.n));
  const top = list.scrollTop < 30;
  let at = list.firstElementChild;
  const live = [], bad = [], done = [];
  for (const g of groups) for (const it of g.its) {
    const li = rows.get(it.id);
    if (!li || li.parentElement !== list) continue;
    const over = ['got', 'off', 'dup'].includes(it.status) || (it.status === 'chain' && !g.open); // strona, z której coś jeszcze idzie, zostaje nad swoimi linkami
    li.toggleAttribute('data-away', over && doneShut);
    (over ? done : g.open ? live : bad).push(li);
  }
  for (const li of [...live, ...bad, ...doneBar(done.length), ...done]) {
    if (li === at) at = at.nextElementSibling; else list.insertBefore(li, at);
  }
  if (top) list.scrollTop = 0;
}
function arrangeSoon(ms = 60) { if (!arrangeTimer) arrangeTimer = setTimeout(arrange, ms); }

function paint(it) {
  arrangeSoon();
  const li = rowFor(it);
  const was = li.dataset.status;
  li.dataset.status = it.status;
  li.className = it.status + (was && was !== it.status && (it.status === 'ok' || it.status === 'err') ? ' fresh' : '');
  if (was !== it.status) li.querySelector('.ico').replaceChildren(icon(ROW_ICONS[it.status] || ROW_ICONS.wait));
  if (!li.dataset.p) li.querySelector('.chip').textContent = T(LABEL[it.status] || it.status); // gdy się pobiera, stoi tam procent (pulpit.js)
  const name = nameOf(it);
  const src = li.querySelector('.src');
  src.textContent = name || it.src;
  src.title = name ? `${name}\n${it.src}` : it.src;
  src.classList.toggle('named', !!name);
  // pod nazwą link, a gdy film był osadzony na innej stronie – także ona, bo zwykle widać tam numer odcinka
  const from = li.querySelector('.from');
  from.textContent = [name ? short(it.src) : '', pageOf(it) ? T('ze strony') + ' ' + String(it.page).replace(/^https?:\/\//, '') : ''].filter(Boolean).join(' · ');
  from.style.display = from.textContent ? '' : 'none';
  const msg = li.querySelector('.msg');
  msg.textContent = T(it.msg || '');
  msg.style.display = it.msg || it.other ? '' : 'none';
  paintFix(li, it);
  if (it.other) {
    const a = document.createElement('a');
    a.href = it.other; a.textContent = it.other;
    a.addEventListener('click', (e) => { e.preventDefault(); P.openExternal(it.other); });
    msg.append(' ', a);
  }
}

function summary() {
  const done = items.filter((i) => FINISHED.includes(i.status)).length;
  $('empty').style.display = items.length ? 'none' : '';
  paintCounter();
  $('stop').disabled = !running;
  document.body.classList.toggle('busy', running);
  const n = MB.parseInput($('links').value).length;
  $('linkCount').classList.toggle('some', n > 0);
  $('linkCount').textContent = T(n ? `${n} ${pl(n, 'link', 'linki', 'linków')} · Ctrl+Enter startuje` : 'wklej, ile chcesz · Ctrl+Enter startuje');
  const open = items.length - done;
  $('navCount').hidden = !open;
  $('navCount').textContent = open;
  $('start').classList.toggle('ready', !running && n > 0);
  saveSoon(); // każda zmiana linków i kolejki przechodzi tędy
}

function set(it, status, msg) {
  it.status = status;
  if (msg !== undefined) it.msg = msg;
  paint(it);
  summary();
  recapLink(it);
  if (status === 'got') paintGot();
}

function setPill(mode, text, bps = 0, busy = false) {
  $('pill').className = 'pill ' + mode + ($('pill').classList.contains('going') ? ' going' : ''); // o zwierzaku decyduje Tempo
  $('pillText').textContent = T(text);
  Tempo.show(bps, busy);
}
function paintFolder() {
  $('folder').placeholder = defaultPath ? `${T('domyślny')}: ${defaultPath}` : T('domyślny folder');
}

function score() {
  total += 1;
  P.settingsSet({ total });
}

// ------------------------------------------------------------------- silnik mega
async function ping() {
  try {
    const j = await P.bridge('/ping');
    bridgeOk = !!(j && j.ok);
    if (j && j.defaultPath && j.defaultPath !== defaultPath) { defaultPath = j.defaultPath; paintDest(); }
  } catch (e) { bridgeOk = false; }
  paintFolder();
  retryHeld();
}

// --------------------------------------------------------------- dokąd pobierać
// Miejsce jest zapamiętane przy dodaniu linku: zmiana pól na górze dotyczy dopiero następnych.
const animeOn = () => $('animeBtn').getAttribute('aria-pressed') === 'true';

/** Nazwa folderu dozwolona w Windows; "Naruto\\Sezon 1" robi folder w folderze. */
function cleanFolder(name) {
  return String(name || '').split(/[\\/]+/)
    .map((p) => p.replace(/[<>:"|?*\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 100).replace(/[. ]+$/, ''))
    .filter(Boolean)
    .map((p) => (/^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i.test(p) ? '_' + p : p))
    .join('\\');
}
/** Od którego odcinka liczyć; 0 = następny po ostatnim w folderze. */
const startNum = (text) => Number((String(text || '').match(/\d{1,4}/) || [0])[0]);
/** Starsza wersja pamiętała obejrzane odcinki: po obejrzanych 1, 2, 3 liczę od 4. */
const afterSeen = (seen) => { const n = String(seen || '').match(/\d{1,4}/g); return n ? Math.max(...n.map(Number)) + 1 : 0; };
/** Filmy ze stron: format i jakość. Każdy link pamięta wybór z chwili, w której go dodano. */
const FILM_VIDEO = ['mp4', 'mkv', 'webm', 'mov', 'avi'];
const FILM_AUDIO = ['mp3', 'm4a', 'opus', 'ogg', 'flac', 'wav'];
const filmSet = { fmt: 'mp4', video: 'best', audio: 'best' }; // jakość obrazu i dźwięku pamiętam osobno
const isAudio = (fmt) => FILM_AUDIO.includes(fmt);
const filmQ = () => (['flac', 'wav'].includes(filmSet.fmt) ? 'best' : isAudio(filmSet.fmt) ? filmSet.audio : filmSet.video);
const qName = (fmt, q) => (q === 'best' ? 'najwyższa jakość' : isAudio(fmt) ? `${q} kb/s` : q === '2160' ? '4K (2160p)' : q + 'p');
/** "mp3 · 320 kb/s" */
const filmText = (d) => `${(d && d.fmt) || 'mp4'} · ${T(qName((d && d.fmt) || 'mp4', (d && d.quality) || 'best'))}`;
const sameFilm = (a, b) => { const k = (d) => `${(d && d.fmt) || 'mp4'} ${(d && d.quality) || 'best'}`; return k(a) === k(b); };
function paintFilm() {
  const opt = (v, text) => { const o = document.createElement('option'); o.value = v; o.textContent = T(text); return o; };
  $('filmFormat').replaceChildren(...[['Wideo', FILM_VIDEO], ['Sam dźwięk', FILM_AUDIO]].map(([name, list]) => { const g = document.createElement('optgroup'); g.label = T(name); g.append(...list.map((x) => opt(x, x))); return g; }));
  $('filmFormat').value = filmSet.fmt;
  const audio = isAudio(filmSet.fmt), flat = ['flac', 'wav'].includes(filmSet.fmt);
  $('filmQuality').replaceChildren(...(flat ? ['best'] : audio ? ['best', '320', '192', '128'] : ['best', '2160', '1440', '1080', '720', '480', '360']).map((q) => opt(q, qName(filmSet.fmt, q))));
  $('filmQuality').value = filmQ();
  $('filmQuality').disabled = flat;
  $('filmNote').textContent = T(audio ? 'Zapiszę sam dźwięk, bez obrazu.' : ['webm', 'avi'].includes(filmSet.fmt) || (filmSet.fmt === 'mov' && ['best', '2160', '1440'].includes(filmQ())) ? 'Zamiana na ten format może trochę potrwać i obciążyć procesor.' : filmQ() !== 'best' ? 'Gdy film nie ma tej jakości, wezmę najbliższą niższą.' : '');
  $('filmSize').textContent = T(sizeText(filmSet.fmt, filmQ()));
}
/** Ile mniej więcej zajmie godzina filmu, w MB (zmierzone na filmach z YouTube). */
const HOUR = { 2160: 7000, 1440: 3000, 1080: 1300, 720: 600, 480: 300, 360: 160 };
const HOUR_AUDIO = { mp3: 105, m4a: 60, opus: 60, ogg: 90, flac: 450, wav: 620 };
function sizeText(fmt, q) {
  const mb = (n) => (n < 1000 ? `${Math.round(n)} MB` : `${(n / 1000).toFixed(n % 1000 ? 1 : 0)} GB`);
  if (isAudio(fmt)) {
    const rate = q === 'best' ? HOUR_AUDIO[fmt] : Number(q) * 0.43;
    return `Godzina zajmie ok. ${mb(['m4a', 'opus'].includes(fmt) ? Math.min(60, rate) : rate)}.`;
  }
  const k = fmt === 'avi' ? 3 : 1;
  return q === 'best' ? `Godzina zajmie ok. ${mb(HOUR[1080] * k)} w 1080p, a ${mb(HOUR[2160] * k)} w 4K.` : `Godzina zajmie ok. ${mb(HOUR[q] * k)}.`;
}
const SORTS = { folders: 'optFolders', split: 'optSplit', rename: 'optRename', clean: 'optClean' };
/** Co zrobić z plikami po pobraniu, np. "folders,split"; pusty = zostają tak, jak w mega. */
const sortPicked = () => Object.keys(SORTS).filter((k) => $(SORTS[k]).checked).join(',');
/** Formaty do usuwania: przyciski z gotowymi i pole na własne. */
const DEL_READY = ['txt', 'url', 'lnk', 'html', 'nfo', 'pdf', 'docx', 'zip', 'rar', '7z', 'exe', 'mp3', 'srt', 'gif', 'png', 'webp'];
const extList = (t) => [...new Set(String(t || '').toLowerCase().split(/[\s,;.*]+/).filter((x) => /^[a-z0-9_-]{1,12}$/.test(x)))];
let delExt = [];
/** Dla silnika: '' = wszystko poza zdjęciami i filmami. */
const delPicked = () => ($('delPick').checked ? delExt.join(',') : '');
/** Tylko wybrane formaty, ale żadnego nie wybrano = nie usuwaj nic. */
const sortReal = () => ($('delPick').checked && !delExt.length ? sortPicked().split(',').filter((k) => k !== 'clean').join(',') : sortPicked());
/** Podgląd układania: ten sam przepis co w programie (sort.rs), na dwóch przykładowych linkach. */
const SPLIT_NAMES = { pl: ['Zdjęcia', 'Filmy'], de: ['Fotos', 'Videos'], fr: ['Photos', 'Vidéos'], es: ['Fotos', 'Vídeos'], it: ['Foto', 'Video'], pt: ['Fotos', 'Vídeos'], ru: ['Фото', 'Видео'], uk: ['Фото', 'Відео'], tr: ['Fotoğraflar', 'Videolar'], ja: ['写真', '動画'], zh: ['照片', '视频'] };
const DEMO = [['Wakacje', ['IMG_2041.jpg', 'IMG_2042.jpg', 'VID_0007.mp4', 'info.txt']], ['Urodziny', ['IMG_0310.jpg', 'VID_0007.mp4']]];
function sortDemo(o, del) {
  const files = [], gone = [], next = {}, taken = new Set();
  const has = (k) => o.includes(k), [pics, vids] = SPLIT_NAMES[LANG] || ['Photos', 'Videos'];
  DEMO.forEach(([link, list], i) => list.forEach((name) => {
    const [, stem, ext] = name.match(/^(.*)\.(\w+)$/), kind = ext === 'txt' ? '' : ext === 'mp4' ? vids : pics;
    if (has('clean') && (del.length ? del.includes(ext) : !kind)) return gone.push(`${i}/${name}`);
    const tidy = has('split') || has('rename'), dir = has('folders') ? [String(i + 1)] : [];
    if (!tidy && !has('folders')) dir.push(T(link));
    if (kind && has('split')) dir.push(kind);
    const at = dir.join('/');
    let out = name;
    if (kind && has('rename')) out = `${next[at] = (next[at] || 0) + 1}.${ext}`;
    else for (let n = 2; taken.has(at + '/' + out); n++) out = `${stem} (${n}).${ext}`;
    taken.add(at + '/' + out);
    files.push({ dir, name: out, from: name, link: i });
  }));
  return { files, gone };
}
const DEMO_ICONS = {
  dir: 'M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
  pic: 'M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM4 16l4.5-4.5L13 16l2.5-2.5L20 18M15.5 8.5h.01',
  vid: 'M5 5h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM10 9v6l5-3z',
  txt: 'M7 3h7l5 5v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM14 3v5h5M9.5 13h5M9.5 16.5h5',
};
/** Wiersz podglądu: ikonka, nazwa i dopisek. link = z którego linku jest plik (kolor). */
function demoRow(kind, name, note, link) {
  const e = mk('div', 'f ' + kind), n = mk('span', '', name);
  if (link !== undefined) e.dataset.link = link;
  e.append(icon(DEMO_ICONS[kind]), n);
  if (note) e.append(mk('small', '', note));
  return e;
}
const demoKind = (name) => (/\.jpg$/.test(name) ? 'pic' : /\.mp4$/.test(name) ? 'vid' : 'txt');
const demoTag = (i) => { const e = mk('em', '', T(`Link ${i + 1}`)); e.dataset.link = i; return e; };
/** Górą linki z mega, pod nimi foldery, które z nich powstaną. Kolor pokazuje, z którego linku jest plik. */
function paintSorts() {
  const o = sortReal().split(','), r = sortDemo(o, $('delPick').checked ? delExt : []);
  $('demoFrom').replaceChildren(...DEMO.map(([link, list], i) => {
    const box = mk('div', 'fold'), head = demoRow('dir', T(link));
    head.append(demoTag(i));
    box.append(head, ...list.map((f) => { const gone = r.gone.includes(`${i}/${f}`), e = demoRow(demoKind(f), f, gone ? T('do usunięcia') : '', i); e.classList.toggle('gone', gone); return e; }));
    return box;
  }));
  const tops = new Map(); // folder na górze -> { podfolder -> pliki }
  for (const f of r.files) {
    const [top = '', sub = ''] = f.dir;
    if (!tops.has(top)) tops.set(top, new Map());
    const m = tops.get(top);
    if (!m.has(sub)) m.set(sub, []);
    m.get(sub).push(f);
  }
  $('demoTo').replaceChildren(...[...tops].sort((a, b) => !a[0] - !b[0]).map(([top, subs]) => {
    const box = mk('div', top ? 'fold' : 'fold loose'), head = demoRow('dir', top || T('wybrany folder')), rows = (l) => l.map((f) => demoRow(demoKind(f.name), f.name, f.name === f.from ? '' : T(`było: ${f.from}`), f.link));
    if (top && o.includes('folders')) head.append(demoTag(Number(top) - 1));
    box.append(head);
    for (const [sub, list] of [...subs].sort((a, b) => !a[0] - !b[0])) if (sub) { const d = mk('div', 'sub'); d.append(demoRow('dir', sub), ...rows(list)); box.append(d); } else box.append(...rows(list));
    return box;
  }));
}
function paintClean() {
  paintSorts();
  $('cleanBox').hidden = !$('optClean').checked;
  $('delWhat').hidden = !$('delPick').checked;
  $('delNote').hidden = delExt.length > 0;
  $('delChips').replaceChildren(...DEL_READY.map((x) => {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'mini'; b.textContent = x;
    b.setAttribute('aria-pressed', String(delExt.includes(x)));
    b.onclick = () => { delExt = delExt.includes(x) ? delExt.filter((y) => y !== x) : [...delExt, x]; paintClean(); $('delChips').children[DEL_READY.indexOf(x)].focus(); saveSettings(); };
    return b;
  }));
}
const getDest = () => ({
  series: animeOn() ? cleanFolder($('animeName').value).split('\\')[0] : '', start: startNum($('animeStart').value),
  folder: $('folder').value.trim(), cda: $('cdaFolder').value.trim(),
  anime: animeOn() ? cleanFolder($('animeName').value) : '', sort: animeOn() ? '' : sortReal(), del: delPicked(),
  fmt: filmSet.fmt, quality: filmQ(),
});
const joinDir = (base, sub) => (base ? base.replace(/[\\/]+$/, '') + '\\' + sub : '');
const baseDir = (d) => d.folder || (defaultPath !== '.' ? defaultPath : '');
const NO_BASE = 'wybierz w ustawieniach folder, w którym mam zrobić folder serii';

/** Pusty wynik = domyślny folder (a w trybie anime: nie wiem jeszcze, gdzie). */
const megaDir = (d) => (d.anime ? joinDir(baseDir(d), d.anime) : d.folder);
/** CDA, VK i Vidara: folder wybrany na górze, a gdy pusty – podfolder CDA, VK albo Vidara w folderze na mega. Anime: od razu folder anime. */
const cdaDir = (d, site = 'CDA') => (d.anime ? joinDir(d.cda || baseDir(d), d.anime) : d.cda || joinDir(baseDir(d), site));

function paintDest() {
  const d = getDest();
  const on = animeOn();
  const auto = cdaDir({ ...d, cda: '' });
  $('cdaFolder').placeholder = on ? auto || T('folder z mega + nazwa serii') : `${auto || 'CDA'} · ${T('reszta stron osobno')}`;
  document.body.classList.toggle('anime', on);
  for (const id of ['animeName', 'animeStart']) $(id).parentElement.hidden = !on;
  $('animeInfo').hidden = !on;
  $('sorts').disabled = on; $('sortsOff').hidden = !on; $('sortsHint').hidden = on;
  const m = megaDir(d);
  const c = cdaDir(d);
  $('animeInfo').textContent = T(!d.anime ? 'Wpisz nazwę folderu — utworzę go i tam trafią następne linki.'
    : !m ? NO_BASE
      : `Zapiszę w: ${m}${P && P.name === 'app' && c !== m ? ` · filmy ze stron w: ${c}` : ''}`);
  paintSums();
  if (d.anime && m) paintNext(d, m);
}

/** Podpowiedź, od którego odcinka ruszy numerowanie (patrzy, co już leży w folderze). */
let nextSeq = 0;
async function paintNext(d, dir) {
  if (!P || P.name !== 'app') return;
  const seq = ++nextSeq;
  try {
    const [n] = await P.appCall('episodes', { dir, series: d.series, skip: skipFor(d), start: d.start, peek: true });
    const g = await P.appCall('gaps', { dir, series: d.series, start: d.start, skip: skipFor(d) });
    if (seq === nextSeq && animeOn()) $('animeInfo').textContent += T(` · następny: ${d.series} odc. ${n}`) + (g.missing.length ? T(` · brakuje: ${g.missing.slice(0, 20).join(', ')}`) : '');
  } catch (e) { /* tylko podpowiedź */ }
}

/** W trybie anime nazwa jest potrzebna, zanim linki pójdą dalej. */
function destReady() {
  if (!animeOn() || cleanFolder($('animeName').value)) return true;
  toast('Wpisz nazwę serii', 'warn');
  $('animeName').focus();
  return false;
}

/** Ten sam link nie pobiera się dwa razy: zostaje pierwszy wiersz, a powtórka jest anulowana. true: nie ma już czego dodawać. */
async function dropSame(it) {
  const seen = new Set(), mine = it.jobs || [];
  let busy = [];
  if (P.name === 'app') { try { busy = await P.appCall('megaSame', { links: it.mega }); } catch (e) { /* silnik i tak drugi raz nie doda */ } }
  const others = items.filter((i) => i !== it && ['send', 'hold', 'ask', 'name', 'ok'].includes(i.status));
  const adopt = [], keep = [];
  it.mega.forEach((u, n) => {
    const k = MB.norm(u), job = busy[n];
    if (seen.has(k)) return;
    seen.add(k);
    if (others.some((i) => (i.status !== 'ok' ? items.indexOf(i) < items.indexOf(it) : !(i.jobs || []).length || (i.jobs || []).some((id) => liveJobs.has(id))) && i.mega.some((x) => MB.norm(x) === k))) return;
    // zadanie bez wiersza na liście, np. program zamknął się tuż po dodaniu: przejmuję je zamiast pobierać od nowa
    if (job && !mine.includes(job)) { if (!items.some((i) => i !== it && (i.jobs || []).includes(job))) adopt.push(job); return; }
    keep.push(n);
  });
  if (keep.length === it.mega.length) return false;
  if (it.eps && it.eps.length === it.mega.length) it.eps = keep.map((n) => it.eps[n]);
  if (keep.length) { it.mega = keep.map((n) => it.mega[n]); return false; }
  if (adopt.length) { it.jobs = adopt; set(it, 'ok', 'ten link już się pobiera'); return true; }
  set(it, 'dup', 'ten link już się pobiera, więc drugi raz go nie biorę');
  log('warn', `powtórzony link anulowany: ${short(it.src)}`);
  return true;
}

async function deliver(it, mega) {
  if (mega) it.mega = mega;
  if (it.status !== 'ask') set(it, 'send', '');
  const where = megaDir(it.dest);
  if (it.dest.anime && !where) {
    set(it, 'err', NO_BASE); log('err', NO_BASE); return;
  }
  if (await dropSame(it)) return;
  if (!it.named && !it.dest.anime && (named(it) || ($('optPick').checked && canPick(it)))) { askName(it); return; }
  try {
    const { sort, series, del } = it.dest;
    let sorts = sort === true ? Object.keys(SORTS) : String(sort || '').split(',').filter(Boolean);
    if (it.only) sorts = sorts.filter((x) => x !== 'clean'); // ktoś sam wybrał pliki, więc żadnego z nich nie usuwam
    let extra = sorts.length ? '&sort=' + sorts.join(',') + (del && !it.only ? '&del=' + encodeURIComponent(del) : '') : '';
    if (it.folder && !series) extra += '&name=' + encodeURIComponent(it.folder);
    if (it.only && !series) extra += '&only=' + it.only.join(',');
    if (series) {
      // pojedynczy plik dostaje numer od razu (zgodnie z kolejnością linków), folder mega – po pobraniu
      const single = it.mega.map((u) => !/\/folder\/|#F!/i.test(u));
      if (single.length === 1 && single[0] && !it.eps && await askNum(it, where)) return;
      if (!it.eps && it.num) it.eps = [it.num];
      if (!it.eps && P.name === 'app') {
        const nums = await P.appCall('episodes', { dir: where, series, skip: skipFor(it.dest, it), start: it.dest.start, count: single.filter(Boolean).length });
        it.eps = single.map((s) => (s ? nums.shift() : 0));
      }
      if (single.length === 1 && single[0] && it.eps && it.eps[0]) { it.num = it.eps[0]; it.name = `${series} odc. ${it.num}`; }
      extra = `&anime=${encodeURIComponent(series)}&ep=${(it.eps || []).join(',')}&skip=${skipFor(it.dest, it).join(',')}&start=${it.dest.start || 0}`;
    }
    const j = await P.bridge('/add?path=' + encodeURIComponent(where) + extra, { method: 'POST', body: it.mega.join('\n') });
    if (j && j.ok) {
      it.jobs = j.jobs || [];
      delete it.only;
      set(it, 'ok', `${it.mega.length === 1 ? 'link mega' : it.mega.length + ' ' + pl(it.mega.length, 'link', 'linki', 'linków') + ' mega'} → ${(it.folder && !series ? joinDir(where || baseDir(it.dest), it.folder) || it.folder : where) || 'folder domyślny'}${!series ? '' : it.eps && it.eps[0] ? ` · ${series} odc. ${it.eps.filter(Boolean).join(', ')}` : ' · odcinki ponumeruję po pobraniu'}`);
      log('ok', `mega: dodane do pobierania · ${label(it)}`);
      sent++;
      score();
      fx.at(rowFor(it), 34);
    } else {
      set(it, 'err', 'mega: ' + ((j && j.error) || 'nie udało się'));
      log('err', it.msg);
      }
  } catch (e) {
    set(it, 'err', 'mega: ' + (e.message || e));
    log('err', it.msg);
  }
}

// ---- zanim link ruszy: nazwa folderu i wybór plików
let nameBox = null;
/** Czy pytać o nazwę: tylko przy linkach, które program złapał sam. */
const named = (it) => !!it.caught && $('optAskName').checked;
function askName(it) {
  set(it, 'name', '');
  log('info', named(it) ? `link mega czeka na nazwę folderu · ${label(it)}` : `link mega czeka na wybór plików · ${label(it)}`);
  if (nameBox) return nameBox.paint();
  offerName();
  P.appCall('askName', { tell: true }).catch(() => {});
}
/** Pyta o pierwszy czekający link. Pokazuje się, gdy ktoś patrzy na program i nie ma innego okienka; dalej w kolejce czekają następne. */
function offerName() {
  if (!restored || nameBox || document.hidden || document.querySelector('.news')) return;
  if (renameWait) { const w = renameWait; renameWait = null; return renameBox(w); }
  const it = items.find((i) => i.status === 'name');
  if (!it) return;
  const rest = () => items.filter((i) => i !== it && i.caught && !i.named && !i.dest.anime && !FINISHED.includes(i.status) && !['send', 'ok'].includes(i.status) && !isFilm(i));
  const must = named(it), grid = canPick(it) ? pickGrid(it, () => nameBox && nameBox.paint(), (name) => { if (!nameBox) return; if (name) { nameBox.box.querySelector('header p').textContent = name; inp.placeholder = oneFolder(name); } }) : null;
  const all = mk('div', grid ? 'naming picker' : 'list naming'), from = mk('p', 'src', nameOf(it) || it.src), count = mk('span', 'upline');
  const more = mk('label', 'check'), tick = mk('input'), many = mk('span');
  tick.type = 'checkbox'; more.append(tick, many);
  const go = mk('button', 'primary', T('Pobierz')), none = mk('button', 'ghost', T('Bez nazwy')), drop = mk('button', 'ghost', T('Nie pobieraj'));
  const { inp, lab } = folderField(it.hint, go);
  const field = mk('div', 'pfield');
  field.append(lab, inp, mk('small', '', T('Bez nazwy pliki trafią tam, gdzie zwykle.')), more);
  all.append(...(grid ? [grid.root] : [from]), field);
  inp.oninput = () => nameBox && nameBox.paint();
  const end = (f) => {
    const list = tick.checked ? [it, ...rest()] : [it];
    list.forEach(f);
    nameBox.shut();
    summary(); saveSoon();
    retryHeld();
  };
  const take = (name) => { if (grid) grid.keep(); end((i) => { i.named = true; i.folder = name; if (name && !nameOf(i)) i.title = name; if (i.status === 'name') set(i, 'hold', ''); else paint(i); }); };
  go.onclick = () => { const n = oneFolder(inp.value); if (n || !must) take(n); };
  none.onclick = () => take('');
  drop.onclick = () => end((i) => set(i, 'dup', 'nie pobieram, bo tak wybrano'));
  for (const b of [go, none, drop]) b.type = 'button';
  const box = newsBox(T(grid ? 'Co pobrać?' : 'Jak nazwać folder?'), T(must ? 'Złapałem link mega. Pobieranie ruszy, gdy odpowiesz.' : 'Pobieranie ruszy, gdy odpowiesz.'), all, () => [...(grid ? [count] : []), drop, ...(must ? [none] : []), go], () => { nameBox = null; if (grid) grid.end(); }, true);
  if (grid) { box.box.classList.add('wide'); growButton(box.box); }
  nameBox = { ...box, paint: () => {
    const s = grid && grid.sum(), n = must ? rest().length : 0;
    count.textContent = s ? T(`Wybrane: ${num(s.n)} z ${num(s.all)}`) + ` · ${sizeOr0(s.bytes)}` : '';
    none.disabled = !!s && !s.n; go.disabled = none.disabled || (must && !oneFolder(inp.value));
    more.hidden = !n; if (!n) tick.checked = false; many.textContent = T(`to samo dla pozostałych: ${n}`); } };
  nameBox.paint();
  if (must) { inp.focus(); inp.select(); }
  P.appCall('askName', { tell: false }).catch(() => {});
}
/** Jeden folder, bez podfolderów. */
const oneFolder = (t) => cleanFolder(String(t || '').replace(/[\\/]+/g, ' ')).replace(/^_pobieranie$/i, 'pobieranie');
document.addEventListener('visibilitychange', offerName);

async function retryHeld() {
  if (delivering) return;
  delivering = true;
  try {
    for (const it of items.filter((i) => i.status === 'hold')) {
      await deliver(it);
      if (it.status === 'hold') break;
    }
  } finally { delivering = false; }
}

// --------------------------------------------------------------- pobieranie
const DL_LABEL = { run: 'pobieranie', pause: 'pauza', wait: 'w kolejce', prep: 'przygotowanie', done: 'gotowe', conv: 'zamiana formatu', err: 'błąd', stop: 'zatrzymane' };
const dlRows = new Map();
const dlSeen = new Map();
const jobSeen = new Map();
const errSeen = new Set();   // ten sam błąd tego samego pliku idzie do logów tylko raz
let quietUntil = 0;          // po resecie: chwila ciszy, aż silnik posprząta
let skipSeen = null;         // ile plików silnik już pominął (żeby meldować tylko nowe)
let noticeSeq = null;        // ostatni pokazany komunikat silnika
let dlPaused = false;
let liveJobs = new Set(); // zadania mega, które jeszcze się pobierają

const fmtSize = (b) => {
  if (!b || b <= 0) return '';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  let v = b;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return (v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)) + ' ' + u[i];
};
/** 75 → "1:15" */
const clock = (s) => { const p = (n) => String(n).padStart(2, '0'), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60; return h ? `${h}:${p(m)}:${p(s % 60)}` : `${m}:${p(s % 60)}`; };
const realText = (t) => (t && !/^(-+|speed|\s*)$/i.test(t) ? t : '');

// ---- miniaturki (tylko w aplikacji): to, co się pobiera, i to, co przed chwilą doszło.
// Kafelek trafia na ekran dopiero z gotowym obrazkiem i od tej chwili jest widoczny ok. sekundy,
// więc nie ma pustych pól ani kafelków, które znikają, zanim się wczytają.
const PHOTO_RE = /\.(jpe?g|jfif|png|gif|webp|bmp|avif|tiff?|heic|heif)(\.mctemp)?$/i;
const VIDEO_RE = /\.(mp4|mkv|avi|mov|wmv|webm|m4v|flv|mpe?g|ts|m2ts|mts|3gp|ogv|divx|asf)(\.mctemp)?$/i;
const THUMB_MAX = 8;
const THUMB_SHOW_MS = 1200;
const thumbTiles = new Map();
let thumbSeq = -1;

const fileUrl = (p) => '/plik/' + String(p).replace(/\\/g, '/').replace(/^\/+/, '').split('/')
  .map(encodeURIComponent).join('/');

function loadImage(url) {
  return new Promise((resolve) => {
    const img = new Image();
    const t = setTimeout(() => resolve(null), 6000);
    img.onload = () => { clearTimeout(t); resolve(img.naturalWidth > 1 ? img : null); };
    img.onerror = () => { clearTimeout(t); resolve(null); };
    img.src = url;
  });
}

/** Obrazek dla pliku: zdjęcie wprost z dysku, film (albo zdjęcie, którego nie umiem pokazać) – z aplikacji. */
async function thumbImage(kind, path) {
  if (kind === 'photo') {
    const img = await loadImage(fileUrl(path) + '?v=' + Date.now());
    if (img) return img;
  }
  try {
    const r = await P.appCall('thumb', { path });
    if (r && r.url) return await loadImage(r.url + '?v=' + Date.now());
  } catch (e) { /* brak miniatury */ }
  return null;
}

function mountThumb(t, img) {
  if (!thumbTiles.has(t.key)) return false; // w międzyczasie niepotrzebny
  if (!t.el) {
    t.el = document.createElement('div');
    t.el.className = 'thumb ' + t.kind + (t.live ? ' live' : '');
    if (t.live) { const bar = document.createElement('div'); bar.className = 'bar'; bar.append(document.createElement('i')); t.el.append(bar); }
    $('thumbs').append(t.el);
    $('thumbs').classList.add('on');
  }
  const old = t.el.querySelector('img');
  if (old) old.remove();
  t.el.prepend(img);
  t.shown = true;
  return true;
}

function dropThumb(key, now) {
  const t = thumbTiles.get(key);
  if (!t) return;
  thumbTiles.delete(key);
  const el = t.el;
  const done = () => { if (el) el.remove(); if (!$('thumbs').childElementCount) $('thumbs').classList.remove('on'); };
  if (!el || now) return done();
  el.classList.add('out');
  setTimeout(done, 380);
}

async function liveThumb(t, path, at) {
  if (t.busy || Date.now() < t.nextTry) return;
  if (t.shown && (document.hidden || at - t.at < .02)) return; // następna klatka dopiero, gdy doszło coś nowego i ktoś patrzy
  t.busy = true;
  t.tries++;
  const img = await thumbImage(t.kind, path);
  t.busy = false;
  // podgląd idzie do przodu razem z filmem; gdy klatki jeszcze nie ma, próbuję coraz rzadziej
  t.nextTry = Date.now() + (img ? 10000 : 3000 * Math.min(t.tries, 10));
  if (img) { t.tries = 0; t.at = at; mountThumb(t, img); }
}

async function recentThumb(t, path) {
  const img = await thumbImage(t.kind, path);
  if (!img || !mountThumb(t, img)) return dropThumb(t.key, true);
  setTimeout(() => dropThumb(t.key), THUMB_SHOW_MS); // sekunda liczona od pokazania
}

function paintThumbs(j) {
  if (!P || P.name !== 'app') return;
  const recent = j.recent || [];
  if (!$('optThumbs').checked) { // podgląd wyłączony
    for (const k of [...thumbTiles.keys()]) dropThumb(k, true);
    if (recent.length) thumbSeq = recent[recent.length - 1].seq;
    return;
  }
  const alive = new Set();
  // 1) pliki, które właśnie się pobierają
  for (const d of j.items || []) {
    if (d.state !== 'run' || !d.file) continue;
    // W trakcie pobierania pokazuję tylko filmy (początek filmu da się pokazać od razu).
    // Zdjęcie pojawia się dopiero po pobraniu – z niedokończonego pliku widać by było sam kawałek.
    const kind = VIDEO_RE.test(d.name || '') ? 'video' : null;
    if (!kind) continue;
    const key = 'r' + d.id;
    alive.add(key);
    let t = thumbTiles.get(key);
    if (!t) {
      if (thumbTiles.size >= THUMB_MAX) continue;
      t = { key, kind, live: true, el: null, shown: false, tries: 0, nextTry: 0, at: 0, busy: false };
      thumbTiles.set(key, t);
    }
    if (t.el && d.size > 0) t.el.querySelector('.bar i').style.transform = `translateX(${(Math.min(100, (d.done / d.size) * 100) - 100).toFixed(1)}%)`;
    liveThumb(t, d.file, d.size > 0 ? d.done / d.size : 0);
  }
  for (const [key, t] of thumbTiles) {
    if (t.live && !alive.has(key)) dropThumb(key);
  }
  // 2) pliki, które przed chwilą doszły – tyle, ile jest wolnych miejsc; reszty nie gonię
  if (thumbSeq < 0) thumbSeq = recent.length ? recent[recent.length - 1].seq : 0; // starych nie pokazuję
  const fresh = recent.filter((r) => r.seq > thumbSeq);
  if (recent.length) thumbSeq = Math.max(thumbSeq, recent[recent.length - 1].seq);
  for (const r of fresh.slice(-THUMB_MAX)) {
    if (thumbTiles.size >= THUMB_MAX) break;
    const t = { key: 'f' + r.seq, kind: r.kind, live: false, el: null, shown: false };
    thumbTiles.set(t.key, t);
    recentThumb(t, r.file);
  }
}

function setStat(id, v) {
  const el = $(id);
  if (el.textContent === String(v)) return;
  el.textContent = v;
  const box = el.parentElement;
  box.classList.remove('bump');
  void box.offsetWidth;
  box.classList.add('bump');
}

/** Stan całości na dole menu. */
function paintState(active, queued, j) {
  if (dlPaused) setPill('wait', 'pauza');
  else if (active) {
    const bps = Tempo.parse(realText(j.speed));
    setPill('on', bps ? (bps >= 1048576 ? (bps / 1048576).toFixed(1) + ' MB/s' : fmtSpeed(bps)) : (j.items || []).some((d) => Number.isFinite(d.conv)) ? 'zamiana formatu' : 'pobieranie', bps, true);
  }
  else if (items.some((i) => ['ask', 'name', 'captcha'].includes(i.status))) setPill('wait', 'czeka na Ciebie');
  else if (j.errors) setPill('wait', 'ponawiam');
  else if (queued || running) setPill('on', 'pracuję');
  else setPill('on', 'gotowy');
}

/** "3 zdjęcia · 1 film", bez zer. */
const counts = (j) => [j.photos && `${j.photos} ${pl(j.photos, 'zdjęcie', 'zdjęcia', 'zdjęć')}`, j.videos && `${j.videos} ${pl(j.videos, 'film', 'filmy', 'filmów')}`].filter(Boolean).join(' · ');

function paintDownloads(j) {
  // lista: tylko to, co pobiera się w tej chwili (plus ewentualne błędy)
  const alive = new Set();
  let active = 0;
  for (const d of j.items || []) {
    alive.add(d.id);
    let li = dlRows.get(d.id);
    const home = homeOf(d);
    if (!li) {
      li = document.createElement('div');
      li.innerHTML = '<span class="nm"></span><span class="chip"></span><div class="pb"><div class="pf"></div></div><div class="meta"><span></span><span></span></div><div class="why" hidden></div>';
      dlRows.set(d.id, li);
    }
    if (li.parentElement !== home) home.append(li);
    const conv = d.state === 'run' && Number.isFinite(d.conv);
    const pct = conv ? d.conv : d.size > 0 ? Math.min(100, (d.done / d.size) * 100) : 0;
    li.className = 'dl ' + d.state;
    li.querySelector('.nm').textContent = d.name || 'plik';
    li.querySelector('.nm').title = d.name || '';
    li.querySelector('.chip').textContent = T(DL_LABEL[conv ? 'conv' : d.state] || d.state);
    li.querySelector('.pf').style.transform = `translateX(${(pct - 100).toFixed(1)}%)`;
    const meta = li.querySelectorAll('.meta span');
    meta[0].textContent = T(d.state === 'err' ? (d.error || d.status || '') : conv ? (Number.isFinite(d.left) ? `zostało ${clock(d.left)}` : 'liczę, ile to potrwa…') : realText(d.speed));
    meta[1].textContent = conv ? `${d.fmt} · ${pct}%${d.will ? ` · ≈ ${fmtSize(d.will)}` : ''}` : d.size > 0 ? `${fmtSize(d.done) || '0 B'} / ${fmtSize(d.size)} · ${Math.floor(pct)}%` : '';
    const why = li.querySelector('.why');
    why.hidden = !(d.slow && d.state === 'run' && !conv);
    if (!why.hidden) { why.textContent = T(d.slow); why.title = T('Program pobiera na próbę kilka MB z szybkiego serwera i porównuje prędkość.'); }
    if (d.state === 'err' && Date.now() > quietUntil) {
      const key = (d.file || d.name || d.id) + '|' + (d.error || d.status || '');
      if (!errSeen.has(key)) {
        if (errSeen.size > 400) errSeen.clear();
        errSeen.add(key);
        log('warn', `pobieranie: ${d.error || d.status || 'błąd'} — jeszcze próbuję`);
      }
    }
    dlSeen.set(d.id, d.state);
    if (d.state !== 'err') active++;
  }
  for (const [id, li] of dlRows) {
    if (alive.has(id)) continue;
    dlRows.delete(id);
    dlSeen.delete(id);
    li.remove();
  }

  // liczniki
  const queued = (j.waiting || 0) + (j.prepping || 0) + (j.preparing || 0);

  // pliki, z których silnik zrezygnował (usunięte z mega albo błąd wracał w kółko)
  const sk = j.skipped || { total: 0, dead: 0 };
  if (skipSeen === null || sk.total < skipSeen.total) skipSeen = { total: 0, dead: 0 };
  if (sk.total > skipSeen.total) {
    const n = sk.total - skipSeen.total;
    const dead = Math.max(0, Math.min(n, sk.dead - skipSeen.dead));
    if (dead) log('err', `pominięte pliki: ${dead} — usunięte albo zablokowane na mega`);
    if (n - dead) log('err', `pominięte pliki: ${n - dead} — błąd wracał mimo ponawiania (${sk.reason || 'błąd'})`);
    toast(`Pominięte pliki z błędem: ${n}`, 'warn');
    skipSeen = { total: sk.total, dead: sk.dead };
  }

  // komunikaty silnika
  const fresh = new Map();
  for (const nt of j.notices || []) {
    if (noticeSeq !== null && nt.seq <= noticeSeq) continue;
    noticeSeq = nt.seq;
    const text = String(nt.text || '');
    const g = fresh.get(text) || { n: 0, kind: nt.kind };
    g.n++;
    fresh.set(text, g);
  }
  if (noticeSeq === null) noticeSeq = 0;
  for (const [text, g] of fresh) {
    log(g.kind === 'err' ? 'err' : 'info', text + (g.n > 1 ? ` (×${g.n})` : ''));
    if (g.kind === 'err') toast(text, 'err');
  }

  // silnik melduje, gdy cały link jest pobrany i rozłożony
  liveJobs = new Set((j.jobs || []).filter((x) => x.state === 'run').map((x) => x.id));
  for (const job of j.jobs || []) {
    const mine = items.find((i) => (i.jobs || []).includes(job.id));
    if (mine && job.name && !mine.title && !mine.name && mine.jobs.length === 1) { mine.title = job.name; paint(mine); saveSoon(); }
    const was = jobSeen.get(job.id);
    jobSeen.set(job.id, job.state);
    if (was === job.state || job.state === 'run') continue;
    if (mine && job.state === 'sorted') { keepPlace(mine, job); saveSoon(); }
    if (job.state === 'dead') {
      // mega nic nie oddało: jeden komunikat zamiast prób pobierania wszystkiego
      const why = job.error || 'link nie działa';
      const it = items.find((i) => (i.jobs || []).includes(job.id));
      if (it) { set(it, 'err', 'mega: ' + why); }
      log('err', `mega: ${why}${it ? ' · ' + label(it) : ''}`);
      toast('Link z mega nie działa — ' + why, 'err');
      continue;
    }
    const row = items.find((i) => i.status === 'ok' && (i.jobs || []).includes(job.id));
    if (row && row.jobs.every((id) => (j.jobs.find((x) => x.id === id) || { state: 'done' }).state !== 'run')) {
      const where = megaDir(row.dest) || defaultPath;
      if (job.state === 'err') set(row, 'err', `sortowanie: ${job.error || 'nie udało się'}`);
      else set(row, 'got', '→ ' + (job.series ? `${where} · ${job.videos ? `${job.series} odc. ${job.from === job.to ? job.to : `${job.from}–${job.to}`}` : 'nie było w nim filmów'}`
        : job.state === 'sorted' ? [job.folder || job.number ? joinDir(where, job.folder || String(job.number)) : where, counts(job)].filter(Boolean).join(' · ') : [where, counts(job.got || {})].filter(Boolean).join(' · ')));
    }
    if (was === undefined) continue;
    if (job.state === 'sorted' && job.series) {
      const eps = job.from === job.to ? `odc. ${job.to}` : `odc. ${job.from}–${job.to}`;
      log(job.videos ? 'ok' : 'warn', job.videos ? `${job.series} ${eps} gotowe` : `${job.series}: nie było w nim filmów`);
      if (job.videos) toast(`${job.series} ${eps} gotowe`, 'ok');
      paintDest();
    } else if (job.state === 'sorted' && job.photos + job.videos > 0) {
      log('ok', `${job.folder || job.number ? `folder ${job.folder || job.number} gotowy` : `${job.name} gotowe`} · ${counts(job)}${job.removed ? ` · usunięte pliki: ${job.removed}` : ''}`);
      toast(job.folder || job.number ? `Folder ${job.folder || job.number} gotowy` : `${job.name} gotowe`, 'ok');
      fx.at($('cardDl'), 40);
    } else if (job.state === 'err') {
      log('err', `sortowanie: ${job.error || 'nie udało się'}`);
    }
  }
  dlPaused = !!j.paused;
  $('dlPause').textContent = T(dlPaused ? 'wznów' : 'pauza');
  paintState(active, queued, j);
  paintThumbs(j);
}

async function pollDownloads() {
  let j = null;
  if (bridgeOk) {
    try { j = await P.bridge('/downloads'); } catch (e) { /* ping to wyłapie */ }
    if (j && j.ok) lastMB = j; else j = null;
  }
  const c = await cdaState();
  recapBusy(c);
  let n = null;
  try { n = await P.appCall('counts'); } catch (e) { /* zostaną zera */ }
  if (j || c) { if (j) dlPaused = !!j.paused || !!(c && c.paused); try { paintBoard(j || lastMB, c, n); } catch (e) { console.error(e); } } // same ozdoby: nie mogą zatrzymać kolejki
  if (!j && !(c && (c.items.length || cdaShown))) return;
  paintDownloads(withCda(j || { items: [], stats: (lastMB && lastMB.stats) || {} }, c));
}

// ----------------------------------------------------------------- filmy z CDA, VK i Vidary
let lastMB = null;
let cdaSeen = null;      // ostatni zakończony film, o którym już napisałem
let cdaShown = false;
let cdaActive = false;

async function cdaState() {
  if (P.name !== 'app') return null;
  let c;
  try { c = await P.appCall('cdaState'); } catch (e) { return null; }
  cdaActive = c.items.length > 0;
  paintExt(c.ext);
  if (cdaSeen === null) cdaSeen = 0;
  for (const d of [...c.items.map((x) => ({ ...x, id: x.id.replace(/^cda/, '') })), ...c.finished]) {
    if (!d.named) continue;
    const it = items.find((i) => i.cda === d.id && i.status === 'cda' && i.name !== d.name);
    // tytuł karty z Zen mówi więcej niż nazwa pliku od strony z filmem; numer z trybu anime wygrywa zawsze
    if (it && (!it.title || (it.dest && it.dest.series))) { it.name = d.name; paint(it); saveSoon(); }
  }
  for (const f of c.finished) {
    if (f.seq <= cdaSeen) continue;
    cdaSeen = f.seq;
    const it = items.find((i) => i.cda === f.id && i.status === 'cda');
    if (f.ok) {
      if (it) { set(it, 'got', f.path ? `→ ${f.path}${f.size ? ` · ${fmtSize(f.size)}` : ''}` : ''); score(); fx.at(rowFor(it)); }
      log('ok', `${f.site}: pobrane „${f.name}”`);
      toast(`Pobrane z ${f.site}: ` + f.name, 'ok');
      paintDest();
    } else {
      if (it) {
        it.retry = f.retry || '';
        it.tries = (it.tries || 0) + 1;
        it.failedAt = Date.now();
        const self = willRetry(it);
        set(it, 'err', `${f.site}: ${f.error}${self ? ` · ${self}` : ''}`);
        if (self) { log('warn', `„${label(it)}” — ${it.msg}`); continue; } // jeszcze nie koniec, więc bez alarmu
      }
      const what = it ? label(it) : f.named ? f.name : short(f.url);
      log('err', `„${what}” — ${f.site}: ${f.error}`);
      toast(`Nie pobrano: ${what}`, 'err');
    }
  }
  autoFix(c.zen);
  return c;
}

// ----------------------------------------------------------------- naprawianie nieudanych
// Nieudany film zostaje w swoim wierszu ze swoim folderem i numerem odcinka. Nowa próba albo nowy link
// wchodzi na jego miejsce, a numer jest cały czas zajęty, więc następne linki go nie zabiorą.
const MAX_TRIES = 5;
const failed = (it) => it.status === 'err' && (isFilm(it) || !!it.num);
const sameDir = (a, b) => !!a && !!b && a.series.toLowerCase() === b.series.toLowerCase() && joinDir(a.cda || baseDir(a), a.anime).toLowerCase() === joinDir(b.cda || baseDir(b), b.anime).toLowerCase();

/** Numery, których nie wolno dać nowym linkom: czekają na naprawę. */
const skipFor = (dest, me) => [...new Set(items.filter((i) => i !== me && i.num && failed(i) && sameDir(i.dest, dest)).map((i) => i.num))].sort((a, b) => a - b);

function willRetry(it) {
  if ((it.tries || 0) >= MAX_TRIES) return '';
  if (it.retry === 'zen') return 'spróbuję sam, gdy włączysz przeglądarkę z rozszerzeniem';
  if (it.retry === 'soon') return 'za chwilę spróbuję sam';
  return '';
}

// ----------------------------------------------------------------- który to odcinek
// Gdy w folderze anime brakuje jakiegoś odcinka, nie zgaduję, czy link to on, czy następny: pytam.
const askingIn = (dest) => items.filter((i) => i.status === 'ask' && sameDir(i.dest, dest));
/** Nieudany z tym numerem, na którego miejsce może wejść nowy link. */
const brokenNum = (it, n) => items.find((i) => i !== it && i.num === n && failed(i) && sameDir(i.dest, it.dest));

/** true = wiersz czeka na odpowiedź i na razie nie pobieram. */
async function askNum(it, dir) {
  if (P.name !== 'app' || !it.dest.series || it.num || it.next) return false;
  let g;
  try { g = await P.appCall('gaps', { dir, series: it.dest.series, start: it.dest.start, skip: skipFor(it.dest, it) }); } catch (e) { return false; }
  const lost = items.filter((i) => i !== it && i.num && failed(i) && i.retry !== 'soon' && sameDir(i.dest, it.dest)
    && (i.failedAt || 0) < (it.addedAt || 0) && !g.have.includes(i.num)).map((i) => i.num);
  const nums = [...new Set([...g.missing, ...lost])].sort((a, b) => a - b);
  const idx = items.indexOf(it);
  // przed tym linkiem czeka już inny: gdybym puścił ten, zabrałby tamtemu numer
  const queued = askingIn(it.dest).some((i) => items.indexOf(i) < idx);
  if (!nums.length && !queued) return false;
  const was = it.status === 'ask';
  it.gaps = nums;
  it.nextNum = g.next;
  it.taken = [...g.have, ...g.busy];
  it.hint = nums.concat(g.next).includes(it.hint) ? it.hint : 0;
  set(it, 'ask', askText(it));
  // doszedł kolejny czekający: pozostałe dostają przycisk "wszystkie po kolei" (chyba że ktoś właśnie wpisuje numer)
  if (!was) askingIn(it.dest).forEach((i) => { if (i !== it && !rowFor(i).querySelector('.fix input')) paint(i); });
  if (!was && nums.length) {
    if (!queued) {
      log('warn', `brakuje odc. ${nums.join(', ')} — wybierz przy linku, który to odcinek`);
      toast('Który to odcinek? Wybierz na liście', 'warn');
      P.appCall('notify', { text: T(`${it.dest.series}: brakuje odc. ${nums.slice(0, 8).join(', ')}`) + '. ' + T('Który to odcinek? Wybierz na liście') }).catch(() => {});
    }
    P.appCall('filmHint', { url: MB.isMega(it.src) ? '' : it.src, title: it.title || '', series: it.dest.series, nums: [...nums, g.next] }).then((h) => {
      if (it.status !== 'ask') return;
      it.hint = h.num || 0;
      it.found = h.title || '';
      set(it, 'ask', askText(it));
    }).catch(() => {});
  }
  return true;
}
function askText(it) {
  const t = it.found || it.title;
  return `${it.gaps.length ? `W folderze brakuje: ${it.gaps.slice(0, 20).join(', ')}. Który to odcinek?` : 'Czeka na wybór przy linku wyżej.'}${t ? ` Tytuł filmu: „${t}”.` : ''}`;
}

/** Odpowiedź: numer odcinka albo 0 = następny po kolei. */
async function pickNum(it, n) {
  if (it.status !== 'ask') return;
  if (n && (it.taken || []).includes(n)) { toast(`Odc. ${n} już jest w folderze albo właśnie się pobiera`, 'warn'); return; }
  if (n) {
    const old = brokenNum(it, n);
    if (old) { dropRow(old); log('info', `odc. ${n}: nowy link zamiast nieudanego (${short(old.src)})`); }
    it.num = n;
    it.name = `${it.dest.series} odc. ${n}`;
  } else it.next = true;
  set(it, isFilm(it) ? 'cda' : 'send', ''); // od razu, żeby drugie kliknięcie nic nie zrobiło
  await goOnAsk(it);
  // reszta czekających: może już nie być o co pytać
  for (const i of askingIn(it.dest)) await goOnAsk(i);
  saveSoon();
}
async function pickAllNext(it) {
  const list = askingIn(it.dest);
  list.forEach((i) => { i.next = true; set(i, isFilm(i) ? 'cda' : 'send', ''); });
  for (const i of list) await goOnAsk(i); // po kolei, żeby numery szły jak na liście
  saveSoon();
}
const goOnAsk = (it) => (isFilm(it) ? startCda(it) : deliver(it, it.mega.length ? null : MB.findMega(it.src)));

function dropRow(it) {
  const li = rows.get(it.id);
  rows.delete(it.id);
  const at = items.indexOf(it);
  if (at >= 0) items.splice(at, 1);
  if (li) li.remove();
}

function paintAsk(box, it, btn) {
  if (!it.gaps.length) return;
  const add = (text, n) => { if (n && n === it.hint) text += ' · na to wskazuje tytuł'; btn(text, () => pickNum(it, n === it.nextNum ? 0 : n)).classList.toggle('hint', !!n && n === it.hint); };
  for (const n of it.gaps.slice(0, 10)) add(`odc. ${n} (brakujący)`, n);
  add(`odc. ${it.nextNum} (następny)`, it.nextNum);
  const other = btn('inny numer', () => {
    other.remove();
    const inp = document.createElement('input');
    inp.type = 'text'; inp.inputMode = 'numeric'; inp.placeholder = T('numer i Enter');
    inp.addEventListener('keydown', (e) => {
      const n = Number(inp.value.trim());
      if (e.key !== 'Enter') return;
      if (Number.isInteger(n) && n > 0 && n < 10000) pickNum(it, n); else toast('Wpisz numer odcinka, np. 8', 'warn');
    });
    box.append(inp);
    inp.focus();
  });
  if (askingIn(it.dest).length > 1) btn('wszystkie po kolei jako następne', () => pickAllNext(it));
}

/** Jeszcze raz ten sam wiersz: ten sam folder, numer i nazwa. */
function retry(it) {
  if (!failed(it)) return;
  if (MB.isMega(it.src)) { it.eps = it.num ? [it.num] : it.eps; it.mega = []; set(it, 'wait', ''); run(); return; }
  set(it, 'cda', 'próbuję jeszcze raz…');
  startCda(it);
}

function autoFix(zen) {
  if (dlPaused) return;
  for (const it of items) {
    if (!failed(it) || !isFilm(it) || !willRetry(it)) continue;
    if (it.retry === 'zen' && !zen) continue;
    // pierwsza próba od razu, gdy tylko Zen się pojawi; następne coraz rzadziej
    const pause = it.retry === 'zen' && (it.tries || 0) < 2 ? 5000 : 60000 * (it.tries || 1);
    if (Date.now() - (it.failedAt || 0) < pause) continue;
    log('step', `naprawiam: ${label(it)}`);
    retry(it);
  }
}

/** Wstawia nowy link na miejsce nieudanego. Zwraca powód odmowy albo ''. */
function replace(it, b) {
  const url = MB.plain(b.url);
  const mega = MB.isMega(url);
  if (!b.stream && !mega && !MB.isVideo(url)) return 'to nie jest link mega ani film ze znanej strony';
  if (mega && it.num && /\/folder\/|#F!/i.test(url)) return 'to jest cały folder mega, a tu potrzebny jest jeden odcinek';
  if (items.some((i) => i !== it && !FINISHED.includes(i.status) && MB.norm(i.src) === MB.norm(url) && !b.stream && (!isFilm(i) || sameFilm(i.dest, it.dest)))) return 'ten link już jest na liście';
  const old = short(it.src);
  if (it.cda) recapDo('again', { key: it.cda });
  recapDo('again', { key: 'l' + it.src });
  it.src = url;
  it.stream = b.stream || undefined;
  it.title = b.title || it.title;
  it.page = b.page || it.page;
  if (!it.num) it.name = undefined;
  it.cda = undefined; it.other = null; it.retry = ''; it.tries = 0; it.failedAt = 0;
  it.root.visited.add(MB.norm(url));
  if (old !== short(url)) log('info', `podmieniony link${it.num ? ` (odc. ${it.num})` : ''}: ${old} → ${short(url)}`);
  retry(it);
  saveSoon();
  return '';
}

/** Nieudany wiersz, na którego miejsce wchodzi ten link: ten sam film albo inny odtwarzacz na tej samej stronie odcinka. */
function brokenFor(b) {
  const url = MB.plain(b.url);
  const h = MB.host(url);
  const path = (s) => (s ? s.url.split('?')[0] : '');
  return items.find((i) => {
    if (!failed(i)) return false;
    const o = MB.host(i.src);
    const here = !!b.page || sameDir(i.dest, getDest()); // wklejony do innego folderu to osobne zadanie
    if (h && o) { if (here && h.key === o.key && h.code === o.code) return true; } else if (here && MB.norm(i.src) === MB.norm(url)) return !b.stream || !i.stream || path(i.stream) === path(b.stream);
    // "single": na stronie był tylko jeden odtwarzacz, więc to na pewno ten sam odcinek
    return !!b.single && !!b.page && !!b.title && MB.norm(b.page) !== MB.norm(url) && i.page === b.page && i.title === b.title;
  });
}

/** Numer odcinka z wiersza zapisanego przez starszą wersję: z nazwy gotowego pliku. */
function numOf(it) {
  if (it.num) return it.num;
  const m = String(it.msg || '').match(/ odc\. (\d+)(?:\.\w+)?$/);
  return m && ['got', 'ok'].includes(it.status) ? Number(m[1]) : 0;
}
/** Nieudany bez numeru: gdy z lewej jest odc. 7, a z prawej 9, to jest to 8. Bez pewności z obu stron nie zgaduję. */
function guessNum(it) {
  const same = items.filter((i) => i.dest && sameDir(i.dest, it.dest));
  const at = same.indexOf(it);
  let l = at - 1;
  while (l >= 0 && !numOf(same[l])) l--;
  let r = at + 1;
  while (r < same.length && !numOf(same[r])) r++;
  if (l < 0 || r >= same.length) return 0;
  const free = [];
  for (let n = numOf(same[l]) + 1; n < numOf(same[r]); n++) free.push(n);
  return free.length === r - l - 1 ? free[at - l - 1] : 0;
}

function withCda(j, c) {
  if (!c) return j;
  cdaShown = c.items.length > 0;
  const now = c.items.filter((d) => d.state !== 'wait' && !d.held), held = c.items.filter((d) => d.held).length;
  const bps = now.reduce((s, d) => s + (d.state === 'run' ? d.speed : 0), 0);
  const st = j.stats || {};
  return {
    ...j,
    items: [...(j.items || []), ...now.map((d) => ({ ...d, speed: d.state === 'run' && d.speed ? `${d.site} · ${fmtSpeed(d.speed)}` : d.site }))],
    waiting: (j.waiting || 0) + c.items.length - now.length - held,
    speed: bps ? [realText(j.speed), 'filmy ' + fmtSpeed(bps)].filter(Boolean).join(' + ') : j.speed,
    stats: { ...st, done: (st.done || 0) + c.done, videos: (st.videos || 0) + c.done, mp4: (st.mp4 || 0) + c.done },
    paused: j.paused || c.paused,
  };
}

/** Film, który aplikacja pobiera sama: ze znanej strony albo z adresem złapanym w przeglądarce. */
const isFilm = (it) => !!it.stream || MB.isVideo(it.src);

async function startCda(it) {
  if (P.name !== 'app') {
    set(it, 'err', 'filmy pobiera tylko aplikacja');
    return;
  }
  const site = MB.isVk(it.src) ? 'VK' : MB.isCda(it.src) ? 'CDA' : (MB.host(it.src) || { name: 'Inne' }).name;
  const dir = cdaDir(it.dest, site);
  if (it.dest.anime && !dir) { set(it, 'err', NO_BASE); log('err', NO_BASE); return; }
  if (await askNum(it, dir)) return;
  try {
    const r = await P.appCall('cdaAdd', { url: it.src, dir, series: it.dest.series, skip: skipFor(it.dest, it), start: it.dest.start, fmt: it.dest.fmt, quality: it.dest.quality, stream: it.stream, title: it.title, num: it.num || 0 });
    if (r.have) { it.retry = ''; set(it, 'got', r.error); return; }
    if (r.ok && items.some((i) => i !== it && i.status === 'cda' && i.cda === r.id)) {
      it.retry = ''; set(it, 'dup', 'ten film już się pobiera, więc drugi raz go nie biorę'); log('warn', `powtórzony link anulowany: ${short(it.src)}`); return;
    }
    if (!r.ok) { it.retry = ''; it.tries = 0; set(it, 'err', `${site}: ${r.error}`); log('err', `„${label(it)}” — ${it.msg}`); return; }
    it.cda = r.id;
    if (r.name) it.name = r.name;
    if (r.num) it.num = r.num;
    set(it, 'cda', `${filmText(it.dest)} → ${r.dir}${r.name ? ' · ' + r.name : ''}`);
    log('step', `${site} → ${short(it.src)}`);
  } catch (e) { set(it, 'err', `${site}: ${e.message || e}`); log('err', it.msg); }
}

// ------------------------------------------------------------------ kolejka
function waitEvent(test, ms) {
  return new Promise((resolve) => {
    const off = P.subscribe((ev) => { if (test(ev)) { clearTimeout(t); off(); resolve(ev); } });
    const t = setTimeout(() => { off(); resolve(null); }, ms);
  });
}

function addItem(src, parent) {
  const it = { id: nextId++, src, depth: parent ? parent.depth + 1 : 0, root: parent ? parent.root : null,
    status: 'wait', msg: '', mega: [], other: null, dest: parent ? parent.dest : getDest(), addedAt: Date.now() };
  if (parent) Object.assign(it, { caught: parent.caught, named: parent.named, folder: parent.folder, hint: parent.hint, from: parent.from });
  if (!it.root) it.root = { visited: new Set() };
  it.root.visited.add(MB.norm(src));
  if (parent) {
    let idx = items.indexOf(parent) + 1;
    while (idx < items.length && items[idx].root === parent.root && items[idx].depth > parent.depth) idx++;
    items.splice(idx, 0, it);
  } else items.push(it);
  paint(it);
  return it;
}

function spawn(it, urls) {
  if (it.depth + 1 > MB.MAX_DEPTH) {
    set(it, 'err', 'za długi łańcuch linków — przerywam');
    log('err', 'za długi łańcuch linków — przerywam');
    return;
  }
  for (const u of urls) {
    addItem(u, it);
    log('link', `dalej → ${short(u)}`);
  }
  set(it, 'chain', urls.length === 1 ? 'w środku był kolejny link — idę dalej' : `w środku: ${urls.length} ${pl(urls.length, 'link', 'linki', 'linków')} — idę dalej`);
}

async function readPage(it, url) {
  set(it, 'read', 'czytam stronę…');
  log('step', `czytam ${short(url)}`);
  const loaded = waitEvent((ev) => ev.kind === 'closed' || (ev.kind === 'loaded' && ev.data && MB.hostOf(ev.data.url) === MB.hostOf(url)), 30000);
  await P.nav(url, {});
  const ev = await loaded;
  if (ev && ev.kind === 'closed') throw new Error('karta została zamknięta');
  let mega = [];
  let follow = [];
  for (let i = 0; i < 7 && !stopReq; i++) {
    await sleep(i ? 800 : 400);
    let page = null;
    try { page = await P.extract(); } catch (e) { continue; }
    if (!page || !page.urls) continue;
    mega = [];
    page.urls.forEach((u) => MB.findMega(u).forEach((m) => { if (!mega.includes(m)) mega.push(m); }));
    follow = MB.pickFollow(page.urls.filter((u) => MB.hostOf(u) !== MB.hostOf(url)), [...it.root.visited]);
    if (mega.length || follow.length) break;
  }
  return { mega, follow };
}

// Podgląd strony (aplikacja): wysuwa się dopiero, gdy captcha nie przejdzie sama.
const CAPTCHA_GRACE = 4000;
function browserPane(show) {
  if (P && P.name === 'app') P.appCall('browser', { show }).catch(() => {});
}

async function bypass(it) {
  set(it, 'run', 'otwieram bypass.city…');
  log('step', `bypass.city ← ${short(it.src)}`);
  let needClick = false;
  let saidWaiting = false;
  let graceTimer = null;
  const settle = () => { clearTimeout(graceTimer); graceTimer = null; if (needClick) { needClick = false; browserPane(false); } };
  const waiter = MB.waitBypass(P.subscribe, {
    onState: (s) => {
      if (it.status !== 'run' && it.status !== 'captcha') return;
      if (s === 'captcha') {
        if (needClick || graceTimer) return;
        set(it, 'run', 'captcha — sprawdzam, czy przejdzie sama…');
        graceTimer = setTimeout(() => {
          graceTimer = null;
          if (it.status !== 'run') return;
          needClick = true;
          set(it, 'captcha', 'bypass.city prosi o captchę — kliknij ją');
          log('warn', 'captcha nie przeszła sama — kliknij ją w oknie po prawej');
          browserPane(true);
          if (P.attention) P.attention();
        }, CAPTCHA_GRACE);
      } else {
        const clicked = needClick;
        settle();
        set(it, 'run', 'czekam na link…');
        if (!saidWaiting) { saidWaiting = true; log('info', clicked ? 'captcha zaliczona, czekam na link…' : 'captcha przeszła sama, czekam na link…'); }
      }
    },
  });
  try {
    await P.nav('https://bypass.city/bypass?bypass=' + encodeURIComponent(it.src) + '&redirect=true', {});
  } catch (e) {
    waiter.cancel('nie mogę otworzyć bypass.city: ' + (e.message || e));
  }
  try {
    return await waiter;
  } finally {
    settle();
  }
}

async function processItem(it) {
  const kind = MB.kind(it.src);
  if (kind === 'mega') return deliver(it, MB.findMega(it.src));
  if (isFilm(it)) return startCda(it);
  if (!useBypass()) {
    set(it, 'off', 'to nie jest link mega ani film ze znanej strony — ruszy sam, gdy włączysz bypass.city');
    log('warn', `pominięty (tryb „Tylko gotowe linki”): ${short(it.src)}`);
    return;
  }
  try {
    let mega = [];
    let follow = [];
    let other = null;
    if (kind === 'paste') {
      ({ mega, follow } = await readPage(it, it.src));
    } else {
      const r = await bypass(it);
      mega = r.mega;
      other = r.other;
      follow = MB.pickFollow(r.urls, [...it.root.visited]);
      if (!mega.length && other) {
        const ok = MB.kind(other);
        log('info', `bypass.city oddał: ${short(other)}`);
        if (ok === 'other') {
          // nieznana strona – zaglądam, czy jest na niej mega albo kolejny link
          const pg = await readPage(it, other);
          mega = pg.mega;
          pg.follow.forEach((u) => { if (!follow.some((f) => MB.norm(f) === MB.norm(u))) follow.push(u); });
        } else {
          const rest = follow.filter((u) => MB.norm(u) !== MB.norm(other));
          if (ok === 'paste' && rest.length) follow = rest; // treść pasty przyszła już z bypass.city
          else if (rest.length === follow.length && !it.root.visited.has(MB.norm(other))) follow.unshift(other);
        }
      }
    }
    if (mega.length) return deliver(it, mega);
    if (follow.length) return spawn(it, follow);
    it.other = other || null;
    set(it, 'other', kind === 'paste' ? 'na tej stronie nie ma linku mega ani kolejnego linku do odblokowania'
      : 'strona docelowa nie ma linku mega');
    log('warn', `brak mega dla ${short(it.src)}`);
  } catch (e) {
    if (stopReq) return set(it, 'wait', '');
    set(it, 'err', e.message || String(e));
    log('err', `${short(it.src)} — ${it.msg}`);
  }
}

async function run() {
  if (running) return;
  running = true;
  stopReq = false;
  summary();
  const before = sent;
  try {
    let it;
    // gotowe linki mega, CDA, VK i Vidara idą pierwsze – nie czekają za captchami innych linków
    while (!stopReq && (it = items.find((i) => i.status === 'wait' && (MB.isMega(i.src) || isFilm(i))) || items.find((i) => i.status === 'wait'))) {
      await processItem(it);
      await sleep(500);
    }
  } finally {
    try { await P.done({}); } catch (e) {}
    const stopped = stopReq;
    running = false;
    stopReq = false;
    summary();
    if (stopped) log('info', 'zatrzymane');
    else if (items.length) {
      const got = sent - before;
      log(got ? 'ok' : 'info', 'koniec kolejki');
      if (got) fx.rain();
    }
    // link dodany w ostatniej chwili, gdy pętla już się kończyła, a "running" jeszcze trzymało
    if (!stopped && items.some((i) => i.status === 'wait')) setTimeout(run, 0);
  }
}

// ------------------------------------------------- wklejanie wielu linków
// Po każdym linku sam wskakuje przecinek i nowa linia, więc można wklejać jeden za drugim.
function insertLinks(box, text) {
  box.focus();
  // execCommand zamiast podmiany value: działa Ctrl+Z
  if (!document.execCommand('insertText', false, text)) box.setRangeText(text, box.selectionStart, box.selectionEnd, 'end');
  box.scrollTop = box.scrollHeight;
  summary();
}
function pasteLinks(e) {
  const box = $('links');
  const text = e.clipboardData ? e.clipboardData.getData('text') : '';
  if (!/https?:\/\//i.test(text)) return; // zwykły tekst wkleja się normalnie
  const before = box.value.slice(0, box.selectionStart);
  const rest = before + '\n' + box.value.slice(box.selectionEnd);
  const have = new Set(MB.parseInput(rest).map(MB.norm));
  const all = MB.parseInput(text);
  const fresh = all.filter((u) => !have.has(MB.norm(u)));
  if (!all.length) return;
  e.preventDefault();
  if (!fresh.length) return toast('Ten link już tu jest', 'warn');
  const glue = !before || /\n\s*$/.test(before) ? '' : /,\s*$/.test(before) ? '\n' : ',\n';
  insertLinks(box, glue + fresh.join(',\n') + ',\n');
}
function typeLinks(e) {
  // spacja / Enter / przecinek zaraz po wpisanym linku kończy go tak samo
  if (e.ctrlKey || e.metaKey || e.altKey || ![' ', 'Enter', ','].includes(e.key)) return;
  const box = $('links');
  const line = box.value.slice(0, box.selectionStart).split('\n').pop().trim();
  const tail = box.value.slice(box.selectionEnd);
  if (/^https?:\/\/\S+[^\s,]$/i.test(line) && (!tail || tail[0] === '\n')) { e.preventDefault(); insertLinks(box, ',\n'); }
}

// ------------------------------------------------------- proxy → SmartProxy
let pxRunning = false;
let pxBusy = false;
const fmtSpeed = (b) => (b >= 1048576 ? (b / 1048576).toFixed(2) + ' MB/s' : Math.round(b / 1024) + ' KB/s');

/** Stan aktualizacji: przycisk w menu i wiersz w ustawieniach. */
let updAsked = false;
function paintUpdate(u) {
  const text = { checking: 'Sprawdzam…', latest: 'Masz najnowszą wersję', found: `Jest nowa wersja ${u.new}`, downloading: `Pobieram wersję ${u.new}: ${u.pct}%`, ready: `Wersja ${u.new} jest gotowa do instalacji`, error: 'Nie udało się sprawdzić aktualizacji' }[u.state] || '';
  $('updVer').textContent = T(`Wersja ${u.version}`);
  $('updText').textContent = T(text);
  const b = $('updBtn'), busy = u.state === 'downloading' && updAsked;
  b.hidden = !['found', 'ready', 'downloading'].includes(u.state);
  b.disabled = busy;
  b.title = b.lastElementChild.textContent = T(busy ? text : `Zaktualizuj do ${u.new}`);
  $('updCheck').disabled = u.state === 'checking' || u.state === 'downloading';
  $('updNow').disabled = u.state === 'checking' || busy;
  if (u.state === 'latest' && updAsked) { updAsked = false; toast('Masz najnowszą wersję', 'ok'); }
  if (u.state === 'error') { if (updAsked) toast('Nie udało się zaktualizować', 'err'); updAsked = false; log('warn', 'aktualizacja: ' + u.error); }
}
let updLast = null;

// ------------------------------------------------------- rozszerzenie w przeglądarce
let extLast = null;
const REFRESH = ['Chrome, Edge, Brave, Opera: wejdź na chrome://extensions i przy MegaBypass kliknij strzałkę odświeżania.', 'Zen i Firefox: wejdź na about:addons, kliknij kółko zębate i wybierz „Sprawdź dostępność aktualizacji”. Jeśli to nie pomoże, wgraj jeszcze raz plik firefox-zen\\MegaBypass.xpi.', 'Możesz też poczekać. Chrome i podobne odświeżą je same w kilka minut, a Zen w ciągu doby.'];
function paintExt(e, force) {
  const sig = JSON.stringify(e || null);
  if (!e || (sig === extLast && !force)) return;
  extLast = sig;
  const old = e.list.filter((x) => x.old), names = (l) => l.map((x) => x.name).join(', ');
  const kind = !e.on ? 'off' : old.length ? 'old' : 'on';
  const title = { off: 'Nie widzę rozszerzenia', old: `Rozszerzenie wymaga odświeżenia: ${names(old)}`, on: `Rozszerzenie działa: ${names(e.list)}` }[kind];
  const more = e.on ? e.list.map((x) => T(`${x.name}: ${x.old ? `masz wersję ${x.version || '< 1.4'}, a powinna być ${x.want}` : `wersja ${x.version}, wszystko się zgadza`}`)).join('\n') : T('Włącz przeglądarkę z rozszerzeniem. Program zauważy je w kilkanaście sekund.');
  const b = $('extState');
  b.className = $('extLine').className = kind;
  b.children[1].textContent = T({ off: 'Brak rozszerzenia', old: 'Odśwież rozszerzenie', on: 'Rozszerzenie działa' }[kind]);
  b.title = `${T(title)}\n${more}`;
  $('extLine').querySelector('b').textContent = T(title);
  $('extLine').querySelector('small').textContent = more;
  const note = document.querySelector('.news .ext');
  if (note) note.classList.toggle('fine', kind === 'on');
}
const refreshList = (ul) => ul.replaceChildren(...REFRESH.map((t) => { const li = document.createElement('li'); li.textContent = T(t); return li; }));

// ------------------------------------------------------- „Co nowego”
// Każda zmiana to jedna linia listy: "- ✨ **Tytuł.** opis" (✨ nowość, ⚡ ulepszenie, 🔧 naprawa).
const NEWS_KINDS = [
  ['new', '✨', 'Nowość', 'M12 3l1.9 5.6L19.5 10.5l-5.6 1.9L12 18l-1.9-5.6L4.5 10.5l5.6-1.9zM19 16v4M17 18h4'],
  ['better', '⚡', 'Ulepszenie', 'M13 3 5 13.5h6L10 21l8-10.5h-6z'],
  ['fix', '🔧', 'Naprawa', 'M14.5 6.5a4 4 0 0 0-5.2 5.2L4 17l3 3 5.3-5.3a4 4 0 0 0 5.2-5.2L15 12l-3-3z'],
];
function readNews(md) {
  const out = [];
  for (const line of String(md || '').split(/\r?\n/)) {
    const h = /^##\s+(\d+\.\d+\.\d+)/.exec(line);
    if (h) { out.push({ v: h[1], items: [] }); continue; }
    const m = /^- (\S+) \*\*(.+?)\*\*\s*(.*)$/u.exec(line);
    const k = m && NEWS_KINDS.find((x) => x[1] === m[1]);
    if (k && out.length) out[out.length - 1].items.push({ k: k[0], title: m[2].replace(/\.$/, ''), text: m[3].replace(/`/g, '') });
  }
  return out;
}
const vnum = (v) => String(v).split('.').reduce((s, n) => s * 1000 + Number(n), 0);
const mk = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
const icon = (d) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); s.setAttribute('viewBox', '0 0 24 24'); p.setAttribute('d', d); s.append(p); return s; };
/** Wersje nowsze niż from (puste = wszystkie): po polsku, gdy jest polski opis, inaczej po angielsku. */
const newsList = (r, from) => { const own = LANG === 'pl' ? readNews(r.pl) : []; return readNews(r.en).map((x) => own.find((y) => y.v === x.v) || x).filter((x) => x.items.length && (!from || vnum(x.v) > vnum(from))); };
const newsRows = (list) => list.map((x, i) => {
  const d = mk('details'), s = mk('summary');
  d.open = i < 3;
  s.append(mk('b', '', x.v)); d.append(s);
  for (const [k, , name, path] of NEWS_KINDS) {
    const its = x.items.filter((n) => n.k === k);
    if (!its.length) continue;
    const c = mk('span', 'n ' + k); c.append(icon(path), String(its.length)); c.title = T(name); s.append(c);
    for (const n of its) { const row = mk('div', 'it ' + k), ic = mk('i'), tx = mk('div'); ic.append(icon(path)); tx.append(mk('small', '', T(name)), mk('b', '', n.title)); if (n.text) tx.append(mk('p', '', n.text)); row.append(ic, tx); d.append(row); }
  }
  return d;
});
/** Wspólne okno: nagłówek, lista, przyciski. Zamyka je Esc, kliknięcie obok i przyciski (firm: tylko przyciski, żeby nie znikło przypadkiem). */
function newsBox(title, sub, all, buttons, closed, firm = false) {
  const shade = mk('div', 'news'), box = mk('div', 'box'), head = mk('header'), img = mk('img'), tt = mk('div'), foot = mk('footer');
  box.setAttribute('role', 'dialog'); box.setAttribute('aria-modal', 'true'); box.setAttribute('aria-label', title);
  img.src = 'icon128.png'; img.alt = '';
  tt.append(mk('h3', '', title), mk('p', '', sub));
  head.append(img, tt);
  const key = (e) => { if (e.key === 'Escape' && !firm) shut(); };
  const shut = () => { shade.remove(); document.removeEventListener('keydown', key); if (closed) closed(); setTimeout(() => { offerName(); offerRecap(); }, 300); };
  document.addEventListener('keydown', key);
  shade.onclick = (e) => { if (e.target === shade && !firm) shut(); };
  foot.append(...buttons(shut));
  box.append(head, all, foot); shade.append(box); document.body.append(shade);
  if (firm) box.tabIndex = -1;
  (firm ? box : foot.lastElementChild).focus({ preventScroll: true }); // spacja wciśnięta przy pisaniu nie może zamknąć podsumowania
  return { box, foot, shut };
}

// ----------------------------------------------------------------- podsumowanie pobierania
// Liczy je program (recap.rs), a tu tylko się pokazuje: raz, gdy ktoś patrzy na okno. Samo okna nie otwiera.
let recapLast = null, recapWas = null;
const recapTold = new Set();
const recapDo = (what, a = {}) => (P && P.name === 'app' ? P.appCall('recap', { do: what, ...a }).catch(() => null) : Promise.resolve(null));
/** Link, z którego nic nie wyszło. Filmy i zadania mega program zna sam. */
function recapLink(it) {
  const key = 'l' + it.src;
  if (['err', 'other'].includes(it.status) && !it.cda && !(it.jobs || []).length) { recapTold.add(key); recapDo('fail', { key, name: label(it), why: it.msg || '' }); }
  else if (recapTold.delete(key)) recapDo('again', { key });
}
/** Czy jeszcze coś dojdzie: odblokowuję linki albo sam ponowię nieudany film. */
function recapBusy(c) {
  if (!restored) return;
  const on = running || items.some((i) => failed(i) && isFilm(i) && willRetry(i) && (i.retry !== 'zen' || !!(c && c.zen)));
  if (on !== recapWas) { recapWas = on; recapDo('busy', { on }); }
}
const span = (s) => { const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60; return T(h ? `${h} godz. ${m} min` : m ? `${m} min ${s % 60} s` : `${s} s`); };
function offerRecap() {
  const r = recapLast;
  if (!r || document.hidden || document.querySelector('.news')) return;
  const all = mk('div', 'list recap'), bad = r.failed > 0;
  const say = mk('div', 'say ' + (bad ? 'bad' : 'good')), tx = mk('div');
  tx.append(mk('b', '', T(!r.files ? 'Nic się nie pobrało' : bad ? `Nie pobrało się: ${r.failed}` : 'Wszystko się pobrało')));
  if (bad) tx.append(mk('p', '', T('Niżej widzisz, czego brakuje i dlaczego.')));
  say.append(icon(bad ? 'M12 8v5m0 3.5v.1M12 3 2.5 20h19z' : 'm5 12.5 4.5 4.5L19 7.5'), tx);
  const tiles = mk('div', 'tiles');
  for (const [n, name] of [[r.files, 'pobrane pliki'], [r.photos, 'zdjęcia'], [r.videos, 'filmy'], [r.other, 'inne pliki']]) { const t = mk('div'); t.append(mk('b', '', n.toLocaleString(LANG)), mk('span', '', T(name))); tiles.append(t); }
  const facts = mk('dl'), fact = (k, v) => { if (v) facts.append(mk('dt', '', T(k)), mk('dd', '', v)); };
  const a = new Date(r.start * 1000), b = new Date(r.end * 1000), day = a.toDateString() !== b.toDateString();
  const at = (d) => d.toLocaleString(LANG, { ...(day ? { day: 'numeric', month: 'short' } : {}), hour: '2-digit', minute: '2-digit' });
  fact('Czas pobierania', span(r.secs));
  fact('Początek i koniec', `${at(a)} → ${at(b)}`);
  fact('Rozmiar', fmtSize(r.bytes));
  fact('Usunięte zbędne pliki', r.removed ? String(r.removed) : '');
  all.append(say, tiles, facts);
  if (r.sites.length) {
    all.append(mk('h4', '', T('Z jakich stron')));
    for (const s of [...r.sites].sort((x, y) => y.bytes - x.bytes)) {
      const row = mk('div', 'site');
      row.append(mk('b', '', s.name === 'Inne' ? T('inne strony') : s.name), mk('span', '', [counts(s), s.other ? `inne pliki: ${s.other}` : '', fmtSize(s.bytes)].filter(Boolean).map(T).join(' · ')));
      all.append(row);
    }
  }
  if (bad) {
    all.append(mk('h4', '', T('Czego brakuje')));
    for (const f of r.fails) { const row = mk('div', 'miss'); row.append(mk('b', '', f.name || T('link')), mk('span', '', T(f.why))); all.append(row); }
    if (r.more) all.append(mk('p', 'wait', T(`i jeszcze ${r.more}`)));
  }
  const box = newsBox(T('Pobieranie skończone'), T('Program nie zaktualizuje się, dopóki nie zamkniesz tego okna.'), all, (shut) => {
    const ok = mk('button', 'primary', T('Zamknij')); ok.type = 'button';
    ok.onclick = async () => { recapLast = null; shut(); onRecap(await recapDo('close', { end: r.end })); offerUpd(); };
    return [ok];
  }, null, true);
  recapBox = { ...box, end: r.end };
}
let recapBox = null;
/** Doszło coś nowego, a okno jeszcze wisi: pokazuję już razem. */
function onRecap(r) {
  recapLast = r && r.sites ? r : null;
  if (recapLast && recapBox && recapBox.end !== r.end && recapBox.box.isConnected) recapBox.shut();
  if (recapLast && updBox) updBox.shut(); // aktualizacja wróci, gdy podsumowanie zniknie
  offerRecap();
}
document.addEventListener('visibilitychange', offerRecap);

/** Okno nowej wersji: co się zmieni (z GitHuba), postęp pobierania i przycisk. */
let updBox = null;
async function showUpd() {
  const u = updLast;
  if (!u || !u.new || document.querySelector('.news')) return;
  try { localStorage.setItem('mb-upd', u.new); } catch (e) {}
  const all = mk('div', 'list'), wait = mk('p', 'wait', T('Wczytuję listę zmian…'));
  all.append(wait);
  const now = mk('button', 'primary'), later = mk('button', 'ghost', T('Później')), line = mk('div', 'upline'), text = mk('small'), bar = mk('i');
  now.type = later.type = 'button';
  now.onclick = askUpdate;
  text.setAttribute('aria-live', 'polite');
  line.append(text, bar);
  updBox = { v: u.new, now, text, bar, asked: false };
  updBox.shut = newsBox(T(`Jest nowa wersja ${u.new}`), `${u.version} → ${u.new}`, all, (shut) => { later.onclick = shut; return [line, later, now]; }, () => { updBox = null; }).shut;
  paintUpd(updLast);
  let list = [];
  try { list = newsList(await P.appCall('updNews', {}), u.version); } catch (e) {}
  if (list.length) all.replaceChildren(...newsRows(list)); else wait.textContent = T('Nie udało się wczytać listy zmian. Zobaczysz ją po aktualizacji.');
}
function paintUpd(u) {
  if (!updBox) return;
  const load = u.state === 'downloading', busy = updAsked && u.state !== 'error';
  if (busy) updBox.asked = true;
  updBox.now.textContent = T(u.install === false ? 'Otwórz stronę pobierania' : 'Zaktualizuj teraz');
  updBox.now.disabled = busy && u.install !== false;
  updBox.bar.hidden = !load;
  updBox.bar.style.setProperty('--p', (load ? u.pct : 0) + '%');
  updBox.text.textContent = T(u.state === 'error' && updBox.asked ? 'Nie udało się zaktualizować' : load ? `Pobieram wersję ${u.new}: ${u.pct}%` : u.install === false ? '' : 'Program zamknie się na chwilę i wróci sam. Niedokończone pobierania ruszą dalej.');
}
async function askUpdate() {
  updAsked = true;
  try { onUpdate(await P.appCall('update', { do: 'install' })); } catch (e) { log('err', 'aktualizacja: ' + (e.message || e)); }
  if (updLast && updLast.install === false) updAsked = false;
}
/** Samo okno pokazuje się raz na wersję i tylko, gdy ktoś patrzy na program. */
function offerUpd() {
  const u = updLast;
  if (!u || !u.new || !['found', 'downloading', 'ready'].includes(u.state) || document.hidden || recapLast) return;
  let seen = '';
  try { seen = localStorage.getItem('mb-upd'); } catch (e) {}
  if (updAsked ? !updBox : seen !== u.new) showUpd();
}
document.addEventListener('visibilitychange', offerUpd);

/** Okno z listą zmian: po aktualizacji tylko nowe wersje (od from), z ustawień wszystkie. */
async function showNews(from) {
  let r;
  try { r = await P.appCall('news', {}); } catch (e) { return; }
  const list = newsList(r, from);
  if (!list.length || document.querySelector('.news')) return;
  const all = mk('div', 'list');
  // po aktualizacji przeglądarka dalej trzyma stare rozszerzenie
  const ext = mk('div', 'ext'), et = mk('div'), ul = mk('ul', 'plain'), open = mk('button', 'mini', T('Otwórz folder z rozszerzeniami'));
  refreshList(ul);
  open.type = 'button'; open.onclick = () => P.appCall('extensions', {});
  et.append(mk('b', '', T('Masz rozszerzenie w przeglądarce? Po aktualizacji programu odśwież też je.')), ul, open);
  ext.append(icon('M20 11a8 8 0 1 0-2.3 6M20 5v6h-6'), et);
  all.append(ext);
  all.append(...newsRows(list));
  newsBox(T(from ? `Co nowego w wersji ${list[0].v}` : 'Co nowego'), from ? `${from} → ${list[0].v}` : `MegaBypass ${list[0].v}`, all, (shut) => { const ok = mk('button', 'primary', T('Zamknij')); ok.type = 'button'; ok.onclick = shut; return [ok]; });
  if (extLast) paintExt(JSON.parse(extLast), true);
}
const onUpdate = (u) => { updLast = u; paintUpdate(u); paintUpd(u); offerUpd(); };

async function pxSmart() {
  if (P.name !== 'app') return;
  try {
    const j = await P.bridge('/smartproxy');
    $('pxSmart').textContent = T(j.enabled ? `SmartProxy jest włączone. Proxy na liście: ${j.count}` : `SmartProxy jest wyłączone. Proxy na liście: ${j.count}`);
    $('cardProxy').classList.toggle('locked', !j.enabled);
    $('cardProxy').inert = !j.enabled;
  } catch (e) { $('pxSmart').textContent = ''; }
}

function pxCount() {
  const n = $('pxList').value.split('\n').filter((l) => l.trim() && !/^\s*[#;]/.test(l)).length;
  $('pxCount').textContent = n || '';
}

function pxApplied(r) {
  if (!r) return;
  if (r.ok) {
    log('ok', `SmartProxy: wpisane działające proxy: ${r.added}`);
    toast('Działające proxy są już w pobieraniu', 'ok');
    pxSmart();
  } else log('warn', 'SmartProxy: ' + r.error);
}

async function pxApply() {
  if (pxBusy) return;
  pxBusy = true;
  try {
    const r = await P.appCall('proxyApply', {});
    pxApplied(r);
  } catch (e) { log('err', 'SmartProxy: ' + (e.message || e)); } finally { pxBusy = false; }
}

const PX_SHORT = 6;
let pxOpen = false, pxTopKey = '', pxLast = null;
/** Pola z długą listą: zwinięte pokazują kilka linii, rozwinięte prawie całe okno. */
function paintUnfold() {
  for (const b of document.querySelectorAll('.unfold')) {
    const el = $(b.dataset.for), on = el.classList.contains('tall');
    b.textContent = T(on ? 'zwiń listę' : 'rozwiń listę'); b.setAttribute('aria-expanded', String(on)); b.hidden = el.hidden;
  }
}
function pxPaint(s) {
  $('pxResult').hidden = !s.total;
  $('pxPhase').textContent = s.running ? T(s.phase) : '';
  $('pxFill').style.width = s.total ? ((s.done / s.total) * 100).toFixed(1) + '%' : '0';
  setStat('pxDone', `${s.done}/${s.total}`);
  setStat('pxOk', s.ok);
  setStat('pxSlow', s.slow);
  setStat('pxBad', s.bad);
  pxLast = s;
  const all = s.top || [], key = JSON.stringify([all, pxOpen, LANG]);
  $('pxMore').hidden = all.length <= PX_SHORT;
  $('pxMore').textContent = pxOpen ? T('zwiń listę') : T(`pokaż wszystkie: ${all.length}`);
  $('pxMore').setAttribute('aria-expanded', String(pxOpen));
  $('pxTop').classList.toggle('open', pxOpen);
  if (key !== pxTopKey) { pxTopKey = key; pxRows(pxOpen ? all : all.slice(0, PX_SHORT)); }
  $('pxStart').textContent = T(s.running ? 'zatrzymaj' : 'testuj proxy');
  bothPaint();
  $('pxApply').disabled = !s.ok;
  $('pxSave').disabled = !s.ok;
}
function pxRows(list) {
  $('pxTop').textContent = '';
  for (const t of list) {
    const row = document.createElement('div');
    if (t.slow) { row.className = 'slow'; row.title = T('za wolne do pobierania'); }
    for (const v of [t.proxy, t.kind, t.speed ? fmtSpeed(t.speed) : T('działa')]) {
      const c = document.createElement('span');
      c.textContent = v;
      row.append(c);
    }
    $('pxTop').append(row);
  }
}

async function pxPoll() {
  if (!pxRunning) return;
  let s;
  try { s = await P.appCall('proxyState'); } catch (e) { return; }
  if (!pxRunning) return;
  pxPaint(s);
  if (s.running) return;
  pxRunning = false;
  if (s.error) { log('err', 'test proxy: ' + s.error); toast('Test proxy się nie udał', 'err'); return; }
  log(s.ok ? 'ok' : 'warn', `test proxy: działa ${s.ok} z ${s.done}${s.slow ? ` · za wolne: ${s.slow}` : ''}${s.base ? ` · bez proxy: ${fmtSpeed(s.base)}` : ''}`);
  if (s.apply) pxApplied(s.apply);
  else if (!s.ok) log('info', 'SmartProxy zostaje bez zmian');
}

async function pxStart() {
  if (pxRunning) { log('info', 'zatrzymuję test proxy…'); return P.appCall('proxyStop').catch(() => {}); }
  try {
    const r = await P.appCall('proxyStart', { link: $('pxLink').value, proxies: $('pxList').value, min_kbs: $('pxMin').value, auto: $('pxAuto').checked });
    if (!r.ok) { log('err', 'test proxy: ' + r.error); return toast(r.error, 'err'); }
    pxRunning = true;
    log('step', `test proxy: ${r.count}${r.lists ? ` · listy z internetu: ${r.lists}` : ''}${r.badLines ? ` · nieczytelne linie: ${r.badLines}` : ''}`);
    pxPoll();
  } catch (e) { log('err', 'test proxy: ' + (e.message || e)); }
}

async function proxyToFile(what, name) {
  try {
    const text = await P.appCall(what);
    if (!text) return toast('nie ma jeszcze żadnego działającego proxy', 'warn');
    const r = await P.appCall('saveText', { text: text + '\n', name });
    if (r) toast(r.ok ? `Zapisano: ${r.path}` : `Nie udało się zapisać: ${r.error}`, r.ok ? 'ok' : 'err');
  } catch (e) { log('err', 'zapis proxy: ' + (e.message || e)); }
}

// ---------------------------------------------------------------- tester stron: osobny link, wyniki i przyciski
let pgOpen = false, pgKey = '', pgLast = null, pgRunning = false, pgBusy = false;
function pgPaint(s) {
  pgLast = s;
  $('pgResult').hidden = !s.total;
  $('pgPhase').textContent = s.running ? T(s.phase) : '';
  $('pgFill').style.width = s.total ? ((s.done / s.total) * 100).toFixed(1) + '%' : '0';
  setStat('pgDone', `${s.done}/${s.total}`);
  setStat('pgOk', s.ok); setStat('pgAsk', s.ask); setStat('pgBad', s.bad);
  const all = s.top || [], key = JSON.stringify([all, pgOpen, LANG]);
  $('pgMore').hidden = all.length <= PX_SHORT;
  $('pgMore').textContent = pgOpen ? T('zwiń listę') : T(`pokaż wszystkie: ${all.length}`);
  $('pgMore').setAttribute('aria-expanded', String(pgOpen));
  $('pgTop').classList.toggle('open', pgOpen);
  if (key !== pgKey) {
    pgKey = key;
    $('pgTop').replaceChildren(...(pgOpen ? all : all.slice(0, PX_SHORT)).map((t) => {
      const row = mk('div', t.state);
      row.append(mk('span', '', t.proxy), mk('span', '', t.kind), mk('span', '', t.state === 'error' ? T('błąd') : (t.ms / 1000).toFixed(1) + ' s'));
      if (t.note) row.append(mk('small', '', T(t.note)));
      return row;
    }));
  }
  $('pgStart').textContent = T(s.running ? 'zatrzymaj' : 'testuj proxy');
  bothPaint();
  $('pgApply').disabled = $('pgSave').disabled = !(s.ok + s.ask);
}
function pgApplied(r) {
  if (!r) return;
  if (r.ok) { log('ok', `proxy do stron: wpisane działające proxy: ${r.added}`); toast('Działające proxy są już w „Stronach”', 'ok'); webPoll(); } else log('warn', 'proxy do stron: ' + r.error);
}
async function pgPoll() {
  if (!pgRunning || pgBusy) return;
  pgBusy = true;
  const s = await P.appCall('pageState').catch(() => null);
  pgBusy = false;
  if (!s || !pgRunning) return;
  pgPaint(s);
  if (s.running) return;
  pgRunning = false;
  if (s.error) { log('err', 'test stron: ' + s.error); toast('Test proxy się nie udał', 'err'); return; }
  log(s.ok + s.ask ? 'ok' : 'warn', `test stron: ładuje się przez ${s.ok} z ${s.done}${s.ask ? ` · pyta o bota: ${s.ask}` : ''}`);
  pgApplied(s.apply);
}
async function pgStart() {
  if (pgRunning) return P.appCall('pageStop').catch(() => {});
  try {
    const r = await P.appCall('pageStart', { page: $('pgPage').value, proxies: $('pxList').value, auto: $('pgAuto').checked });
    if (!r.ok) { log('err', 'test stron: ' + r.error); return toast(r.error, 'err'); }
    pgRunning = true;
    log('step', `test stron: ${r.count}${r.lists ? ` · listy z internetu: ${r.lists}` : ''}`);
    pgPoll();
  } catch (e) { log('err', 'test stron: ' + (e.message || e)); }
}
/** Jedna lista, dwa testy w tym samym czasie. Trwa choć jeden: przycisk zatrzymuje. */
const bothPaint = () => { $('bothStart').textContent = T((pxLast && pxLast.running) || (pgLast && pgLast.running) ? 'zatrzymaj' : 'testuj oba naraz'); };
async function bothStart() {
  if (pxRunning || pgRunning) return Promise.all([pxRunning && pxStart(), pgRunning && pgStart()]);
  if (!$('pxLink').value.trim()) { toast('Brakuje linku mega, więc sprawdzam tylko strony', 'warn'); return pgStart(); }
  return Promise.all([pxStart(), pgStart()]);
}
async function pgBoot(auto) {
  $('bothStart').addEventListener('click', bothStart);
  $('pgAuto').checked = auto;
  $('pgAuto').addEventListener('change', saveSettings);
  $('pgPage').addEventListener('input', saveProxySoon);
  $('pgStart').addEventListener('click', pgStart);
  $('pgApply').addEventListener('click', () => P.appCall('pageApply').then(pgApplied).catch(() => {}));
  $('pgSave').addEventListener('click', () => proxyToFile('pageLines', 'proxy_do_stron.txt'));
  $('pgMore').addEventListener('click', () => { pgOpen = !pgOpen; if (pgLast) pgPaint(pgLast); });
  $('pgStart').textContent = T('testuj proxy');
  bothPaint();
  try { const s = await P.appCall('pageState'); if (s && s.total && !pgRunning) pgPaint(s); } catch (e) { /* pusto */ }
  setInterval(pgPoll, 700);
}

async function pxBoot(auto) {
  $('pxAuto').checked = auto;
  $('pxAuto').addEventListener('change', saveSettings);
  $('pxList').addEventListener('input', pxCount);
  ['pxList', 'pxLink', 'pxMin'].forEach((id) => $(id).addEventListener('input', saveProxySoon));
  $('pxStart').addEventListener('click', pxStart);
  $('pxMore').addEventListener('click', () => { pxOpen = !pxOpen; if (pxLast) pxPaint(pxLast); });
  document.querySelectorAll('.unfold').forEach((b) => b.addEventListener('click', () => { $(b.dataset.for).style.height = ''; $(b.dataset.for).classList.toggle('tall'); paintUnfold(); }));
  paintUnfold();
  $('pxApply').addEventListener('click', pxApply);
  $('pxSave').addEventListener('click', () => proxyToFile('proxyLines', 'proxy_do_pobierania.txt'));
  $('pxFiles').addEventListener('click', async () => {
    try {
      const r = await P.appCall('proxyFiles');
      if (!r) return;
      $('pxList').value = r.text;
      pxCount();
      saveProxySoon();
      (r.errors || []).forEach((x) => log('warn', 'lista proxy: ' + x));
    } catch (e) { log('err', 'lista proxy: ' + (e.message || e)); }
  });
  try {
    const i = await P.appCall('proxyInfo');
    $('pxList').value = i.proxies || '';
    $('pxLink').value = i.link || '';
    $('pgPage').value = i.page || '';
    $('pxMin').value = i.min_kbs;
    pxCount();
  } catch (e) { log('warn', 'tester proxy: ' + (e.message || e)); }
  // wyniki sprzed zamknięcia programu
  try { const s = await P.appCall('proxyState'); if (s && !pxRunning && (s.ok || s.slow)) pxPaint(s); } catch (e) { /* pusto */ }
  setInterval(pxPoll, 700);
}

// ---------------------------------------------------------------- tryb pracy
// z bypass.city albo tylko gotowe linki (wtedy żadna strona nie jest otwierana)
const useBypass = () => $('modeBypass').checked;
function paintMode() {
  document.body.classList.toggle('mb-only', !useBypass());
  $('links').placeholder = T(useBypass() ? 'Wklej tutaj linki: mega, filmy (YouTube, CDA, VK, Vidara…), skracacze, pasty…' : 'Wklej tutaj linki do mega i filmów (YouTube, CDA, VK, Vidara…)');
}
function changeMode() {
  paintMode();
  saveSettings();
  log('info', useBypass() ? 'tryb: z bypass.city' : 'tryb: tylko gotowe linki');
  if (!useBypass()) return;
  const back = items.filter((i) => i.status === 'off');
  back.forEach((i) => set(i, 'wait', ''));
  if (back.length) run();
}

// ----------------------------------------------------------------- sterowanie
let again = 0; // ile linków z ostatniego dodania było już na liście
function enqueue(text, auto, hint, from) {
  let fresh = MB.parseInput(text);
  // ze schowka biorę tylko to, co znam: mega, skracacze i pasty
  if (auto) fresh = fresh.filter((u) => (useBypass() ? MB.kind(u) !== 'other' : MB.isMega(u) || MB.isVideo(u)));
  if (fresh.length && !destReady()) {
    if (auto) log('warn', 'link ze schowka pominięty: wpisz najpierw nazwę serii');
    return 0;
  }
  let added = 0;
  let fixed = 0;
  again = 0;
  const want = getDest();
  for (const src of fresh) {
    // ten sam film w innym formacie albo jakości to osobna pozycja
    // złapane samo (ze strony, ze schowka) nie wraca też wtedy, gdy jest już pobrane; ręcznie można pobrać jeszcze raz
    if (items.some((i) => MB.norm(i.src) === MB.norm(src) && (!FINISHED.includes(i.status) || (auto && i.status === 'got')) && (!isFilm(i) || sameFilm(i.dest, want)))) { again++; continue; }
    const broken = brokenFor({ url: src });
    if (broken) {
      if (isFilm(broken)) broken.dest = { ...broken.dest, fmt: want.fmt, quality: want.quality };
      if (!replace(broken, { url: src })) fixed++; // ten sam link jeszcze raz: naprawiam stary wiersz
      continue;
    }
    const it = addItem(src, null);
    if (auto) Object.assign(it, { caught: true, hint, from });
    added++;
  }
  if (added) log('info', `${auto ? 'ze schowka' : 'dodano'}: ${added} ${pl(added, 'link', 'linki', 'linków')}`);
  if (fixed) log('info', `ponawiam nieudane: ${fixed}`);
  if (again) log('info', `pominięte, bo już są na liście: ${again}`);
  summary();
  return added;
}

/** Linki z rozszerzenia do Zen. Ze skracaczami i resztą robię to samo, co z wklejonymi. */
async function takeBrowser() {
  let list = [];
  try { list = await P.appCall('browserTake'); } catch (e) { return; }
  let added = 0;
  for (const b of list) {
    const src = MB.plain(b.url);
    if (!b.stream && MB.kind(src) === 'other') { log('warn', `z przeglądarki: nie znam tej strony — ${short(src)}`); continue; }
    if (!b.stream && await knownLink(src, b.title, b.page)) continue; // już pobrany: pytam o nazwę jego folderu
    const path = (s) => (s ? s.url.split('?')[0] : '');
    const same = items.find((i) => !FINISHED.includes(i.status) && MB.norm(i.src) === MB.norm(src) && (MB.host(src) || path(i.stream) === path(b.stream)));
    if (same) { log('info', `z przeglądarki: ten link już jest na liście — ${short(src)}`); continue; }
    const broken = brokenFor(b);
    if (broken && !replace(broken, b)) { toast(`Naprawiam: ${label(broken)}`, 'ok'); continue; }
    const it = addItem(src, null);
    it.stream = b.stream || undefined;
    it.title = b.title || undefined;
    it.page = b.page || undefined;
    Object.assign(it, { caught: true, hint: b.title || undefined, from: b.page || undefined });
    paint(it);
    added++;
  }
  summary();
  if (!added) return;
  saveSoon();
  log('info', `z przeglądarki: ${added} ${pl(added, 'link', 'linki', 'linków')}`);
  toast(`Z przeglądarki: ${added} ${pl(added, 'link', 'linki', 'linków')}`, 'ok');
  run();
}

/** Playlisty z YouTube zamieniam na linki do filmów, reszta zostaje bez zmian i w tej samej kolejności. */
async function unfold(text) {
  const out = [];
  for (const u of MB.parseInput(text)) {
    if (!MB.isYtList(u)) { out.push(u); continue; }
    if (P.name !== 'app') { log('err', 'filmy pobiera tylko aplikacja'); continue; }
    log('step', 'czytam playlistę z YouTube…');
    let r;
    try { r = await P.appCall('ytList', { url: u }); } catch (e) { r = { ok: false, error: e.message || String(e) }; }
    if (r.ok) { out.push(...r.urls); log('info', `playlista: ${r.urls.length} ${pl(r.urls.length, 'film', 'filmy', 'filmów')}`); } else { log('err', r.error); toast(r.error, 'err'); }
  }
  return out.join('\n');
}

async function start() {
  const text = $('links').value;
  const any = MB.parseInput(text).length > 0;
  if (any && !destReady()) return;
  if (any) $('links').value = '';
  const added = enqueue(MB.parseInput(text).some(MB.isYtList) ? await unfold(text) : text, false);
  saveSettings();
  summary();
  if (added || items.some((i) => i.status === 'wait')) run();
}

// od którego odcinka liczyć, pamiętam osobno dla każdej nazwy
let startBySeries = {};
const startKey = () => cleanFolder($('animeName').value).toLowerCase();
function rememberStart() {
  const k = startKey();
  const v = startNum($('animeStart').value);
  if (!k) return;
  if (v) startBySeries[k] = v; else delete startBySeries[k];
}

// ------------------------------------------------ pamięć między uruchomieniami
// Pole z linkami, kolejka i ustawienia zapisują się same, chwilę po każdej zmianie, i jeszcze raz przy wyjściu.
let restored = false;   // dopóki nie wczytam starego stanu, niczego nie nadpisuję
let saveTimer = null;
let pxTimer = null;
const KEEP_FINISHED = 200;

function packQueue() {
  const extra = items.filter((i) => FINISHED.includes(i.status)).length - KEEP_FINISHED;
  let drop = Math.max(0, extra);
  const roots = [], forget = (i) => $('optForget').checked && FINISHED.includes(i.status) && i.status !== 'err'; // nieudane zostają, żeby dało się je ponowić
  const gone = new Set(items.filter(forget).flatMap((i) => [i.src, ...i.mega]).map(MB.norm)); // ślad po nich zostaje też w pamięci wspólnej pasty
  return items.filter((i) => !forget(i)).filter((i) => !(drop > 0 && FINISHED.includes(i.status) && drop--)).map((i) => {
    let root = roots.indexOf(i.root);
    const first = root < 0;
    if (first) root = roots.push(i.root) - 1;
    return { src: i.src, depth: i.depth, root, ...(first ? { visited: [...i.root.visited].filter((v) => !gone.has(v)) } : {}),
      status: i.status, msg: i.msg, mega: i.mega, other: i.other, dest: i.dest, cda: i.cda, jobs: i.jobs, stream: i.stream, title: i.title, page: i.page, name: i.name, caught: i.caught, named: i.named, folder: i.folder, hint: i.hint, from: i.from, places: i.places,
      num: i.num, next: i.next, addedAt: i.addedAt, failedAt: i.failedAt, retry: i.retry, tries: i.tries, fold: i.fold, only: i.only };
  });
}

/** Lista z poprzedniego razu. To, co było w połowie, wraca na początek drogi; gotowe zostaje gotowe. */
async function restoreQueue(list, wasRunning) {
  let jobs = null;
  if (P.name === 'app' && list.some((q) => q.status === 'cda')) {
    try {
      const c = await P.appCall('cdaState');
      jobs = new Set([...c.items.map((d) => d.id.replace(/^cda/, '')), ...c.finished.map((d) => d.id)]);
    } catch (e) { /* bez odpowiedzi zostawiam status bez zmian */ }
  }
  let live = new Set();
  try { live = new Set((await P.bridge('/downloads')).jobs.map((j) => j.id)); } catch (e) { /* pusto */ }
  const roots = [];
  for (const q of list) {
    if (!q || typeof q.src !== 'string' || !LABEL[q.status]) continue;
    if (q.dest && q.dest.seen && q.dest.start === undefined) q.dest.start = afterSeen(q.dest.seen);
    const root = roots[q.root] || (roots[q.root] = { visited: new Set(q.visited || []) });
    const it = { id: nextId++, src: q.src, depth: q.depth || 0, root, status: q.status, msg: q.msg || '', mega: q.mega || [],
      other: q.other || null, dest: q.dest || getDest(), cda: q.cda, jobs: q.jobs, stream: q.stream, title: q.title, page: q.page, name: q.name, caught: q.caught, named: q.named, folder: q.folder, hint: q.hint, from: q.from, places: Array.isArray(q.places) ? q.places : undefined, num: q.num, next: q.next, addedAt: q.addedAt, failedAt: q.failedAt,
      retry: q.retry, tries: q.tries, fold: q.fold === true || undefined, only: Array.isArray(q.only) ? q.only : undefined };
    if (['run', 'captcha', 'read'].includes(it.status) || (it.status === 'send' && !it.mega.length)) { it.status = 'wait'; it.msg = ''; }
    else if (it.status === 'send') { it.status = 'hold'; it.msg = ''; }
    else if (it.status === 'ok' && !(it.jobs || []).some((id) => live.has(id))) it.status = 'got'; // skończone, zanim program się zamknął
    else if (it.status === 'cda' && jobs && !jobs.has(it.cda)) {
      it.status = 'err';
      it.msg = 'aplikacja zamknęła się, zanim zapisałem wynik — sprawdź w folderze, czy film już jest';
      it.retry = '';
    }
    if (it.status === 'ask') { it.gaps = []; it.nextNum = 0; }
    items.push(it);
    paint(it);
  }
  // nieudane sprzed tej wersji: te, które teraz potrafię pobrać, naprawię sam
  for (const it of items.filter((i) => failed(i) && i.retry === undefined && !i.num)) {
    const h = MB.host(it.src);
    const series = it.dest && it.dest.series;
    if (series) {
      it.num = guessNum(it) || undefined;
      if (it.num) it.name = `${series} odc. ${it.num}`;
    }
    it.retry = h && h.via && (!series || it.num) ? 'zen' : '';
    it.tries = 0;
    if (it.retry) it.msg = `${h.name}: ${willRetry(it)}`;
    paint(it);
  }
  const left = items.filter((i) => !FINISHED.includes(i.status));
  if (items.length) log('info', `z ostatniego razu: ${items.length} ${pl(items.length, 'link', 'linki', 'linków')} · niedokończone: ${left.length}`);
  return wasRunning && P.name === 'app' && left.some((i) => i.status === 'wait');
}

function saveSoon() {
  if (!restored || saveTimer) return;
  saveTimer = setTimeout(saveSettings, 400);
}

const proxyFields = () => ({ link: $('pxLink').value, page: $('pgPage').value, proxies: $('pxList').value, min_kbs: $('pxMin').value });
function saveProxySoon() {
  clearTimeout(pxTimer);
  pxTimer = setTimeout(() => { pxTimer = null; P.appCall('proxySave', proxyFields()).catch(() => {}); }, 800);
}

/** Wołane przez aplikację tuż przed zamknięciem. */
// eslint-disable-next-line no-unused-vars
function exitState() {
  return restored ? JSON.stringify({ settings: panelState(), proxy: pxTimer ? proxyFields() : null }) : '';
}

function panelState() {
  return {
    folder: $('folder').value.trim(), cdaFolder: $('cdaFolder').value.trim(), 
    clip: $('optClip').checked, autostart: $('optAuto').checked, tray: $('optTray').checked, sort: sortPicked(), askName: $('optAskName').checked, pick: $('optPick').checked, parallel, films: $('filmsMax').value, forget: $('optForget').checked, delMode: $('delPick').checked ? 'pick' : 'all', delExt: delExt.join(','), filmFormat: filmSet.fmt, filmQuality: filmSet.video, filmRate: filmSet.audio, thumbs: $('optThumbs').checked,
    bypass: useBypass(), proxyAuto: $('pxAuto').checked, pageAuto: $('pgAuto').checked, smartproxy: $('optSmart').checked, update: $('optUpdate').checked, anim: $('optAnim').checked, theme, deco, lang: langPref, anime: animeOn(), animeName: $('animeName').value.trim(), animeStart: startBySeries, animeSeen: {},
    ...sitesState(),
    links: $('links').value, queue: packQueue(), queueRun: running && !stopReq,
  };
}

function saveSettings() {
  clearTimeout(saveTimer);
  saveTimer = null;
  if (restored) P.settingsSet(panelState());
}

// ------------------------------------------------------------------- menu i język
const REPO = 'https://github.com/Yasaiek/MegaBypass';
/** Obsługiwane strony: nazwa, uwaga, czy potrzebne jest rozszerzenie. */
const SITES = [['Mega', 'pliki i całe foldery'], ['YouTube', 'filmy, shorts i playlisty'], ['CDA', 'bez Premium i DRM'], ['VK', 'filmy publiczne'], ['Vidara', ''], ['Streamcash', ''], ['Yourupload', ''], ['Mp4upload', ''],
  ['Vidmoly', ''], ['Dtube', ''], ['Strony 18+', ''], ['Lulustream', 'wymaga włączonej przeglądarki z rozszerzeniem', 1], ['Byse (Filemoon)', 'puść film i wyślij go rozszerzeniem', 1], ['Dood', 'puść film i wyślij go rozszerzeniem', 1]];
function paintSites() {
  $('sites').textContent = '';
  for (const [name, note, ext] of SITES) {
    const d = document.createElement('div');
    const b = document.createElement('b');
    const s = document.createElement('small');
    d.className = ext ? 'ext' : '';
    b.textContent = T(name);
    s.textContent = T(note || 'wystarczy link');
    d.append(b, s);
    $('sites').append(d);
  }
}
function showTab(name) {
  for (const b of document.querySelectorAll('.nav')) b.classList.toggle('on', b.dataset.tab === name);
  for (const s of document.querySelectorAll('.tab')) s.classList.toggle('on', s.id === 'tab-' + name);
  document.querySelector('main').scrollTop = 0;
  if (restored) { sitesPaint(); paintGot(); }
}

let langPref = 'auto';
async function chooseLang(code, quiet) {
  langPref = code;
  let r = { code: 'pl', dict: {} };
  try { r = await P.appCall('lang', { code }); } catch (e) { /* zostaje polski */ }
  setLang(r.code, r.dict); paintSorts();
  $('langFlag').src = `flagi/${LANG}.svg`;
  $('langName').textContent = LANGS[LANG];
  $('langBtn').title = LANGS[LANG];
  paintThemes($('themes'), saveSettings);
  paintSites();
  paintFilm();
  if (updLast) paintUpdate(updLast);
  if (extLast) paintExt(JSON.parse(extLast), true);
  refreshList(document.querySelector('[data-refresh]'));
  $('dlPause').textContent = T(dlPaused ? 'wznów' : 'pauza');
  $('dlReset').textContent = T('reset wszystkiego');
  $('pxStart').textContent = T(pxRunning ? 'zatrzymaj' : 'testuj proxy');
  for (const it of items) paint(it);
  if (restored) sitesPaint();
  paintMode();
  paintDest();
  paintFolder();
  summary();
  setPill('on', 'gotowy');
  if (!quiet) { pxSmart(); saveSettings(); }
}
function langMenu(open) {
  const box = $('langList');
  box.hidden = !open;
  $('langBtn').setAttribute('aria-expanded', String(!!open));
  if (!open) return;
  box.textContent = '';
  for (const c of ['auto', ...Object.keys(LANGS)]) {
    const b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('role', 'option');
    b.className = c === langPref ? 'on' : '';
    if (c !== 'auto') { const i = document.createElement('img'); i.src = `flagi/${c}.svg`; i.alt = ''; b.append(i); }
    b.append(c === 'auto' ? T('Jak w Windows') : LANGS[c]);
    b.addEventListener('click', () => chooseLang(c));
    box.append(b);
  }
}

async function boot() {
  try {
    P = await MB.platformReady;
  } catch (e) {
    setPill('off', e.message);
    return;
  }
  boardBoot();
  P.attention = () => P.appCall('attention', {});

  const s = await P.settingsGet({ folder: '', cdaFolder: '', anime: false, animeName: '', animeStart: {}, animeSeen: {}, total: 0, clip: false, autostart: false, tray: true, sort: true, askName: false, pick: false, parallel: 'auto', films: '2', forget: false, thumbs: true, bypass: true, proxyAuto: true, pageAuto: true, links: '', queue: [], queueRun: false, sites: null, webOk: false, theme: 'megabypass', lang: 'auto', anim: true, smartproxy: false, delMode: 'all', delExt: 'txt,url,lnk,html,nfo', filmFormat: 'mp4', filmQuality: 'best', filmRate: 'best' });
  applyTheme(s.theme);
  await chooseLang(s.lang || 'auto', true);
  $('folder').value = s.folder || '';
  $('cdaFolder').value = s.cdaFolder || '';
  $('animeName').value = s.animeName || '';
  startBySeries = {};
  for (const [k, v] of Object.entries(s.animeSeen || {})) if (afterSeen(v)) startBySeries[k] = afterSeen(v);
  Object.assign(startBySeries, s.animeStart || {});
  $('animeStart').value = startBySeries[startKey()] || '';
  $('animeBtn').setAttribute('aria-pressed', String(!!s.anime));
  $('optClip').checked = !!s.clip; $('optAuto').checked = !!s.autostart; $('optTray').checked = s.tray !== false;
  for (const k in SORTS) $(SORTS[k]).checked = s.sort === true || (typeof s.sort === 'string' && s.sort.split(',').includes(k)); $('optThumbs').checked = s.thumbs !== false; $('optAskName').checked = !!s.askName; $('optPick').checked = !!s.pick; gotBoot(s);
  Object.assign(filmSet, { fmt: [...FILM_VIDEO, ...FILM_AUDIO].includes(s.filmFormat) ? s.filmFormat : 'mp4', video: s.filmQuality || 'best', audio: s.filmRate || 'best' });
  paintFilm();
  $('filmFormat').addEventListener('change', () => { filmSet.fmt = $('filmFormat').value; paintFilm(); saveSettings(); });
  $('filmQuality').addEventListener('change', () => { filmSet[isAudio(filmSet.fmt) ? 'audio' : 'video'] = $('filmQuality').value; paintFilm(); saveSettings(); });
  $(s.delMode === 'pick' ? 'delPick' : 'delAll').checked = true;
  delExt = extList(s.delExt);
  $('delOwn').value = delExt.filter((x) => !DEL_READY.includes(x)).join(', ');
  paintClean();
  for (const id of ['optFolders', 'optSplit', 'optRename']) $(id).addEventListener('change', paintSorts);
  for (const id of ['optClean', 'delAll', 'delPick']) $(id).addEventListener('change', () => { paintClean(); saveSettings(); });
  $('delOwn').addEventListener('input', () => { delExt = [...new Set([...delExt.filter((x) => DEL_READY.includes(x)), ...extList($('delOwn').value)])]; paintClean(); saveSettings(); });
  $(s.bypass === false ? 'modeMega' : 'modeBypass').checked = true;
  paintMode();
  paceBoot(s);
  paintDest();
  $('optSmart').checked = !!s.smartproxy;
  $('optAnim').checked = s.anim !== false;
  $('optDeco').checked = deco = s.deco !== false;
  paintDeco();
  $('optUpdate').checked = s.update !== false;
  document.body.classList.toggle('calm', s.anim === false);
  await ping();
  total = Number(s.total) || 0;
  $('links').value = s.links || '';
  const goOn = await restoreQueue(Array.isArray(s.queue) ? s.queue : [], !!s.queueRun);

  $('animeName').addEventListener('input', () => { $('animeStart').value = startBySeries[startKey()] || ''; });
  $('animeStart').addEventListener('input', () => { const v = $('animeStart').value.replace(/\D/g, ''); if (v !== $('animeStart').value) $('animeStart').value = v; rememberStart(); });
  ['folder', 'cdaFolder', 'animeName', 'animeStart'].forEach((id) => $(id).addEventListener('input', () => { paintDest(); saveSoon(); }));
  $('animeBtn').addEventListener('click', () => {
    $('animeBtn').setAttribute('aria-pressed', String(!animeOn()));
    paintDest();
    saveSettings();
    if (animeOn()) { $('animeName').focus(); $('animeName').select(); }
  });
  ['folder', 'cdaFolder', 'animeName', 'animeStart', 'optClip', 'optAuto', 'optTray', ...Object.values(SORTS), 'optThumbs'].forEach((id) => $(id).addEventListener('change', saveSettings));
  ['modeBypass', 'modeMega'].forEach((id) => $(id).addEventListener('change', changeMode));
  $('proxyBtn').addEventListener('click', async () => {
    try {
      const r = await P.appCall('proxyTester', {});
      if (r && r.ok) log('info', 'otwieram tester proxy');
      else { log('err', (r && r.error) || 'tester proxy: nie udało się'); toast('Nie mogę otworzyć testera proxy', 'err'); }
    } catch (e) { log('err', 'tester proxy: ' + (e.message || e)); }
  });
  $('start').addEventListener('click', start);
  $('links').addEventListener('input', summary);
  $('links').addEventListener('keydown', typeLinks);
  $('links').addEventListener('paste', (e) => { pasteLinks(e); $('links').classList.remove('drop'); void $('links').offsetWidth; $('links').classList.add('drop'); setTimeout(summary, 0); });
  $('links').addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); start(); }
  });
  $('stop').addEventListener('click', async () => { stopReq = true; log('info', 'zatrzymuję…'); try { await P.abort(); } catch (e) {} });
  $('clear').addEventListener('click', () => {
    for (let i = items.length - 1; i >= 0; i--) {
      if (!FINISHED.includes(items[i].status)) continue;
      const li = rows.get(items[i].id);
      rows.delete(items[i].id);
      items.splice(i, 1);
      if (li) { li.classList.add('gone'); setTimeout(() => li.remove(), 300); }
    }
    summary();
  });
  $('optDeco').addEventListener('change', () => { deco = $('optDeco').checked; paintDeco(); saveSettings(); });
  $('optAnim').addEventListener('change', () => { document.body.classList.toggle('calm', !$('optAnim').checked); saveSettings(); });
  $('optSmart').addEventListener('change', async () => {
    await P.settingsSet(panelState());
    log('warn', $('optSmart').checked ? 'SmartProxy włączone — na własne ryzyko' : 'SmartProxy wyłączone');
    pxSmart();
  });
  for (const b of document.querySelectorAll('.nav')) b.addEventListener('click', () => showTab(b.dataset.tab));
  for (const b of document.querySelectorAll('[data-open]')) b.addEventListener('click', () => P.openExternal(b.dataset.open));
  for (const b of document.querySelectorAll('[data-repo]')) b.addEventListener('click', () => P.openExternal(REPO + b.dataset.repo));
  $('extBtn').addEventListener('click', () => P.appCall('extensions', {}));
  $('optUpdate').addEventListener('change', saveSettings);
  $('updNews').addEventListener('click', () => showNews(''));
  $('extState').addEventListener('click', () => { showTab('about'); $('cardExt').scrollIntoView({ block: 'start' }); });
  refreshList(document.querySelector('[data-refresh]'));
  $('updCheck').addEventListener('click', async () => { try { onUpdate(await P.appCall('update', { do: 'check' })); } catch (e) { log('err', 'aktualizacja: ' + (e.message || e)); } });
  $('updBtn').addEventListener('click', showUpd);
  $('updNow').addEventListener('click', askUpdate);
  P.appCall('update', {}).then(onUpdate).catch(() => {});
  if (s.updatedFrom) { log('ok', `Zaktualizowano do wersji ${s.version}`); if (!s.hiddenStart) toast(`Zaktualizowano do wersji ${s.version}`, 'ok'); showNews(s.updatedFrom); }
  $('langBtn').addEventListener('click', (e) => { e.stopPropagation(); langMenu($('langList').hidden); });
  document.addEventListener('click', () => langMenu(false));
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') langMenu(false); });
  $('dlPause').addEventListener('click', async () => {
    const resume = dlPaused;
    try {
      if (P.name === 'app') await P.appCall('cdaPause', { on: !resume });
      await P.bridge('/control?do=' + (resume ? 'resume' : 'pause'));
      log('info', resume ? 'wznawiam pobieranie' : 'pauza pobierania');
      dlPaused = !resume; // od razu, bez czekania na następne odświeżenie
      $('dlPause').textContent = T(dlPaused ? 'wznów' : 'pauza');
    } catch (e) { toast(e.message || String(e), 'warn'); }
    setTimeout(pollDownloads, 600);
  });
  $('optThumbs').addEventListener('change', () => {
    if (!$('optThumbs').checked) for (const k of [...thumbTiles.keys()]) dropThumb(k, true);
  });
  $('paneBtn').addEventListener('click', () => { P.appCall('browser', { toggle: true }).catch(() => {}); });
  // pełny reset: dwa kliknięcia, żeby nie poszło przypadkiem
  let resetArmed = 0;
  $('dlReset').addEventListener('click', async () => {
    const btn = $('dlReset');
    if (Date.now() > resetArmed) {
      resetArmed = Date.now() + 5000;
      btn.classList.add('armed');
      btn.textContent = T('na pewno? kliknij jeszcze raz');
      setTimeout(() => { if (Date.now() >= resetArmed) { btn.classList.remove('armed'); btn.textContent = T('reset wszystkiego'); } }, 5100);
      return;
    }
    resetArmed = 0;
    btn.classList.remove('armed');
    btn.textContent = T('reset wszystkiego');
    stopReq = true;
    try { await P.abort(); } catch (e) {}
    for (const it of items.splice(0)) { const li = rows.get(it.id); if (li) li.remove(); }
    rows.clear();
    if (P.name === 'app') { try { await P.appCall('cdaReset'); } catch (e) { log('err', 'reset filmów: ' + (e.message || e)); } }
    jobSeen.clear();
    errSeen.clear();
    skipSeen = null;
    quietUntil = Date.now() + 15000;
    for (const k of [...thumbTiles.keys()]) dropThumb(k, true);
    summary();
    try {
      const r = await P.bridge('/reset');
      if (r && r.ok) { log('ok', 'reset: kolejka i pobierania wyczyszczone'); toast('Wszystko wyczyszczone', 'ok'); }
      else log('err', 'reset: ' + (r && r.error || 'nie udało się'));
    } catch (e) { log('err', 'reset: ' + (e.message || e)); }
    setTimeout(pollDownloads, 1500);
  });

  // ręczne sortowanie folderu z rzeczami pobranymi wcześniej
  let manualDir = null, manualDel = ''; // formaty z chwili podsumowania: sortuję dokładnie to, co było pokazane
  const manualHide = () => { manualDir = null; $('manualBar').hidden = true; };
  $('manualBtn').addEventListener('click', async () => {
    let dir = null;
    try { dir = await P.pickFolder($('folder').value.trim() || defaultPath || ''); } catch (e) { return toast(e.message || String(e), 'warn'); }
    if (!dir) return;
    let scan;
    manualDel = $('optClean').checked ? delPicked() : '';
    try { scan = await P.bridge('/sortscan?dir=' + encodeURIComponent(dir) + '&del=' + encodeURIComponent(manualDel)); } catch (e) { return toast(e.message || String(e), 'warn'); }
    if (!scan || !scan.ok) {
      const why = (scan && scan.error) || 'nie udało się';
      log('warn', 'sortowanie ręczne: ' + why);
      return toast(why, 'warn');
    }
    if (!scan.links && !scan.renamed) {
      log('info', 'sortowanie ręczne: w tym folderze nie ma nic do posortowania');
      return toast('Nie ma tu nic do posortowania', 'warn');
    }
    manualDir = dir;
    const t = $('manualText');
    t.textContent = '';
    const line = (txt) => { const d = document.createElement('div'); d.textContent = T(txt); t.append(d); };
    line(dir);
    line(`${scan.links} ${pl(scan.links, 'paczka', 'paczki', 'paczek')} → foldery z numerami · ${scan.photos} ${pl(scan.photos, 'zdjęcie', 'zdjęcia', 'zdjęć')} · ${scan.videos} ${pl(scan.videos, 'film', 'filmy', 'filmów')}`);
    if (scan.renamed) line(`${scan.renamed} ${pl(scan.renamed, 'plik', 'pliki', 'plików')} w folderach z numerami dostanie nazwy 1, 2, 3…`);
    const warn = document.createElement('b');
    warn.textContent = manualDel ? T(`Do usunięcia na stałe: pliki ${manualDel.replace(/,/g, ', ')} (${scan.other}) oraz stare podfoldery.`) : T(`Do usunięcia na stałe: ${scan.other} ${pl(scan.other, 'plik', 'pliki', 'plików')} (txt, plansze png i inne) oraz stare podfoldery.`);
    t.append(warn);
    if (scan.skipped) line(`Pominięte bez zmian: ${scan.skipped} (bez zdjęć i filmów albo wyglądają na program / grę).`);
    $('manualBar').hidden = false;
    $('manualBar').scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  });
  $('manualNo').addEventListener('click', manualHide);
  $('manualGo').addEventListener('click', async () => {
    const dir = manualDir;
    if (!dir) return;
    $('manualGo').disabled = true;
    log('step', 'sortuję wskazany folder…');
    try {
      const r = await P.bridge('/sortrun?dir=' + encodeURIComponent(dir) + '&del=' + encodeURIComponent(manualDel));
      if (r && r.ok) {
        log('ok', `posortowane · ${counts(r)} · usunięte pliki: ${r.other}`);
        toast('Folder posortowany', 'ok');
        fx.at($('cardManual'));
      } else {
        log('err', 'sortowanie ręczne: ' + ((r && r.error) || 'nie udało się'));
        toast('Sortowanie się nie udało', 'err');
      }
    } catch (e) {
      log('err', 'sortowanie ręczne: ' + (e.message || e));
    }
    $('manualGo').disabled = false;
    manualHide();
  });
  $('logClear').addEventListener('click', () => { $('log').textContent = ''; });
  $('pick').addEventListener('click', async () => {
    const btn = $('pick');
    btn.disabled = true;
    try {
      const p = await P.pickFolder($('folder').value.trim() || defaultPath || '');
      if (p) { $('folder').value = p; paintDest(); saveSettings(); log('info', `folder na mega: ${p}`); }
    } catch (e) { toast(e.message || String(e), 'warn'); }
    btn.disabled = false;
  });

  $('cdaPick').addEventListener('click', async () => {
    try {
      const p = await P.pickFolder($('cdaFolder').value.trim() || $('folder').value.trim());
      if (p) { $('cdaFolder').value = p; paintDest(); saveSettings(); log('info', `folder na filmy ze stron: ${p}`); }
    } catch (e) { log('err', 'wybór folderu: ' + (e.message || e)); }
  });

  // zdarzenia z aplikacji: linki ze schowka, komunikaty
  P.subscribe(async (ev) => {
    if (ev.kind === 'browser') { if (restored) takeBrowser(); } else if (ev.kind === 'incoming' && ev.data && ev.data.text) {
      if (await knownLink(ev.data.text.trim(), '', '', true)) return; // skopiowany ze strony otwartej z listy pobranych
      if (enqueue(ev.data.text, true)) { toast('Złapałem link ze schowka', 'ok'); run(); }
    } else if (ev.kind === 'update') onUpdate(ev.data); else if (ev.kind === 'recap') onRecap(ev.data); else if (ev.kind === 'log' && ev.data) log(ev.data.type || 'info', ev.data.text || '');
  });

  log('info', 'MegaBypass gotowy');
  summary();
  if (P.name === 'app') { await pxBoot(s.proxyAuto !== false); await pgBoot(s.pageAuto !== false); await sitesBoot(s); }
  restored = true;
  for (const i of items.filter((x) => x.status === 'ask')) await goOnAsk(i); // pytania z ostatniego razu, na świeżo
  offerName();
  if (P.name === 'app') takeBrowser(); // przyszły, zanim panel wstał
  if (goOn) run();
  pxSmart();
  recapDo('').then(onRecap); // skończyło się, gdy nikt nie patrzył
  setInterval(ping, 15000);
  pollDownloads();
  setInterval(pollDownloads, 1000);
}

boot();
