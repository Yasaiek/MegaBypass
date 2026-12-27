// MegaBypass by Yasaiek – zakładka „Pobrane”: lista pobranych linków, otwieranie ich jeszcze raz i zmiana nazwy folderu.
// To te same wiersze co w kolejce (items w panel.js), tylko zakończone. Przy każdym linku mega pamiętam jego folder (places).

const pathKey = (p) => String(p || '').replace(/[\\/]+$/, '').toLowerCase();
const lastDir = (p) => String(p).split('\\').pop();
const isNumber = (p) => /^\d{1,9}$/.test(lastDir(p));

/** Foldery wiersza, po jednym na link mega. W listach sprzed tej wersji numer folderu jest tylko w opisie. */
function placesOf(it) {
  if (it.places) return it.places;
  const m = /^→ ([a-z]:\\.*?\\\d{1,9})(?: · |$)/i.exec(it.msg || '');
  return m && it.mega.length === 1 && !(it.dest && it.dest.anime) ? [m[1]] : [];
}
/** Numer mógł dostać później inny link (gdy stary folder zniknął): wtedy folder należy do tamtego. */
function ownPlaces(it) {
  const later = items.slice(items.indexOf(it) + 1);
  return placesOf(it).map((p) => (p && !(isNumber(p) && later.some((x) => placesOf(x).some((q) => pathKey(q) === pathKey(p)))) ? p : ''));
}
/** Silnik skończył link: zapamiętuję, gdzie leżą pliki. */
function keepPlace(it, job) {
  if (!job.place || job.series) return;
  const n = (it.jobs || []).indexOf(job.id);
  if (n < 0) return;
  it.places = Array.from({ length: it.jobs.length }, (_x, i) => (it.places || [])[i] || '');
  it.places[n] = job.place;
}
const pagesOf = (it) => [it.from, it.page, it.src].filter((u) => /^https?:/i.test(u || ''));

// ---------------------------------------------------------------- lista
function paintGot() {
  if (!$('tab-links').classList.contains('on')) return;
  const list = items.filter((i) => i.status === 'got').reverse();
  $('gotNone').hidden = list.length > 0;
  $('gotClear').disabled = !list.length;
  $('gotList').replaceChildren(...list.map((it) => {
    const li = mk('li'), who = mk('div', 'who'), act = mk('div', 'acts'), page = pagesOf(it)[0] || it.src, web = pagesOf(it).find((u) => !MB.isMega(u));
    const link = mk('small', '', short(page)); link.title = page;
    who.append(mk('b', '', nameOf(it) || short(it.src)), link);
    const button = (text, f, cls = 'mini') => { const b = mk('button', cls, T(text)); b.type = 'button'; b.onclick = f; return b; };
    act.append(button('Otwórz w przeglądarce', () => { it.opened = true; P.openExternal(page); }));
    if (web) act.append(button('Otwórz przez proxy', () => { it.opened = true; showTab('sites'); webOpen(web); }));
    for (const p of new Set(ownPlaces(it).filter(Boolean))) {
      const row = mk('div', 'place'), at = mk('span', '', p.split('\\').length > 3 ? '…\\' + p.split('\\').slice(-2).join('\\') : p); at.title = p; // najważniejszy jest koniec ścieżki
      row.append(at, button('Zmień nazwę', () => renameBox({ it, place: p })));
      who.append(row);
    }
    const x = button('×', () => dropGot((i) => i === it), 'mini rm');
    x.title = T('Usuń z listy'); x.setAttribute('aria-label', T('Usuń z listy'));
    act.append(x);
    li.append(who, act);
    return li;
  }));
}
/** Zakończone wiersze znikają z listy i z zapisu, razem ze śladem w pamięci swojej pasty; pobrane pliki i nieudane linki zostają. */
function dropGot(which) {
  for (let i = items.length - 1; i >= 0; i--) {
    if (!FINISHED.includes(items[i].status) || items[i].status === 'err' || !which(items[i])) continue;
    for (const u of [items[i].src, ...items[i].mega]) items[i].root.visited.delete(MB.norm(u));
    const li = rows.get(items[i].id);
    rows.delete(items[i].id);
    items.splice(i, 1);
    if (li) li.remove();
  }
  summary();
  paintGot();
}

// ---------------------------------------------------------------- zmiana nazwy folderu
/** Pole na nazwę folderu, wspólne dla nowych i pobranych linków. */
function folderField(value, go) {
  const inp = mk('input'), lab = mk('label', '', T('Nazwa folderu'));
  inp.type = 'text'; inp.spellcheck = false; inp.maxLength = 100; inp.id = 'folderName'; lab.htmlFor = inp.id;
  inp.value = oneFolder(value);
  inp.oninput = () => { go.disabled = !oneFolder(inp.value); };
  inp.onkeydown = (e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); go.click(); } };
  inp.oninput();
  return { inp, lab };
}
const rename = (path, name) => P.bridge(`/rename?path=${encodeURIComponent(path)}&name=${encodeURIComponent(name)}`).catch((e) => ({ ok: false, error: e.message }));

let renameWait = null; // pytanie czeka, aż ktoś spojrzy na program albo zamknie się inne okienko
/** w: { it, place, hint, again }; again: pobiera złapany link jeszcze raz. */
function renameBox(w) {
  if (document.hidden || document.querySelector('.news')) { renameWait = w; return; }
  const all = mk('div', 'list naming'), err = mk('p', 'bad');
  const go = mk('button', 'primary', T('Zmień nazwę')), more = mk('button', 'ghost', T('Pobierz jeszcze raz')), no = mk('button', 'ghost', T('Zostaw'));
  const { inp, lab } = folderField(isNumber(w.place) ? w.hint || w.it.hint || nameOf(w.it) : lastDir(w.place), go);
  err.setAttribute('role', 'alert'); err.hidden = true;
  all.append(mk('p', 'src', w.place), lab, inp, err);
  for (const b of [go, more, no]) b.type = 'button';
  const box = newsBox(T('Zmienić nazwę folderu?'), T(w.again ? 'Ten link jest już pobrany. Wpisz nową nazwę jego folderu.' : 'Wpisz nową nazwę folderu.'), all, () => (w.again ? [no, more, go] : [no, go]), null, true);
  no.onclick = box.shut;
  more.onclick = () => { box.shut(); w.again(); };
  go.onclick = async () => {
    const name = oneFolder(inp.value);
    if (!name || go.disabled) return;
    go.disabled = true;
    const r = await rename(w.place, name);
    if (!r.ok) { err.textContent = T(r.error); err.hidden = false; go.disabled = false; inp.focus(); return; }
    for (const i of items) {
      const old = placesOf(i);
      if (!old.some((p) => pathKey(p) === pathKey(w.place))) continue;
      i.places = old.map((p) => (pathKey(p) === pathKey(w.place) ? r.place : p));
      if (i.status === 'got') i.msg = String(i.msg || '').split(' · ').map((s) => (pathKey(s.replace(/^→ /, '')) === pathKey(w.place) ? '→ ' + r.place : s)).join(' · ');
      paint(i);
    }
    box.shut();
    log('ok', `folder ${lastDir(w.place)} nazywa się teraz ${name}`);
    toast('Nazwa folderu zmieniona', 'ok');
    summary(); paintGot();
  };
  inp.focus(); inp.select();
  P.appCall('askName', { tell: false }).catch(() => {});
}

/** Złapany link, który już raz się pobrał do folderu z numerem: pytam o nazwę zamiast pobierać. true: zajęte, nic więcej nie rób. */
async function knownLink(url, hint, from, onlyOpened) {
  if (!MB.isMega(url)) return false;
  const key = MB.norm(url);
  for (const it of [...items].reverse()) {
    if (it.status !== 'got' || (onlyOpened && !it.opened)) continue;
    const links = it.mega.length ? it.mega : [it.src], n = links.findIndex((u) => MB.norm(u) === key), own = ownPlaces(it);
    const place = n < 0 || (links.length > 1 && own.length !== links.length) ? '' : own[n];
    if (!place || !isNumber(place) || !(await rename(place, '')).ok) continue; // pusta nazwa: samo sprawdzenie, czy folder jeszcze jest
    renameBox({ it, place, hint, again: () => { Object.assign(addItem(url, null), { caught: true, hint, from }); summary(); run(); } });
    if (renameWait) P.appCall('askName', { tell: true }).catch(() => {});
    return true;
  }
  return false;
}

function gotBoot(s) {
  $('optForget').checked = !!s.forget;
  $('optForget').addEventListener('change', () => {
    if ($('optForget').checked) { dropGot(() => true); toast('Historia usunięta', 'ok'); }
    saveSettings();
  });
  $('gotClear').addEventListener('click', () => { dropGot(() => true); saveSettings(); });
}
