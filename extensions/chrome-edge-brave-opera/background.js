// MegaBypass by Yasaiek – rozszerzenie do przeglądarki (Firefox, Zen, Chrome, Edge i pochodne).
// Strony skanuje dopiero po kliknięciu ikony i tylko wtedy, gdy program jest włączony. Potem przez 10 minut czeka na tej jednej karcie na film, który dopiero ruszy.
// Na innych kartach nic nie robi. Niczego na stronach nie zmienia ani nie blokuje.
// Chrome: te same polecenia są pod inną nazwą, a tło usypia po chwili bezczynności, więc co 20 s daję znak życia.
const CHROME = typeof importScripts === 'function'; // nowe Chrome też ma już obiekt "browser", więc po nim nie poznam
if (typeof browser === 'undefined') globalThis.browser = chrome;
if (CHROME) { importScripts('hosty.js', 'core.js'); setInterval(() => chrome.runtime.getPlatformInfo(() => {}), 20000); }
const BUTTON = browser.browserAction || browser.action;
const APP = 'http://127.0.0.1:47814'; // ten sam numer ma MegaBypass.pyw (LINK_PORT)
const MAX = 60;                       // tyle pozycji na kartę
const MIN_FILE = 3 * 1024 * 1024;     // mniejsze pliki wideo to zwykle reklamy i zajawki
const WATCH = 10 * 60000;             // tyle po kliknięciu czekam na film
const tabs = new Map();               // karta → Map(klucz → pozycja)
const watched = new Map();            // karta → { url, stop, timer }: tu czekam na film

/** Adresy ramki i wszystkich, w których siedzi (najbliższa pierwsza). */
function chainOf(frames, id) {
  const out = [];
  for (let f = frames.find((x) => x.frameId === id); f && out.length < 10; f = frames.find((x) => x.frameId === f.parentFrameId)) out.push(f.url);
  return out.filter((u) => /^https?:/i.test(u || ''));
}
const framesOf = async (tabId) => (await browser.webNavigation.getAllFrames({ tabId }).catch(() => null)) || [];

const bag = (tabId) => { if (!tabs.has(tabId)) tabs.set(tabId, new Map()); return tabs.get(tabId); };
const bare = (u) => String(u || '').split('#')[0];
const folder = (u) => bare(u).split('?')[0].replace(/[^/]*$/, '');
const path = (u) => bare(u).split('?')[0];

function siteOf(url) {
  const h = MB.host(url);
  if (h) return { key: `${h.key}:${h.code}`, name: h.name, play: h.play };
  if (MB.isMega(url)) return { key: 'mega:' + url, name: 'Mega' };
  if (MB.isCda(url)) return { key: 'cda:' + path(url).split('/').pop(), name: 'CDA' };
  if (MB.isVk(url)) return { key: 'vk:' + bare(url), name: 'VK' };
  return null;
}

async function put(tabId, key, data) {
  const b = bag(tabId);
  const it = b.get(key) || { key, url: '', site: '', play: false, stream: null, title: '', frame: false, sent: false };
  b.delete(key); // najświeższe na końcu
  Object.assign(it, data, { frame: it.frame || !!data.frame });
  b.set(key, it);
  // za dużo: najpierw wypadają zwykłe linki ze strony, potem najstarsze
  while (b.size > MAX) b.delete(([...b.values()].find((x) => !x.frame && !x.stream) || b.values().next().value).key);
  badge(tabId);
  try {
    const t = await browser.tabs.get(tabId);
    it.page = bare(t.url);
    it.title = t.title || '';
  } catch (e) { /* karta już zamknięta */ }
}

function badge(tabId) {
  const n = [...(tabs.get(tabId) || new Map()).values()].filter((i) => i.frame || i.stream).length || (tabs.get(tabId) || new Map()).size;
  Promise.resolve(BUTTON.setBadgeText({ tabId, text: n ? String(n) : '' })).catch(() => {});
}
BUTTON.setBadgeBackgroundColor({ color: '#8b5cf6' });

// ------------------------------------------------------------- skanowanie po kliknięciu ikony
const late = (p, ms) => Promise.race([p, new Promise((_r, no) => setTimeout(no, ms, new Error('za długo')))]);

/** Uruchamia strona.js w jednej ramce i oddaje to, co znalazł. */
async function look(tabId, frameId) {
  if (!CHROME) return (await browser.tabs.executeScript(tabId, { frameId, file: '/strona.js', runAt: 'document_start' }))[0];
  return (await chrome.scripting.executeScript({ target: { tabId, frameIds: [frameId] }, files: ['strona.js'], injectImmediately: true }))[0].result;
}

async function scan(tabId) {
  if (!(await app('/ping')).ok) { rest(); return { ok: false, off: true }; }
  const page = bare((await browser.tabs.get(tabId)).url);
  const b = bag(tabId);
  for (const it of [...b.values()]) if (it.page !== page) b.delete(it.key); // zostało z poprzedniej strony
  const frames = (await framesOf(tabId)).filter((f) => /^https?:/i.test(f.url));
  if (/^https?:/i.test(page)) watch(tabId, page);
  const seen = await Promise.all(frames.map((f) => late(look(tabId, f.frameId), 5000).catch(() => null)));
  const link = async (url, frame) => {
    const s = siteOf(url);
    if (!s) return;
    const old = b.get(s.key);
    if (old) old.frame = old.frame || frame;
    else await put(tabId, s.key, { url, site: s.name, play: !!s.play, frame });
  };
  for (const r of seen) for (const l of (r && r.links) || []) if (l.frame || !MB.isOwn(l.url) || !l.a) await link(MB.plain(l.url), l.frame); // polecane filmy z YouTube itp. to nie to, co jest na stronie
  for (const f of frames) await link(f.url, true);
  for (let i = 0; i < frames.length; i++) {
    const chain = chainOf(frames, frames[i].frameId);
    const home = new URL(frames[i].url).origin;
    // nagłówków z przeszłości nie znam, więc podaję takie, jakie przeglądarka zwykle wysyła z tej ramki
    for (const f of (seen[i] && seen[i].films) || []) await film(tabId, chain, { url: f.url, referer: home + '/', origin: home, ua: navigator.userAgent, hls: f.hls, size: 0 }, true);
  }
  badge(tabId);
  return { ok: seen.some(Boolean) };
}

browser.runtime.onMessage.addListener((msg, _sender, answer) => {
  const out = onMessage(msg);
  if (!out) return undefined;
  if (!CHROME) return out;
  out.then(answer, () => answer({ ok: false }));
  return true; // odpowiem za chwilę
});
function onMessage(msg) {
  if (msg.kind === 'scan') return scan(msg.tabId).catch(() => ({ ok: false }));
  if (msg.kind === 'list') return Promise.resolve([...(tabs.get(msg.tabId) || new Map()).values()].reverse());
  if (msg.kind === 'ping') return app('/ping');
  if (msg.kind === 'send') return send(msg.tabId, msg.keys);
  return undefined;
}

// ------------------------------------------------------------- same filmy (m3u8 / mp4)
/** Dopisuje film do karty. chain: ramka z filmem i te, w których siedzi; guess: znaleziony skanem, więc bez prawdziwych nagłówków. */
async function film(tabId, chain, stream, guess) {
  if (!chain.length) return;
  // czyj to film: ramka ze znanej strony (albo coś, co ona osadza), inaczej strona, na której się odtwarza
  const known = chain.map((u) => [u, siteOf(u)]).find(([, s]) => s);
  const doc = bare(chain[0]);
  const b = bag(tabId);
  let key = known ? known[1].key : 'inne:' + doc;
  const old = b.get(key) && b.get(key).stream;
  if (guess && [...b.values()].some((i) => i.stream && path(i.stream.url) === path(stream.url))) return; // ten już mam
  if (old && path(old.url) !== path(stream.url)) {
    // pierwszy m3u8 to lista jakości, następne to już pojedyncze jakości tego samego filmu
    if (old.hls && stream.hls && folder(stream.url).startsWith(folder(old.url))) return;
    if (known) { if (old.hls || !stream.hls) return; } else key += '|' + path(stream.url);
  }
  if (known) await put(tabId, key, { url: known[0], site: known[1].name, play: !!known[1].play, stream, frameUrl: doc, frame: true, sent: false });
  else await put(tabId, key, { url: chain[chain.length - 1], site: MB.hostOf(chain[0]), play: true, stream, frameUrl: doc, frame: true, sent: false });
}

const header = (list, n) => ((list || []).find((h) => h.name.toLowerCase() === n) || {}).value || '';

/** Po skanie patrzę jeszcze chwilę na adresy, które otwiera ta jedna karta: film często rusza dopiero po kliknięciu „play”. */
function watch(tabId, url) {
  const w = watched.get(tabId);
  if (w) { clearTimeout(w.timer); w.url = url; w.timer = setTimeout(w.stop, WATCH); return; }
  const heads = new Map(); // zapytanie → nagłówki, z którymi poszło
  const media = { urls: ['<all_urls>'], types: ['xmlhttprequest', 'media', 'object', 'other'], tabId };
  const on = [];
  const listen = (event, fn, ...more) => { event.addListener(fn, ...more); on.push(() => event.removeListener(fn)); };
  const me = { url, stop: () => { clearTimeout(me.timer); on.forEach((f) => f()); watched.delete(tabId); } };
  me.timer = setTimeout(me.stop, WATCH);
  watched.set(tabId, me);

  listen(browser.webRequest.onBeforeRequest, (d) => {
    if (d.type === 'main_frame') {
      tabs.delete(tabId);
      badge(tabId);
      if (bare(d.url) !== me.url) { me.stop(); return; } // inna strona: czekam na następne kliknięcie
    }
    // odtwarzacz ładuje się od nowa, więc stary adres filmu już się nie liczy
    for (const it of bag(tabId).values()) if (it.stream && it.frameUrl === bare(d.url)) it.stream = null;
    const s = siteOf(d.url);
    if (s) put(tabId, s.key, { url: d.url, site: s.name, play: !!s.play, stream: null, frame: true });
  }, { urls: ['<all_urls>'], types: ['main_frame', 'sub_frame'], tabId });

  listen(browser.webRequest.onSendHeaders, (d) => {
    const get = (n) => header(d.requestHeaders, n);
    heads.set(d.requestId, { referer: get('referer'), origin: get('origin'), ua: get('user-agent') });
    if (heads.size > 3000) heads.delete(heads.keys().next().value);
  }, media, CHROME ? ['requestHeaders', 'extraHeaders'] : ['requestHeaders']);
  listen(browser.webRequest.onErrorOccurred, (d) => heads.delete(d.requestId), media);

  listen(browser.webRequest.onHeadersReceived, async (d) => {
    const head = heads.get(d.requestId) || {};
    if (d.statusCode >= 300 && d.statusCode < 400) return; // po przekierowaniu przyjdzie jeszcze raz
    heads.delete(d.requestId);
    if (d.statusCode !== 200 && d.statusCode !== 206) return;
    const get = (n) => header(d.responseHeaders, n);
    const type = get('content-type').toLowerCase();
    const file = path(d.url);
    const hls = /mpegurl/.test(type) || /\.m3u8$/i.test(file) || /\/(?:master|playlist|index)\.txt$/i.test(file);
    const size = Number((get('content-range').match(/\/(\d+)$/) || [])[1] || get('content-length') || 0);
    const video = !hls && (/^video\/(?:mp4|webm|x-matroska|quicktime)/.test(type) || (d.type === 'media' && /\.(?:mp4|webm|mkv)$/i.test(file)))
      && !/\.(?:ts|m4s)$/i.test(file) && (size >= MIN_FILE || (!size && d.type === 'media'));
    if (!hls && !video) return;
    const chain = CHROME ? chainOf(await framesOf(tabId), d.frameId) : [d.documentUrl, ...(d.frameAncestors || []).map((a) => a.url)].filter((u) => /^https?:/i.test(u || ''));
    await film(tabId, chain, { url: d.url, referer: head.referer || '', origin: head.origin || '', ua: head.ua || navigator.userAgent, hls, size });
  }, media, ['responseHeaders']);
}

/** Program wyłączony: przestaję czekać na filmy na wszystkich kartach. */
function rest() { for (const w of [...watched.values()]) w.stop(); }

browser.tabs.onRemoved.addListener((id) => { tabs.delete(id); if (watched.has(id)) watched.get(id).stop(); });
browser.tabs.onUpdated.addListener((id, info, tab) => {
  if (!tabs.has(id)) return; // tej karty nikt nie skanował
  if (info.status) badge(id);
  // tytuł strony przychodzi później niż link; po przejściu na inny odcinek starych pozycji już nie ruszam
  if (info.title) for (const it of tabs.get(id).values()) if (it.page === bare(tab.url)) it.title = info.title;
});

// ------------------------------------------------------------- aplikacja
async function app(where, body) {
  try {
    const r = await fetch(APP + where, { method: body ? 'POST' : 'GET', headers: { 'X-MegaBypass': '1' }, body: body && JSON.stringify(body), cache: 'no-store' });
    return await r.json();
  } catch (e) {
    return { ok: false, off: true, error: 'MegaBypass nie działa. Włącz program i spróbuj jeszcze raz.' };
  }
}

async function send(tabId, keys) {
  const list = keys.map((k) => bag(tabId).get(k)).filter(Boolean);
  // ile różnych odtwarzaczy jest teraz na stronie: gdy jeden, aplikacja wie, że to inny link do tego samego odcinka
  const frames = await framesOf(tabId);
  const single = frames.length > 0 && new Set(frames.map((f) => siteOf(f.url)).filter(Boolean).map((s) => s.key)).size <= 1;
  const r = await app('/add', { items: list.map((i) => ({ url: i.url, title: i.title, page: i.page, single: single && list.length === 1, stream: i.stream })) });
  if (r.ok) list.forEach((i) => { i.sent = true; });
  return r;
}

// ------------------------------------------------------------- pobieranie dla aplikacji
// Niektóre serwery (Lulustream) wpuszczają tylko przeglądarkę. Aplikacja mówi, czego potrzebuje, a ja to otwieram
// jak zwykłą stronę (bez ciasteczek i logowań) i oddaję jej treść.
const HOME = /^(?:localhost|127\.|10\.|192\.168\.|169\.254\.|172\.(?:1[6-9]|2\d|3[01])\.|0\.|\[)|\.(?:local|lan|home)$/i;

async function work(job) {
  let r = { status: 0, url: job.url, type: '', body: '' };
  try {
    const u = new URL(job.url);
    if (!/^https?:$/.test(u.protocol) || HOME.test(u.hostname)) throw new Error('adres z sieci domowej');
    const res = await fetch(job.url, { credentials: 'omit', cache: 'no-store', headers: job.range ? { Range: job.range } : {}, signal: AbortSignal.timeout(110000) });
    r = { status: res.status, url: res.url, type: res.headers.get('content-type') || '', body: await res.arrayBuffer() };
  } catch (e) { /* status 0 = nie udało się połączyć */ }
  try {
    await fetch(`${APP}/work/${job.id}`, { method: 'POST', body: r.body,
      headers: { 'X-MegaBypass': '1', 'X-Status': String(r.status), 'X-Url': encodeURIComponent(r.url), 'X-Type': encodeURIComponent(r.type) } });
  } catch (e) { /* aplikacja już wyłączona */ }
}

/** Nazwa przeglądarki, żeby aplikacja mogła napisać, gdzie widzi rozszerzenie. */
async function whoAmI() {
  try { if (browser.runtime.getBrowserInfo) return (await browser.runtime.getBrowserInfo()).name; } catch (e) { /* Chrome tego nie ma */ }
  const names = ((navigator.userAgentData || {}).brands || []).map((b) => b.brand);
  if (/Vivaldi/.test(navigator.userAgent)) return 'Vivaldi';
  return ['Brave', 'Opera', 'Microsoft Edge', 'Google Chrome'].find((n) => names.includes(n)) || '';
}

// Zen i Firefox aktualizują rozszerzenie same (update_url w manifeście). W Chrome i pochodnych nowe pliki podmienia
// na dysku aktualizacja programu, więc wystarczy się przeładować. Dopiero gdy widzę je drugi raz: kopiowanie musi się skończyć.
let freshAt = 0, freshSeen = '';
async function freshen() {
  if (!CHROME || Date.now() - freshAt < 60000) return;
  freshAt = Date.now();
  try {
    const num = (v) => String(v).split('.').reduce((s, n) => s * 1000 + Number(n), 0);
    const v = (await (await fetch(chrome.runtime.getURL('manifest.json'), { cache: 'no-store' })).json()).version;
    if (!(num(v) > num(chrome.runtime.getManifest().version))) { freshSeen = ''; return; }
    if (freshSeen === v) chrome.runtime.reload();
    freshSeen = v;
  } catch (e) { /* pliki właśnie się podmieniają */ }
}

(async () => {
  const me = { 'X-MegaBypass': '1', 'X-Version': browser.runtime.getManifest().version, 'X-Browser': (await whoAmI()).replace('Microsoft ', '').replace('Google ', '') };
  for (;;) {
    freshen();
    let wait = 10000; // aplikacja wyłączona: zaglądam co 10 s
    try {
      const r = await fetch(APP + '/work', { headers: me, cache: 'no-store' }); // odpowiada po ok. 20 s albo gdy coś jest
      if (r.ok) { (await r.json()).work.forEach(work); wait = 0; }
    } catch (e) { rest(); }
    if (wait) await new Promise((res) => setTimeout(res, wait));
  }
})();
