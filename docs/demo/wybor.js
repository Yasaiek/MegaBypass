// MegaBypass by Yasaiek – okno wyboru: co jest w folderze mega i co z tego pobrać.

const isFolder = (u) => /\/folder\/|#F!/i.test(u);
/** Jest z czego wybierać: folder albo kilka linków naraz. */
const canPick = (it) => P.name === 'app' && !it.dest.anime && (it.mega.length > 1 || it.mega.some(isFolder));
const playTime = (s) => { const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, two = (n) => String(n).padStart(2, '0'); return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`; };
const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
/** Kolejność plików; przy długości najpierw filmy, które ją mają. */
const ORDERS = {
  name: ['Nazwa', (a, b) => byName.compare(a.dir, b.dir) || byName.compare(a.name, b.name)],
  long: ['Najdłuższe', (a, b) => b.secs - a.secs], short: ['Najkrótsze', (a, b) => (a.secs || 1e9) - (b.secs || 1e9)],
  big: ['Największe', (a, b) => b.size - a.size], small: ['Najmniejsze', (a, b) => a.size - b.size],
  new: ['Najnowsze', (a, b) => b.ts - a.ts], old: ['Najstarsze', (a, b) => (a.ts || 1e12) - (b.ts || 1e12)],
};
const PICK_ICON = { all: 'M4 5h7v6H4zM13 5h7v6h-7zM4 13h7v6H4zM13 13h7v6h-7z', video: 'M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM10.5 10.5v5l4-2.5z', photo: 'M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM7 17l3.5-4 2.5 2.5 2-2 2.5 3.5', '': 'M7 3h7l5 5v13H7zM14 3v5h5' };
/** Wielkość kafelków w pikselach i to, czy okno zajmuje cały program: raz ustawione, zostaje. */
const TILE = { min: 84, max: 320, base: 150 };
const remember = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch (e) {} return null; };
/** Przycisk w nagłówku: okno na cały program i z powrotem. */
function growButton(box) {
  const b = mk('button', 'pfull');
  let full = remember('mb-pfull') === '1';
  const paint = () => { const t = T(full ? 'Zmniejsz okno' : 'Powiększ okno'); box.classList.toggle('full', full); b.title = t; b.setAttribute('aria-label', t); b.setAttribute('aria-pressed', String(full)); b.replaceChildren(icon(full ? 'M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5' : 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5')); };
  b.type = 'button';
  b.onclick = () => { full = !full; remember('mb-pfull', full ? '1' : '0'); paint(); };
  box.querySelector('header').append(b);
  paint();
}
const STEP = 240; // tyle kafelków dokładam naraz, żeby wielki folder nie zatkał okna

/** Siatka plików do zaznaczania. changed: po każdej zmianie wyboru, ready(nazwa folderu): lista gotowa. */
function pickGrid(it, changed, ready) {
  const root = mk('div', 'pick'), bar = mk('div', 'pbar'), tabs = mk('div', 'ptabs'), grid = mk('div', 'pgrid'), note = mk('p', 'wait', T('Wczytuję listę plików…'));
  const dirs = mk('select'), order = mk('select'), marks = mk('div', 'pmarks'), zoom = mk('label', 'pzoom'), slide = mk('input');
  let files = [], view = [], shown = 0, kind = 'all', last = null, dead = false, pending = [], busy = 0, timer = 0;
  note.setAttribute('role', 'status');
  root.append(note);
  slide.type = 'range'; slide.min = TILE.min; slide.max = TILE.max; slide.step = 2; slide.setAttribute('aria-label', T('Wielkość miniatur')); zoom.title = T('Wielkość miniatur');
  slide.value = Number(remember('mb-tile')) || TILE.base;
  const size = () => { grid.style.setProperty('--tile', slide.value + 'px'); grid.classList.toggle('tiny', slide.value < 118); };
  slide.oninput = size;
  slide.onchange = () => remember('mb-tile', slide.value);
  zoom.append(icon('M4 4h4v4H4zM10 4h4v4h-4zM16 4h4v4h-4zM4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4zM4 16h4v4H4zM10 16h4v4h-4zM16 16h4v4h-4z'), slide, icon('M4 4h16v16H4z'));
  size();

  // miniatury: tylko tych plików, które widać
  const load = () => {
    timer = 0;
    while (!dead && pending.length && busy < 3) {
      const link = pending[0].link, part = pending.filter((f) => f.link === link).slice(0, 48);
      pending = pending.filter((f) => !part.includes(f));
      busy++;
      P.bridge('/peekpics', { method: 'POST', body: [link, ...part.map((f) => f.n)].join('\n') }).then((r) => {
        for (const f of part) if (r && r[f.n] && !dead) { const img = mk('img'); img.alt = ''; img.decoding = 'async'; img.src = r[f.n]; f.el.firstChild.prepend(img); f.el.classList.add('has'); }
      }).catch(() => {}).finally(() => { busy--; load(); });
    }
  };
  const seen = new IntersectionObserver((list) => {
    for (const e of list) {
      if (!e.isIntersecting) continue;
      if (e.target === more) { grow(); continue; }
      const f = e.target.file;
      seen.unobserve(e.target);
      if (f.pic && !f.asked) { f.asked = true; pending.push(f); }
    }
    if (!timer) timer = setTimeout(load, 60);
  }, { root: grid, rootMargin: '500px' });
  const more = mk('i', 'pmore');

  const mark = (f, on) => { f.on = on; if (f.el) f.el.setAttribute('aria-checked', String(on)); };
  const flip = (f, shift) => {
    const on = !f.on, a = view.indexOf(last), b = view.indexOf(f);
    if (shift && a >= 0) for (let i = Math.min(a, b); i <= Math.max(a, b); i++) mark(view[i], on); else mark(f, on);
    last = f;
    changed();
  };
  const tile = (f) => {
    if (f.el) return f.el;
    const el = mk('div', 'ptile'), pic = mk('div', 'ppic'), info = mk('span', 'pinfo');
    el.file = f; f.el = el;
    el.tabIndex = 0; el.setAttribute('role', 'checkbox'); el.setAttribute('aria-checked', String(f.on)); el.setAttribute('aria-label', f.name);
    el.title = (f.dir ? f.dir + '/' : '') + f.name + (f.w ? `\n${f.w} × ${f.h}` : '');
    if (f.secs) info.append(mk('b', '', playTime(f.secs)));
    info.append(mk('span', '', fmtSize(f.size) || '0 B'));
    const box = mk('i', 'pcheck'); box.append(icon('m5 12.5 4.5 4.5L19 7.5'));
    const none = mk('span', 'pnone'); none.append(icon(f.kind === 'video' ? 'M8 5v14l11-7z' : f.kind === 'photo' ? 'M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5' : PICK_ICON[''])); if (!f.kind) none.append(mk('small', '', (f.name.match(/\.([a-z0-9]{1,6})$/i) || ['', ''])[1].toUpperCase()));
    pic.append(none, info, box);
    el.append(pic, mk('span', 'pname', f.name));
    el.addEventListener('click', (e) => flip(f, e.shiftKey));
    el.addEventListener('mousedown', (e) => { if (e.shiftKey) e.preventDefault(); }); // Shift nie zaznacza tekstu
    el.addEventListener('keydown', (e) => { if (e.key === ' ') { e.preventDefault(); flip(f, e.shiftKey); } });
    return el;
  };
  function grow() {
    const part = view.slice(shown, shown + STEP).map(tile);
    if (!part.length) return more.remove();
    shown += part.length;
    more.remove();
    grid.append(...part, more);
    for (const el of part) if (!el.file.asked) seen.observe(el);
    seen.unobserve(more); seen.observe(more);
  }
  const paint = () => {
    view = files.filter((f) => (kind === 'all' || f.kind === kind) && (!dirs.value || f.dir === dirs.value.slice(1))).sort((a, b) => ORDERS[order.value][1](a, b) || a.i - b.i);
    shown = 0; last = null;
    grid.replaceChildren();
    grid.scrollTop = 0;
    grow();
    for (const b of tabs.children) b.setAttribute('aria-pressed', String(b.dataset.k === kind));
  };
  const each = (f) => { for (const x of view) mark(x, f(x)); changed(); };

  (async () => {
    const got = await Promise.all(it.mega.map((link) => P.bridge('/peek', { method: 'POST', body: link }).catch((e) => ({ ok: false, error: e.message }))));
    if (dead) return;
    const bad = got.find((r) => !r || !r.ok || !r.files.length);
    if (bad !== undefined || !got.length) {
      note.textContent = [T('Nie udało się pokazać listy plików. Po kliknięciu „Pobierz” pobiorę wszystko z linku.'), bad && bad.error ? T(bad.error) : ''].filter(Boolean).join(' ');
      return;
    }
    // to, co i tak byłoby usunięte po pobraniu, od razu jest odznaczone
    const sorts = it.dest.sort === true ? Object.keys(SORTS) : String(it.dest.sort || '').split(','), del = String(it.dest.del || '').toLowerCase().split(/[\s,;.*]+/).filter(Boolean);
    const extra = (f) => sorts.includes('clean') && (del.length ? del.includes((f.name.match(/\.([^.]+)$/) || ['', ''])[1].toLowerCase()) : !f.kind);
    got.forEach((r, n) => r.files.forEach((f) => files.push({ ...f, link: it.mega[n], i: files.length, on: true })));
    for (const f of files) f.on = f.was = !extra(f);
    if (!files.some((f) => f.on)) for (const f of files) f.on = f.was = true;
    const count = (k) => files.filter((f) => f.kind === k).length, kinds = [['video', 'Filmy'], ['photo', 'Zdjęcia'], ['', 'Inne pliki']].filter(([k]) => count(k));
    for (const [k, name] of [['all', 'Wszystko'], ...(kinds.length > 1 ? kinds : [])]) {
      const b = mk('button', '', T(name));
      b.type = 'button'; b.dataset.k = k;
      b.prepend(icon(PICK_ICON[k])); b.append(mk('small', '', num(k === 'all' ? files.length : count(k))));
      b.onclick = () => { kind = k; paint(); };
      tabs.append(b);
    }
    const all = [...new Set(files.map((f) => f.dir))].sort(byName.compare), opt = (v, t) => { const o = mk('option', '', t); o.value = v; return o; };
    dirs.append(opt('', T('Wszystkie foldery')), ...all.map((d) => opt('/' + d, d || '/'))); dirs.hidden = all.length < 2; dirs.setAttribute('aria-label', T('Folder')); dirs.onchange = paint;
    order.append(...Object.entries(ORDERS).filter(([k]) => !['long', 'short'].includes(k) || files.some((f) => f.secs)).map(([k, v]) => opt(k, T(v[0])))); order.setAttribute('aria-label', T('Kolejność'));
    let was = '';
    try { was = localStorage.getItem('mb-order'); } catch (e) {}
    order.value = [...order.options].some((o) => o.value === was) ? was : 'name';
    order.onchange = () => { try { localStorage.setItem('mb-order', order.value); } catch (e) {} paint(); };
    for (const [name, f] of [['Zaznacz wszystko', () => true], ['Odznacz wszystko', () => false], ['Odwróć', (x) => !x.on]]) { const b = mk('button', 'mini', T(name)); b.type = 'button'; b.onclick = () => each(f); marks.append(b); }
    bar.append(tabs, zoom, dirs, order, marks);
    root.replaceChildren(bar, grid);
    paint();
    ready(got.length === 1 ? got[0].name : '');
    changed();
  })();

  return {
    root,
    end: () => { dead = true; seen.disconnect(); },
    /** null, dopóki listy nie ma: wtedy pobiera się wszystko. */
    sum: () => { if (!files.length) return null; const on = files.filter((f) => f.on); return { n: on.length, all: files.length, bytes: on.reduce((s, f) => s + f.size, 0) }; },
    /** Zapisuje wybór przy linku. */
    keep: () => {
      if (!files.length || files.every((f) => f.on === f.was)) return; // nic nie zmienione: wszystko idzie po staremu
      it.mega = it.mega.filter((l) => files.some((f) => f.link === l && f.on));
      it.only = files.filter((f) => f.on).map((f) => f.n);
    },
  };
}
