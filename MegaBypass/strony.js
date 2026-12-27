// MegaBypass by Yasaiek – zakładka „Strony”: otwieranie stron przez proxy, wybór proxy i jego tester.
// Sama strona to osobne okienko przeglądarki, które program kładzie dokładnie na #webView (src/window.rs, site_view).

const FIRST_SITES = [{ name: 'DuckDuckGo', url: 'https://duckduckgo.com/' }, { name: 'YouTube', url: 'https://www.youtube.com/' }, { name: 'Reddit', url: 'https://www.reddit.com/' }, { name: 'Wikipedia', url: 'https://www.wikipedia.org/' }, { name: 'Mój adres IP', url: 'https://ipleak.net/' }];

let sites = FIRST_SITES, webTimer = null, webPage = { open: false }, webS = { list: [], auto: true }, webSeen = '', webPlaced = '', webWas = false, webFresh = 0;
const webOn = () => $('tab-sites').classList.contains('on');
const sitesState = () => ({ sites, webOk: $('optWeb').checked });

// ---------------------------------------------------------------- adres i strona
function webPlace() {
  const on = webOn() && webPage.open && !$('webView').hidden && !document.querySelector('.news'), r = $('webView').getBoundingClientRect(), k = devicePixelRatio;
  const at = { on, x: Math.round(r.left * k), y: Math.round(r.top * k), w: Math.round(r.width * k), h: Math.round(r.height * k) };
  if (JSON.stringify(at) === webPlaced) return;
  webPlaced = JSON.stringify(at);
  P.appCall('webPlace', at).catch(() => {});
}
function paintPage() {
  const p = webPage, bar = $('webBar');
  $('webHome').hidden = p.open;
  $('webView').hidden = !p.open;
  bar.classList.toggle('open', p.open);
  bar.classList.toggle('busy', !!p.loading);
  $('webBack').disabled = !p.back; $('webFwd').disabled = !p.fwd; $('webReload').disabled = !p.open; $('webClose').hidden = !p.open;
  $('webPlain').hidden = !(p.open && /^http:/i.test(p.url || ''));
  if (document.activeElement !== $('webUrl')) $('webUrl').value = p.open ? p.url || '' : $('webUrl').value;
  const saved = p.open && sites.some((s) => s.url === p.url);
  $('webStar').disabled = !p.open;
  $('webStar').setAttribute('aria-pressed', String(!!saved));
  $('webNow').textContent = p.open ? T(p.loading ? 'Otwieram…' : p.title || '') : '';
  webPlace();
}
async function webOpen(url) {
  if (!url.trim()) return $('webUrl').focus();
  if (!$('optWeb').checked) { toast('Najpierw zaznacz, że rozumiesz ryzyko', 'warn'); return $('optWeb').focus(); }
  const r = await P.appCall('webOpen', { url }).catch((e) => ({ ok: false, error: e.message }));
  if (!r.ok) { toast(r.error, 'warn'); log('warn', 'strona przez proxy: ' + r.error); }
  webPoll();
}
function paintTiles() {
  $('webTiles').replaceChildren(...sites.map((s) => {
    const d = mk('div', 'tile'), b = mk('button', 'go'), x = mk('button', 'rm', '×');
    let host = s.url; try { host = new URL(s.url).host.replace(/^www\./, ''); } catch (e) { /* zostaje cały */ }
    b.type = x.type = 'button';
    b.append(mk('i', '', T(s.name || host).trim()[0].toUpperCase()), mk('b', '', T(s.name || host)), mk('small', '', host));
    b.onclick = () => webOpen(s.url);
    x.title = T('Usuń'); x.setAttribute('aria-label', T('Usuń') + ': ' + s.name);
    x.onclick = () => { sites = sites.filter((q) => q !== s); paintTiles(); paintPage(); saveSettings(); };
    d.append(b, x);
    return d;
  }));
  $('webNoTiles').hidden = sites.length > 0;
}

// ---------------------------------------------------------------- lista proxy
const country = (cc) => { try { return cc ? new Intl.DisplayNames([LANG], { type: 'region' }).of(cc) : ''; } catch (e) { return cc; } };
const WEB_LINK = { home: 'domowe', mobile: 'komórkowe', known: 'domowe, ale znane jako proxy', host: 'serwerownia' };
const WEB_MARK = { now: 'włączone', used: 'już użyte', new: 'nowe', dead: 'nie działa' };
function ago(t) {
  const m = Math.max(0, Math.round((Date.now() / 1000 - t) / 60));
  return m < 1 ? T('przed chwilą') : m < 60 ? T(`${m} min temu`) : m < 1440 ? T(`${Math.round(m / 60)} godz. temu`) : new Date(t * 1000).toLocaleDateString(LANG);
}
function paintWeb(s) {
  const key = JSON.stringify([s.list, s.cur, LANG, Math.floor(Date.now() / 60000)]);
  const alive = s.list.filter((x) => !x.dead).length;
  $('webCount').textContent = s.list.length ? T(`działa: ${alive}`) : '';
  $('webTest').textContent = T(s.running ? 'zatrzymaj' : 'testuj proxy');
  $('webFind').textContent = T(s.running ? 'zatrzymaj' : 'testuj');
  $('webProg').hidden = !s.running;
  $('webFill').style.width = s.total ? Math.max(2, (100 * s.done) / s.total) + '%' : '2%';
  $('webPhase').textContent = s.running ? T(s.phase) + (s.total ? ` ${s.done}/${s.total} · ` + T(`działa: ${s.ok}`) : '') : s.error ? T(s.error) : '';
  $('webNext').textContent = T(s.mask === false ? 'następne proxy' : 'nowa tożsamość');
  $('webNext').disabled = !s.list.some((x) => !x.dead && x.state !== 'now');
  $('webNone').hidden = s.list.length > 0;
  $('webDead').disabled = !s.list.some((x) => x.dead && x.state !== 'now');
  $('webUnused').disabled = !s.list.some((x) => x.used);
  if (key === webSeen) return;
  webSeen = key;
  const box = $('webList'), top = box.scrollTop, focus = document.activeElement && document.activeElement.dataset.id;
  box.replaceChildren(...s.list.map((x) => {
    const b = mk('button', 'px ' + x.state), t = mk('span', 'who'), m = mk('span', 'mark', T(WEB_MARK[x.state]));
    b.type = 'button'; b.dataset.id = x.id;
    b.setAttribute('aria-pressed', String(x.state === 'now'));
    t.append(mk('b', '', country(x.cc) || T('nieznany kraj')), mk('small', '', `${x.proxy} · ${x.kind.toUpperCase()} · ${(x.ms / 1000).toFixed(1)} s`));
    if (WEB_LINK[x.link]) t.append(mk('small', 'link ' + x.link, T(WEB_LINK[x.link])));
    if (x.used && x.state !== 'now') m.title = ago(x.used);
    if (x.state === 'used') m.append(mk('small', '', ago(x.used)));
    b.append(mk('i', '', x.cc || '?'), t, m);
    b.onclick = () => webPick(x.id);
    return b;
  }));
  box.scrollTop = top;
  if (focus) { const e = [...box.children].find((b) => b.dataset.id === focus); if (e) e.focus({ preventScroll: true }); }
}
async function webPoll() {
  if (!P || P.name !== 'app') return;
  let s;
  try { s = await P.appCall('webState'); } catch (e) { return; }
  if (!Array.isArray(s.list)) return;
  webS = s;
  paintWeb(s);
  if (webWas && !s.running) { log(s.ok ? 'ok' : 'warn', s.error ? 'proxy do stron: ' + s.error : `proxy do stron: działa ${s.ok} z ${s.done}`); if (!s.ok && !s.error) toast('Żadne proxy nie zadziałało. Dodaj inną listę i spróbuj jeszcze raz.', 'warn'); }
  webWas = s.running;
}
async function webPick(id) {
  const r = await P.appCall('webPick', { id }).catch((e) => ({ ok: false, error: e.message }));
  if (!r.ok) toast(r.error, 'warn');
  webPoll();
}
/** Skąd tester bierze proxy: z listy do pobierania albo z własnej. */
function webFrom(same) {
  $(same ? 'webSame' : 'webOwn').checked = true;
  $('webSameInfo').hidden = !same;
  $('webText').hidden = same;
  document.querySelector('label[for=webText]').hidden = same;
  paintUnfold();
}
const webMasked = () => { $('webFresh').disabled = $('webMask').checked; $('webFresh').closest('label').classList.toggle('off', $('webMask').checked); };
async function webTest() {
  if (webS.running) { await P.appCall('webStop').catch(() => {}); return webPoll(); }
  if (!$('optWeb').checked) { toast('Najpierw zaznacz, że rozumiesz ryzyko', 'warn'); return $('optWeb').focus(); }
  const same = $('webSame').checked;
  if (!same && !$('webText').value.trim() && !webS.list.length) { toast('Najpierw wklej listę proxy', 'warn'); if (webPage.open) return; return $('webText').focus(); }
  const r = await P.appCall('webTest', { text: $('webText').value, same, shared: $('pxList').value }).catch((e) => ({ ok: false, error: e.message }));
  if (!r.ok) toast(r.error, 'warn');
  webPoll();
}
async function webEvent(d) {
  if (d.what === 'page') { webPage = d; paintPage(); }
  else if (d.what === 'switched') { toast('To proxy nie odpowiadało, biorę następne', 'warn'); log('warn', 'strony: proxy nie odpowiadało, biorę następne'); webPoll(); }
  else if (d.what === 'lost') { toast('To proxy przestało odpowiadać. Wybierz inne z listy.', 'warn'); webPoll(); }
  else if (d.what === 'failed') { toast('Strona się nie otworzyła. Wybierz inne proxy albo sprawdź adres.', 'warn'); webPoll(); }
  else if (d.what === 'mega') { const { title, url } = webPage; if (await knownLink(d.url, title, url)) return; if (enqueue(d.url, true, title, url)) { toast('Link mega trafił do kolejki', 'ok'); run(); } else if (again) toast('Ten link już jest na liście, drugi raz go nie pobieram', 'warn'); }
  else if (d.what === 'download') toast(`Pobieram plik: ${d.file || ''}`);
  else if (d.what === 'downloaded') { toast('Plik pobrany', 'ok'); log('ok', `pobrane: ${d.file || ''}`); }
  else if (d.what === 'downfail') toast('Pobieranie pliku się nie udało', 'err');
  else if (d.what === 'nodownload') toast('Nie pobieram: ten plik idzie bez szyfrowania, więc proxy mogłoby go podmienić', 'warn');
}
/** Wołane, gdy zmienia się zakładka albo język. */
function sitesPaint() { webSeen = ''; paintUnfold(); if (pxLast) pxPaint(pxLast); if (pgLast) pgPaint(pgLast); else $('pgStart').textContent = T('testuj proxy'); bothPaint(); if (webS.list) paintWeb(webS); paintTiles(); paintPage(); }

async function sitesBoot(s) {
  sites = Array.isArray(s.sites) ? s.sites.filter((x) => x && /^https?:\/\//i.test(x.url)) : FIRST_SITES;
  const ok = $('optWeb'), risk = () => $('tab-sites').classList.toggle('agreed', ok.checked);
  ok.checked = !!s.webOk; risk();
  ok.addEventListener('change', async () => { risk(); await P.settingsSet(panelState()); if (!ok.checked) P.appCall('webDo', { what: 'close' }).catch(() => {}); });
  $('webBar').addEventListener('submit', (e) => { e.preventDefault(); $('webUrl').blur(); webOpen($('webUrl').value); });
  $('webUrl').addEventListener('focus', () => $('webUrl').select());
  for (const [id, what] of [['webBack', 'back'], ['webFwd', 'forward'], ['webClose', 'close']]) $(id).addEventListener('click', () => P.appCall('webDo', { what }).catch(() => {}));
  $('webReload').addEventListener('click', () => P.appCall('webDo', { what: webPage.loading ? 'stop' : 'reload' }).catch(() => {}));
  $('webStar').addEventListener('click', () => {
    const u = webPage.url;
    if (!u) return;
    if (sites.some((x) => x.url === u)) sites = sites.filter((x) => x.url !== u); else { sites = [...sites, { name: (webPage.title || '').slice(0, 40), url: u }]; toast('Dodane do Twoich stron', 'ok'); }
    paintTiles(); paintPage(); saveSettings();
  });
  $('webSideBtn').addEventListener('click', () => { const off = $('webBody').classList.toggle('noside'); $('webSideBtn').setAttribute('aria-pressed', String(!off)); webPlace(); });
  $('webNext').addEventListener('click', () => webPick(''));
  $('webTest').addEventListener('click', webTest);
  $('webFind').addEventListener('click', webTest);
  for (const id of ['webSame', 'webOwn']) $(id).addEventListener('change', () => { const same = $('webSame').checked; webFrom(same); P.appCall('webSave', { same }).catch(() => {}); });
  $('webFiles').addEventListener('click', async () => {
    try {
      const r = await P.appCall('proxyFiles');
      if (!r || r.text === undefined) return;
      $('webText').value = r.text; webFrom(false);
      P.appCall('webSave', { text: r.text, same: false }).catch(() => {});
      (r.errors || []).forEach((x) => log('warn', 'lista proxy: ' + x));
    } catch (e) { log('err', 'lista proxy: ' + (e.message || e)); }
  });
  $('webDead').addEventListener('click', () => P.appCall('webForget', { what: 'dead' }).then(webPoll));
  $('webUnused').addEventListener('click', () => P.appCall('webForget', { what: 'used' }).then(webPoll));
  $('webAuto').addEventListener('change', () => P.appCall('webSave', { auto: $('webAuto').checked }).catch(() => {}));
  $('webFresh').addEventListener('change', () => P.appCall('webSave', { fresh: $('webFresh').checked }).catch(() => {}));
  // nowa osoba zawsze zaczyna od czystej przeglądarki
  $('webMask').addEventListener('change', () => { webMasked(); P.appCall('webSave', { mask: $('webMask').checked }).then(webPoll).catch(() => {}); });
  $('webText').addEventListener('input', () => { clearTimeout(webTimer); webTimer = setTimeout(() => P.appCall('webSave', { text: $('webText').value }).catch(() => {}), 600); });
  await webPoll();
  $('webText').value = webS.text || '';
  webFrom(webS.same !== false);
  $('webAuto').checked = webS.auto !== false;
  $('webFresh').checked = webS.fresh !== false;
  $('webMask').checked = webS.mask !== false;
  webMasked();
  new ResizeObserver(webPlace).observe($('webView'));
  new MutationObserver(webPlace).observe(document.body, { childList: true }); // okienka programu nie mogą chować się pod stroną
  addEventListener('resize', webPlace);
  P.subscribe((ev) => { if (ev.kind === 'web' && ev.data) webEvent(ev.data); });
  sitesPaint();
  setInterval(() => { if (webOn() || webS.running) { webPlace(); if (webS.running || ++webFresh % 4 === 0) webPoll(); } }, 700);
}
