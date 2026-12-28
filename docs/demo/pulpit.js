// MegaBypass by Yasaiek – pulpit na głównym ekranie: prędkość z wykresem, postęp całości, liczniki, skróty do opcji i „ile naraz”.

/** Ikony stanów w kolejce (rysowane kreską jak reszta ikon). */
const ROW_ICONS = {
  wait: 'M12 7v5l3 2M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z', run: 'M12 3a9 9 0 1 0 9 9', send: 'M12 3a9 9 0 1 0 9 9', read: 'M7 3h7l5 5v13H7zM10 13h6M10 17h6',
  captcha: 'M9 11V5a1.8 1.8 0 0 1 3.6 0v6l5 1.3a2 2 0 0 1 1.5 2.3L18 21h-7l-4.4-6a1.6 1.6 0 0 1 2.4-2z', ok: 'M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 20h14', cda: 'M5 5h14v14H5zM10 9v6l5-3z', chain: 'M6 4v9a3 3 0 0 0 3 3h9m0 0-4-4m4 4-4 4',
  err: 'M7 7l10 10M17 7 7 17', other: 'M9.6 9.4a2.5 2.5 0 1 1 3.6 2.3c-.8.4-1.2.9-1.2 1.8M12 17v.1', hold: 'M9 6v12M15 6v12', off: 'M6 6l8 6-8 6zM18 6v12', dup: 'M6 6l8 6-8 6zM18 6v12', got: 'm5 12.5 4.5 4.5L19 7.5',
  ask: 'M9.6 9.4a2.5 2.5 0 1 1 3.6 2.3c-.8.4-1.2.9-1.2 1.8M12 17v.1', name: 'M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
};

// ---------------------------------------------------------------- wykres
const GRAPH = 90; // tyle ostatnich sekund widać
let speeds = [], graphTop = 0;
function graphAdd(bps) {
  if (!bps && speeds.every((x) => !x)) { if (speeds.length) { speeds = []; graphDraw(); } return; } // nic nie leci: nie ma czego rysować
  speeds.push(bps);
  if (speeds.length > GRAPH) speeds.shift();
  graphDraw();
}
function graphDraw() {
  const c = $('heroGraph'), W = c.clientWidth, H = c.clientHeight, k = Math.min(2, devicePixelRatio || 1);
  if (!W || !H) return;
  if (c.width !== Math.round(W * k) || c.height !== Math.round(H * k)) { c.width = Math.round(W * k); c.height = Math.round(H * k); }
  const g = c.getContext('2d'), rgb = getComputedStyle(document.documentElement).getPropertyValue('--acc-rgb').trim();
  g.setTransform(k, 0, 0, k, 0, 0);
  g.clearRect(0, 0, W, H);
  if (speeds.length < 2) return;
  graphTop = Math.max(...speeds, 1);
  const step = W / (GRAPH - 1), x0 = W - (speeds.length - 1) * step, y = (v) => H - 3 - (v / graphTop) * (H - 10);
  g.beginPath();
  speeds.forEach((v, i) => {
    const x = x0 + i * step;
    if (!i) return g.moveTo(x, y(v));
    const px = x - step, m = px + step / 2;
    g.bezierCurveTo(m, y(speeds[i - 1]), m, y(v), x, y(v));
  });
  g.lineWidth = 2; g.strokeStyle = `rgb(${rgb})`; g.stroke();
  g.lineTo(W, H); g.lineTo(x0, H); g.closePath();
  const f = g.createLinearGradient(0, 0, 0, H);
  f.addColorStop(0, `rgba(${rgb},.32)`); f.addColorStop(1, `rgba(${rgb},0)`);
  g.fillStyle = f; g.fill();
}

// ---------------------------------------------------------------- liczby
const num = (n) => Number(n || 0).toLocaleString(LANG === 'pl' ? 'pl' : LANG, { useGrouping: 'always' });
const sizeOr0 = (b) => fmtSize(b) || '0 MB';
/** „3 min 20 s”, przy długim czasie bez sekund. */
function lasting(s) {
  s = Math.max(1, Math.round(s));
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  return h ? `${h} godz. ${m} min` : m ? (m < 10 ? `${m} min ${s % 60} s` : `${m} min`) : `${s} s`;
}
const text = (id, v) => { const e = $(id); if (e.textContent !== v) e.textContent = v; };
let boardSpeed = 0;
const move = (el, pct) => { el.style.transform = `translateX(${(pct - 100).toFixed(1)}%)`; };
/** Ile linków się pobiera, ile czeka i ile jest gotowych. */
function paintCounter() {
  const n = { run: 0, wait: 0, ask: 0, done: 0, err: 0 };
  for (const i of items) n[['ok', 'cda', 'send', 'run', 'read'].includes(i.status) ? 'run' : ['captcha', 'ask', 'name'].includes(i.status) ? 'ask' : i.status === 'err' ? 'err' : FINISHED.includes(i.status) ? 'done' : 'wait']++;
  text('counter', [n.run && T(`w toku: ${n.run}`), n.ask && T(`czeka na Ciebie: ${n.ask}`), n.wait && T(`w kolejce: ${n.wait}`), n.done && T(`gotowe: ${n.done}`), n.err && T(`nieudane: ${n.err}`)].filter(Boolean).join(' · '));
  document.body.classList.toggle('nolinks', !items.length);
  arrangeSoon();
}

// ---------------------------------------------------------------- zwijanie
let doneShut = false, doneLi = null;
try { doneShut = localStorage.getItem('mb-done') === 'shut'; } catch (e) {}
/** Belka nad zakończonymi: jedno kliknięcie chowa albo pokazuje wszystkie. Bez zakończonych jej nie ma. */
function doneBar(n) {
  if (!n) { if (doneLi) doneLi.remove(); return []; }
  if (!doneLi) {
    doneLi = mk('li', 'donebar');
    const b = mk('button');
    b.type = 'button';
    b.append(mk('span'), mk('small'));
    b.addEventListener('click', () => {
      doneShut = !doneShut;
      try { localStorage.setItem('mb-done', doneShut ? 'shut' : 'open'); } catch (e) {}
      arrange();
    });
    doneLi.append(b);
  }
  const b = doneLi.firstChild;
  b.setAttribute('aria-expanded', String(!doneShut));
  putText(b.children[0], T(`Zakończone: ${n}`)); putText(b.children[1], T(doneShut ? 'Pokaż' : 'Ukryj'));
  return [doneLi];
}
/** Zwijanie jednego linku: zostaje nazwa, pasek i ile jeszcze. Klika się strzałkę albo nagłówek karty. */
function foldParts(it, li) {
  const b = mk('button', 'fold'), brief = mk('div', 'brief');
  b.type = 'button';
  li.toggleAttribute('data-fold', !!it.fold);
  const flip = () => { it.fold = !it.fold || undefined; li.toggleAttribute('data-fold', !!it.fold); foldName(b, it); saveSoon(); };
  b.addEventListener('click', flip);
  li.addEventListener('click', (e) => { if (li.dataset.p && e.target.closest('.ico, .src, .from, .brief, .chip') && !e.target.closest('.files') && !String(getSelection())) flip(); });
  foldName(b, it);
  return [brief, b];
}
function foldName(b, it) {
  const v = T(it.fold ? 'Rozwiń' : 'Zwiń');
  if (b.title !== v) { b.title = v; b.setAttribute('aria-label', v); b.setAttribute('aria-expanded', String(!it.fold)); }
}

// ---------------------------------------------------------------- zatrzymanie jednego linku
/** Dwa przyciski przy linku, który się pobiera: zatrzymaj albo wznów oraz zatrzymaj i usuń jego pliki. */
function stopParts(it) {
  const box = mk('div', 'acts'), hold = mk('button', 'hold'), drop = mk('button', 'drop');
  hold.type = drop.type = 'button';
  drop.append(icon('M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3'));
  hold.addEventListener('click', () => holdLink(it, !it.held));
  drop.addEventListener('click', () => askDrop(it));
  box.append(hold, drop);
  holdName(box, !!it.held);
  return box;
}
function holdName(box, on) {
  const b = box.firstChild, v = T(on ? 'Wznów' : 'Zatrzymaj'), name = T('Zatrzymaj i usuń pliki');
  if (box.lastChild.title !== name) { box.lastChild.title = name; box.lastChild.setAttribute('aria-label', name); }
  if (b.title === v && b.childElementCount) return;
  b.title = v; b.setAttribute('aria-label', v); b.replaceChildren(icon(on ? 'M8 5l11 7-11 7z' : 'M8 5v14M16 5v14'));
}
/** Silnik mega dostaje numery zadań, filmy ze stron swój numer. */
const linkCall = (it, film, mega) => (it.status === 'cda' ? P.appCall(film[0], { id: it.cda, ...film[1] }) : P.bridge(mega, { method: 'POST', body: (it.jobs || []).join('\n') }));
async function holdLink(it, on) {
  let r;
  try { r = await linkCall(it, ['cdaHold', { on }], '/hold?on=' + (on ? 1 : 0)); } catch (e) { r = { error: e.message || String(e) }; }
  if (!r || !r.ok) return toast((r && r.error) || 'nie udało się', 'warn');
  log('info', `${on ? 'link zatrzymany' : 'link wznowiony'} · ${label(it)}`);
  pollDownloads();
}
function askDrop(it) {
  if (document.querySelector('.news')) return;
  const all = mk('div', 'list naming'), go = mk('button', 'primary warn', T('Zatrzymaj i usuń')), keep = mk('button', 'ghost', T('Anuluj'));
  all.append(mk('p', 'src', nameOf(it) || it.src), mk('p', '', T('Wszystko, co pobrało się z tego linku, zniknie z dysku na stałe, bez Kosza. Inne pliki zostają.')));
  if (it.gotBytes) all.append(mk('p', '', T(`Pobrane do tej pory: ${sizeOr0(it.gotBytes)}`)));
  go.type = keep.type = 'button';
  const box = newsBox(T('Usunąć pliki z tego linku?'), T('Pobieranie tego linku się zatrzyma.'), all, (shut) => { keep.onclick = shut; go.onclick = () => { shut(); dropLink(it); }; return [go, keep]; });
  box.box.classList.add('sure');
}
async function dropLink(it) {
  if (!['ok', 'cda'].includes(it.status)) return toast('Ten link już się pobrał, więc niczego nie usuwam', 'warn');
  const was = it.status, msg = it.msg;
  let r;
  try { const call = linkCall(it, ['cdaDrop', {}], '/drop'); set(it, 'dup', 'zatrzymuję i usuwam pliki…'); r = await call; } catch (e) { r = { error: e.message || String(e) }; }
  if (!r || !r.ok) { set(it, was, msg); return toast((r && r.error) || 'nie udało się', 'warn'); }
  delete it.num; delete it.eps;
  const rest = r.left ? `nie udało się usunąć plików: ${r.left}, są otwarte w innym programie` : r.old ? 'część plików pobranych przed aktualizacją programu mogła zostać w folderze' : '';
  set(it, 'dup', rest || 'zatrzymany, pliki usunięte');
  log(rest ? 'warn' : 'ok', `${rest || 'zatrzymany, pliki usunięte'} · ${label(it)}`);
  toast(rest || 'Link zatrzymany, pliki usunięte', rest ? 'warn' : 'ok');
  saveSoon(); pollDownloads();
}

// ---------------------------------------------------------------- karta linku
/** Silnik podaje filmy z przedrostkiem „cda”, żeby nie myliły się z plikami mega. */
const ownFilm = (it, d) => !!it.cda && d.id === 'cda' + it.cda;
/** Gdzie pokazać plik, który się pobiera: w karcie swojego linku. */
function homeOf(d) {
  const it = items.find((i) => (d.job ? (i.jobs || []).includes(d.job) : i.status === 'cda' && ownFilm(i, d)));
  return it ? filesOf(rowFor(it)) : $('dlList');
}
function filesOf(li) {
  let box = li.querySelector('.files');
  if (!box) { box = mk('div', 'files'); li.append(box); }
  return box;
}
const KINDS = [['photos', 'Zdjęcia'], ['videos', 'Filmy'], ['other', 'Inne pliki'], ['bytes', 'Dane']];
function progOf(li) {
  let box = li.querySelector('.prog');
  if (box) return box;
  box = mk('div', 'prog');
  const track = mk('div', 'track'), kinds = mk('div', 'kinds');
  track.append(mk('i'));
  for (const [k] of [...KINDS, ['time']]) { const e = mk('div', 'kind ' + k); e.append(mk('small'), mk('b'), mk('em')); kinds.append(e); }
  box.append(track, kinds);
  li.querySelector('.files') ? li.querySelector('.files').before(box) : li.append(box);
  return box;
}
const putText = (e, v) => { if (e.textContent !== v) e.textContent = v; };
/** Liczniki każdego linku osobno: ile zdjęć, filmów i reszty już jest, a ile zostało. */
function paintLinks(j, films) {
  for (const it of items) {
    const li = rows.get(it.id);
    if (!li) continue;
    const film = it.status === 'cda' && films.find((d) => ownFilm(it, d)), jobs = it.status === 'ok' ? ((j && j.jobs) || []).filter((x) => x.all && (it.jobs || []).includes(x.id)) : [];
    const got = {}, all = {};
    for (const [k] of KINDS) { got[k] = jobs.reduce((s, x) => s + x.got[k], 0); all[k] = jobs.reduce((s, x) => s + x.all[k], 0); }
    if (film) { got.bytes = film.done || 0; all.bytes = film.size || 0; }
    const mine = film ? [film] : it.status === 'ok' ? ((j && j.jobs) || []).filter((x) => x.state === 'run' && (it.jobs || []).includes(x.id)) : [];
    it.held = (mine.length > 0 && mine.every((x) => x.held)) || undefined; it.gotBytes = got.bytes;
    li.toggleAttribute('data-held', !!it.held); li.toggleAttribute('data-acts', mine.length > 0); holdName(li.querySelector(':scope > .acts'), !!it.held);
    const files = all.photos + all.videos + all.other, kind = film && film.state !== 'wait' ? 'one' : files > 1 ? 'many' : files === 1 && all.bytes ? 'one' : '';
    if (!kind) { delete li.dataset.p; putText(li.querySelector(':scope > .chip'), T(it.held ? 'Zatrzymane' : LABEL[it.status] || it.status)); continue; }
    li.dataset.p = kind;
    const pct = film && Number.isFinite(film.conv) ? film.conv : all.bytes ? Math.min(100, Math.floor((got.bytes / all.bytes) * 100)) : 0;
    putText(li.querySelector(':scope > .chip'), pct + '%');
    const box = progOf(li), left = all.bytes - got.bytes, bps = film ? (film.state === 'run' && film.speed) || 0 : jobs.reduce((s, x) => s + x.bps, 0);
    move(box.querySelector('.track i'), pct);
    foldName(li.querySelector(':scope > .fold'), it);
    putText(li.querySelector(':scope > .brief'), [left > 0 ? T(`zostało ${sizeOr0(left)}`) : '', it.held ? T('Zatrzymane') : dlPaused ? T('Pauza') : bps ? fmtSpeed(bps) : ''].filter(Boolean).join(' · '));
    if (kind === 'one') continue;
    KINDS.forEach(([k, name], n) => {
      const e = box.querySelectorAll('.kind')[n], b = e.children[1], show = k === 'bytes' ? sizeOr0 : num, rest = all[k] - got[k];
      e.hidden = !all[k];
      e.classList.toggle('full', !rest);
      putText(e.children[0], T(name)); putText(e.children[2], T(rest ? `zostało ${show(rest)}` : 'komplet'));
      if (b.dataset.v !== got[k] + '/' + all[k]) { b.dataset.v = got[k] + '/' + all[k]; b.replaceChildren(show(got[k]), mk('i', '', ' / ' + show(all[k]))); }
    });
    it.pace = it.pace && bps ? it.pace * 0.85 + bps * 0.15 : bps;
    const time = box.querySelector('.time'), secs = it.pace > 2048 ? left / it.pace : 0;
    putText(time.children[0], T('Prędkość')); putText(time.children[1], it.held ? T('Zatrzymane') : bps ? fmtSpeed(bps) : dlPaused ? T('Pauza') : '–'); putText(time.children[2], secs && secs < 360000 ? T(`koniec za ok. ${lasting(secs)}`) : '');
  }
}

/** Pasek na dole. j: silnik mega, c: filmy ze stron, n: liczniki z podsumowania. */
function paintBoard(j, c, n) {
  const every = (c && c.items) || [], films = every.filter((d) => !d.held), now = (n && n.now) || {}, all = (n && n.all) || {}, left = (j && j.left) || {};
  paintLinks(j, every);
  const open = items.filter((i) => !FINISHED.includes(i.status)), stop = dlPaused || (open.length > 0 && open.every((i) => i.held)), live = ((j && j.items) || []).filter((d) => d.state === 'run').length + films.filter((d) => d.state === 'run').length;
  const bps = stop ? 0 : Tempo.parse(realText(j && j.speed)) + films.reduce((s, d) => s + (d.state === 'run' ? d.speed || 0 : 0), 0);
  graphAdd(bps);
  boardSpeed = boardSpeed && bps ? boardSpeed * 0.85 + bps * 0.15 : bps; // do czasu: żeby nie skakał
  const sounds = films.filter((d) => isAudio(d.fmt)).length;
  const filesLeft = (left.files || 0) + films.length, linksLeft = open.length;
  const got = (now.bytes || 0) + (left.part || 0) + films.reduce((s, d) => s + (d.done || 0), 0);
  const more = (left.bytes || 0) + films.reduce((s, d) => s + Math.max(0, (d.size || 0) - (d.done || 0)), 0);
  const busy = filesLeft > 0 || linksLeft > 0, sure = busy && more > 0; // same linki do sprawdzenia: nie wiadomo jeszcze, ile tego będzie

  const dock = $('cardDl'), big = bps >= 1048576 ? [(bps / 1048576).toFixed(1), 'MB/s'] : [String(Math.round(bps / 1024)), 'KB/s'];
  dock.classList.toggle('idle', !sure); dock.classList.toggle('stop', stop); dock.classList.toggle('none', !busy && !now.files);
  const word = stop ? 'Pauza' : !busy ? 'Gotowy' : bps ? '' : j && j.limited ? 'Limit mega' : live ? 'Łączę…' : items.some((i) => ['ask', 'name', 'captcha'].includes(i.status)) ? 'Czekam na Ciebie' : j && j.errors ? 'Ponawiam' : 'Sprawdzam linki';
  text('heroSpeed', word ? T(word) : big[0]);
  text('heroUnit', word ? '' : big[1]);
  $('heroSpeed').classList.toggle('word', !!word);
  const secs = boardSpeed > 2048 && more ? more / boardSpeed : 0, pct = sure ? Math.floor((got / (got + more)) * 100) : 0;
  text('heroLine', sure ? [T(`zostało ${sizeOr0(more)}`), secs && secs < 360000 ? T(`koniec za ok. ${lasting(secs)}`) : ''].filter(Boolean).join(' · ') : !busy && now.files ? T(`Ostatnio pobrane pliki: ${num(now.files)}, razem ${sizeOr0(now.bytes)}`) : '');
  text('wholePct', sure ? pct + '%' : '');
  move($('wholeFill'), pct);
  const of = (id, done, rest) => text(id, rest ? `${num(done)} / ${num(done + rest)}` : num(done));
  of('dsPhotos', now.photos || 0, left.photos || 0);
  of('dsVideos', now.videos || 0, (left.videos || 0) + films.length - sounds);
  of('dsDone', now.files || 0, filesLeft);
  of('ds_links', now.links || 0, linksLeft);
  text('allFiles', num(all.files)); text('allPhotos', num(all.photos)); text('allVideos', num(all.videos)); text('allBytes', sizeOr0(all.bytes)); text('allLinks', num(total));
  if (j && j.pace) { paceNow = j.pace; paintPace(); }
}

// ---------------------------------------------------------------- ile naraz
const PACES = ['auto', '1', '2', '3', '4', '5', '6', '8', '10'];
let parallel = 'auto', paceNow = null;
function paintPace() {
  const auto = parallel === 'auto', at = paceNow && paceNow.auto ? paceNow.level : 4;
  text('paceNote', auto ? T(`Teraz: ${at}. Program dokłada pliki, dopóki całość przyspiesza, i zmniejsza ich liczbę, gdy to nic nie daje.`)
    : T(Number(parallel) > 6 ? 'Dużo plików naraz pomaga tylko przy szybkim internecie. Przy wolnym każdy będzie szedł dłużej.' : Number(parallel) < 3 ? 'Dobre przy wolnym internecie albo gdy chcesz grać i pobierać.' : 'Dobre przy zwykłym internecie.'));
  text('sumPace', auto ? T(`Auto, teraz ${at}`) : parallel);
}
function paceBoot(s) {
  parallel = PACES.includes(String(s.parallel)) ? String(s.parallel) : 'auto';
  $('paceMax').replaceChildren(...PACES.map((n) => { const o = mk('option', '', n === 'auto' ? 'Auto' : n); o.value = n; return o; }));
  $('paceMax').value = parallel;
  $('paceMax').addEventListener('change', () => { parallel = $('paceMax').value; paintPace(); saveSettings(); });
  $('filmsMax').value = ['1', '2', '3', '4'].includes(String(s.films)) ? String(s.films) : '2';
  $('filmsMax').addEventListener('change', () => saveSettings());
  paintPace();
}

// ---------------------------------------------------------------- ustawienia: co jest wybrane, widać bez rozwijania
/** Końcówka ścieżki, bo ona mówi najwięcej. */
const tail = (p) => { const a = String(p).replace(/[\\/]+$/, '').split(/[\\/]/); return a.length > 2 ? '…\\' + a.slice(-2).join('\\') : a.join('\\'); };
function paintSums() {
  const d = getDest(), n = Object.values(SORTS).filter((id) => $(id).checked).length;
  const where = megaDir(d) || (defaultPath !== '.' ? defaultPath : ''), name = where ? tail(where) : T('domyślny folder');
  text('sumWhere', name); $('sumWhere').title = where;
  text('whereLine', T(`Zapiszę w: ${name}`)); $('whereLine').title = where;
  text('sumMode', T(useBypass() ? 'Z bypass.city' : 'Tylko gotowe linki'));
  text('sumFilms', `${filmSet.fmt} · ${T(qName(filmSet.fmt, filmQ()))}`);
  text('sumSorts', T(animeOn() ? 'jak seria' : n ? `włączone: ${n}` : 'wyłączone'));
  const theme = document.querySelector('#themes [aria-pressed="true"], #themes .on, #themes [aria-checked="true"]');
  text('sumLook', theme ? theme.textContent.trim() : '');
  text('sumUpdate', $('updVer').textContent);
  paintPace();
}
/** Raz, na samym początku startu panelu (panel.js, boot). */
function boardBoot() {
  new ResizeObserver(graphDraw).observe($('heroGraph'));
  $('whereLine').addEventListener('click', () => { showTab('settings'); $('secWhere').open = true; $('secWhere').querySelector('summary').focus(); });
  for (const w of ['change', 'input', 'click']) $('tab-settings').addEventListener(w, () => setTimeout(paintSums, 0));
  new MutationObserver(paintSums).observe($('updVer'), { childList: true });
}
