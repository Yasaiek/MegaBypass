// MegaBypass by Yasaiek – rozszerzenie do przeglądarki (Firefox, Zen, Chrome, Edge i pochodne). Dla każdej karty pamięta złapane linki i filmy.
// Niczego na stronach nie zmienia ani nie blokuje: tylko patrzy, jakie adresy przeglądarka i tak otwiera.
// Chrome: te same polecenia są pod inną nazwą, a tło usypia po chwili bezczynności, więc co 20 s daję znak życia.
const CHROME = typeof importScripts === 'function'; // nowe Chrome też ma już obiekt "browser", więc po nim nie poznam
if (typeof browser === 'undefined') globalThis.browser = chrome;
if (CHROME) { importScripts('hosty.js', 'core.js'); setInterval(() => chrome.runtime.getPlatformInfo(() => {}), 20000); }
const BUTTON = browser.browserAction || browser.action;
const APP = 'http://127.0.0.1:47814'; // ten sam numer ma MegaBypass.pyw (LINK_PORT)
const MAX = 60;                       // tyle pozycji na kartę
const MIN_FILE = 3 * 1024 * 1024;     // mniejsze pliki wideo to zwykle reklamy i zajawki
const tabs = new Map();               // karta → Map(klucz → pozycja)
const heads = new Map();              // zapytanie → nagłówki, z którymi poszło

const frames = new Map();             // Chrome nie podaje adresu ramki, więc pamiętam: "karta:ramka" → { url, parent }
function frameChain(tabId, id) {
  const out = [];
  for (let n = 0; n < 10 && id >= 0; n++) {
    const f = frames.get(`${tabId}:${id}`);
    if (!f) break;
    out.push(f.url);
    id = f.parent;
  }
  return out;
}
if (CHROME) {
  chrome.webNavigation.onCommitted.addListener((d) => frames.set(`${d.tabId}:${d.frameId}`, { url: d.url, parent: d.parentFrameId }));
  chrome.webNavigation.onHistoryStateUpdated.addListener((d) => frames.set(`${d.tabId}:${d.frameId}`, { url: d.url, parent: d.parentFrameId }));
}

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
    if (!data.page) it.page = bare(t.url);
    if (it.page === bare(t.url)) it.title = t.title || '';
  } catch (e) { /* karta już zamknięta */ }
}

function badge(tabId) {
  const n = [...(tabs.get(tabId) || new Map()).values()].filter((i) => i.frame || i.stream).length || (tabs.get(tabId) || new Map()).size;
  Promise.resolve(BUTTON.setBadgeText({ tabId, text: n ? String(n) : '' })).catch(() => {});
}
BUTTON.setBadgeBackgroundColor({ color: '#8b5cf6' });

// ------------------------------------------------------------- linki do stron z filmami
browser.webRequest.onBeforeRequest.addListener((d) => {
  if (d.tabId < 0) return;
  if (d.type === 'main_frame') { tabs.delete(d.tabId); badge(d.tabId); }
  // odtwarzacz ładuje się od nowa, więc stary adres filmu już się nie liczy
  for (const it of bag(d.tabId).values()) if (it.stream && it.frameUrl === bare(d.url)) it.stream = null;
  const s = siteOf(d.url);
  if (s) put(d.tabId, s.key, { url: d.url, site: s.name, play: !!s.play, stream: null, frame: true, ...(d.type === 'main_frame' ? { page: bare(d.url) } : {}) });
}, { urls: ['<all_urls>'], types: ['main_frame', 'sub_frame'] });

browser.runtime.onMessage.addListener((msg, sender, answer) => {
  const out = onMessage(msg, sender);
  if (!out) return undefined;
  if (!CHROME) return out;
  out.then(answer, () => answer({ ok: false }));
  return true; // odpowiem za chwilę
});
function onMessage(msg, sender) {
  if (msg.kind === 'found' && sender.tab) {
    for (const f of msg.list) {
      const s = siteOf(f.url);
      if (!s) continue;
      const old = bag(sender.tab.id).get(s.key);
      if (old) { old.frame = old.frame || f.frame; badge(sender.tab.id); } else put(sender.tab.id, s.key, { url: f.url, site: s.name, play: !!s.play, frame: f.frame });
    }
    return undefined;
  }
  if (msg.kind === 'list') return Promise.resolve([...(tabs.get(msg.tabId) || new Map()).values()].reverse());
  if (msg.kind === 'ping') return app('/ping');
  if (msg.kind === 'send') return send(msg.tabId, msg.keys);
  return undefined;
}

// ------------------------------------------------------------- same filmy (m3u8 / mp4)
const TYPES = { urls: ['<all_urls>'], types: ['xmlhttprequest', 'media', 'object', 'other'] };

browser.webRequest.onSendHeaders.addListener((d) => {
  if (d.tabId < 0) return;
  const get = (n) => ((d.requestHeaders || []).find((h) => h.name.toLowerCase() === n) || {}).value || '';
  heads.set(d.requestId, { referer: get('referer'), origin: get('origin'), ua: get('user-agent') });
  if (heads.size > 3000) heads.delete(heads.keys().next().value);
}, TYPES, CHROME ? ['requestHeaders', 'extraHeaders'] : ['requestHeaders']);
browser.webRequest.onErrorOccurred.addListener((d) => heads.delete(d.requestId), TYPES);

/** Karta otwarta, zanim tło wstało: ramki dopisuję od razu, pytając przeglądarkę. */
async function knowFrames(d) {
  if (!CHROME || d.tabId < 0 || (frames.has(`${d.tabId}:${d.frameId}`) && frames.has(`${d.tabId}:0`))) return;
  for (const f of (await chrome.webNavigation.getAllFrames({ tabId: d.tabId }).catch(() => null)) || []) frames.set(`${d.tabId}:${f.frameId}`, { url: f.url, parent: f.parentFrameId });
}

browser.webRequest.onHeadersReceived.addListener(async (d) => {
  const head = heads.get(d.requestId) || {};
  if (d.statusCode >= 300 && d.statusCode < 400) return; // po przekierowaniu przyjdzie jeszcze raz
  heads.delete(d.requestId);
  if (d.tabId < 0 || (d.statusCode !== 200 && d.statusCode !== 206)) return;
  const get = (n) => ((d.responseHeaders || []).find((h) => h.name.toLowerCase() === n) || {}).value || '';
  const type = get('content-type').toLowerCase();
  const file = path(d.url);
  const hls = /mpegurl/.test(type) || /\.m3u8$/i.test(file) || /\/(?:master|playlist|index)\.txt$/i.test(file);
  const size = Number((get('content-range').match(/\/(\d+)$/) || [])[1] || get('content-length') || 0);
  const video = !hls && (/^video\/(?:mp4|webm|x-matroska|quicktime)/.test(type) || (d.type === 'media' && /\.(?:mp4|webm|mkv)$/i.test(file)))
    && !/\.(?:ts|m4s)$/i.test(file) && (size >= MIN_FILE || (!size && d.type === 'media'));
  if (!hls && !video) return;

  // czyj to film: ramka ze znanej strony (albo coś, co ona osadza), inaczej strona, na której się odtwarza
  await knowFrames(d);
  const chain = (CHROME ? frameChain(d.tabId, d.frameId) : [d.documentUrl, ...(d.frameAncestors || []).map((a) => a.url)]).filter((u) => /^https?:/i.test(u || ''));
  if (!chain.length) return;
  const known = chain.map((u) => [u, siteOf(u)]).find(([, s]) => s);
  const doc = bare(chain[0]);
  const stream = { url: d.url, referer: head.referer || '', origin: head.origin || '', ua: head.ua || navigator.userAgent, hls, size };
  const b = bag(d.tabId);
  let key = known ? known[1].key : 'inne:' + doc;
  const old = b.get(key) && b.get(key).stream;
  if (old && path(old.url) !== path(d.url)) {
    // pierwszy m3u8 to lista jakości, następne to już pojedyncze jakości tego samego filmu
    if (old.hls && hls && folder(d.url).startsWith(folder(old.url))) return;
    if (known) { if (old.hls || !hls) return; } else key += '|' + path(d.url);
  }
  if (known) put(d.tabId, key, { url: known[0], site: known[1].name, play: !!known[1].play, stream, frameUrl: doc, frame: true, sent: false });
  else put(d.tabId, key, { url: chain[chain.length - 1], site: MB.hostOf(chain[0]), play: true, stream, frameUrl: doc, frame: true, sent: false });
}, TYPES, ['responseHeaders']);

browser.tabs.onRemoved.addListener((id) => { tabs.delete(id); for (const k of frames.keys()) if (k.startsWith(`${id}:`)) frames.delete(k); });
browser.tabs.onUpdated.addListener((id, info, tab) => {
  if (info.status) badge(id);
  // YouTube przechodzi do następnego filmu bez wczytywania strony od nowa
  if (info.url && MB.isYt(info.url)) {
    const s = siteOf(info.url);
    if (!bag(id).has(s.key)) { bag(id).clear(); put(id, s.key, { url: info.url, site: s.name, play: false, stream: null, frame: true, page: bare(info.url) }); }
  }
  // tytuł strony przychodzi później niż link; po przejściu na inny odcinek starych pozycji już nie ruszam
  if (info.title) for (const it of (tabs.get(id) || new Map()).values()) if (it.page === bare(tab.url)) it.title = info.title;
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
  let frames = [];
  try { frames = await browser.webNavigation.getAllFrames({ tabId }); } catch (e) { /* karta zamknięta */ }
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
    } catch (e) { /* nic */ }
    if (wait) await new Promise((res) => setTimeout(res, wait));
  }
})();
