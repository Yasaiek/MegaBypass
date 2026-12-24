// MegaBypass by Yasaiek – okienko pod przyciskiem w przeglądarce.
if (typeof browser === 'undefined') globalThis.browser = chrome;
const $ = (id) => document.getElementById(id);
const ask = (m) => browser.runtime.sendMessage(m);
let tabId = null;
let all = false; // pokazuj też zwykłe linki ze strony
let last = '';
let busy = true;  // trwa skanowanie
let on = null;    // czy program działa; bez niego nic nie skanuję
let closed = false; // przeglądarka nie wpuszcza na tę stronę

function say(text, err) { $('msg').hidden = !text; $('msg').textContent = T(text || ''); $('msg').className = err ? 'err' : ''; }

function info(it) {
  const s = it.stream;
  if (s) return `${T('film złapany')}${s.hls ? '' : ` · mp4${s.size ? ` ${Math.round(s.size / 1048576)} MB` : ''}`} · ${it.title || it.url}`;
  return it.play ? T('puść film, żeby go złapać') : `${T('link')} · ${it.title || it.url}`;
}

function row(it) {
  const li = document.createElement('li');
  const mk = (tag, cls, text) => { const e = document.createElement(tag); e.className = cls; e.textContent = T(text); li.append(e); return e; };
  mk('div', 'name', it.site);
  const copy = mk('button', 'copy', 'Kopiuj');
  const send = mk('button', 'send' + (it.sent ? ' done' : ''), it.sent ? 'Wysłane' : 'Pobierz');
  mk('div', 'info', info(it)).title = it.url;
  copy.title = it.url;
  copy.onclick = async () => { await navigator.clipboard.writeText(it.url); copy.textContent = T('Skopiowane'); setTimeout(() => { copy.textContent = T('Kopiuj'); }, 1200); };
  send.disabled = it.play && !it.stream;
  send.onclick = async () => {
    send.disabled = true;
    const r = await ask({ kind: 'send', tabId, keys: [it.key] });
    say(r.ok ? `${it.site}: wysłane do MegaBypass` : r.error || 'nie udało się', !r.ok);
    last = '';
    paint();
  };
  return li;
}

async function paint() {
  if (busy || !on) return;
  const items = await ask({ kind: 'list', tabId });
  if (busy || !on) return;
  const sig = JSON.stringify([all, closed, items.map((i) => [i.key, !!i.stream, i.sent, i.title])]);
  if (sig === last) return; // bez zmian nie przerysowuję, żeby przycisk nie uciekał spod myszy
  last = sig;
  const main = items.filter((i) => i.frame || i.stream);
  const rest = items.filter((i) => !main.includes(i));
  const rows = all || !main.length ? [...main, ...rest] : main;
  $('list').replaceChildren(...rows.map(row));
  $('state').textContent = T(closed && !items.length ? 'Tej strony przeglądarka nie pozwala skanować.' : `Znaleziono: ${items.length}`);
  $('empty').hidden = closed || rows.length > 0;
  $('more').hidden = rows.length === items.length;
  $('more').textContent = T(`Pokaż też linki ze strony (${rest.length})`);
}

/** Skan rusza po otwarciu okienka i po kliknięciu „Skanuj jeszcze raz”. */
async function scan() {
  busy = true;
  $('scan').hidden = false;
  $('scan').className = 'busy';
  $('again').disabled = true;
  $('state').textContent = T('Skanuję stronę…');
  // skan trwa ułamek sekundy, więc pasek zostaje chwilę, żeby było widać, że coś się dzieje
  const [r] = await Promise.all([ask({ kind: 'scan', tabId }), new Promise((ok) => setTimeout(ok, 400))]);
  busy = false;
  if (r && r.off) { show(false); return; }
  closed = !(r && r.ok);
  $('scan').className = '';
  $('again').disabled = false;
  last = '';
  await paint();
}

async function ping() {
  const r = await ask({ kind: 'ping' });
  version(r.ext);
  show(r.ok);
}

/** Na dole: jaka wersja rozszerzenia działa i jaka powinna. To drugie wie program, więc bez niego widać tylko pierwszą. */
const HAVE = browser.runtime.getManifest();
const num = (v) => String(v).split('.').reduce((s, n) => s * 1000 + Number(n), 0);
function version(want) {
  const known = /^\d+(\.\d+){1,3}$/.test(want || ''), old = known && num(want) > num(HAVE.version);
  $('ver').textContent = !known ? `v${HAVE.version}` : T(old ? `Rozszerzenie: masz wersję ${HAVE.version}, a powinna być ${want}` : `Rozszerzenie: wersja ${HAVE.version}, wszystko się zgadza`);
  $('ver').parentNode.className = old ? 'old' : '';
  $('upd').hidden = !old;
  $('how').hidden = !old || !GECKO;
}
/** Chrome i pochodne: nowe pliki są już na dysku. Zen i Firefox nie pozwalają rozszerzeniu się zaktualizować, więc podaję adres do wklejenia. */
const GECKO = !!(HAVE.browser_specific_settings || {}).gecko;
const label = () => { $('upd').textContent = GECKO ? `${T('Kopiuj')} about:addons` : T('Odśwież rozszerzenie'); };
$('upd').onclick = async () => {
  if (!GECKO) { browser.runtime.reload(); return; }
  await navigator.clipboard.writeText('about:addons');
  $('upd').textContent = T('Skopiowane');
  setTimeout(label, 1200);
};

function show(ok) {
  if (on === ok) return;
  on = ok;
  $('app').textContent = T(ok ? 'program działa' : 'program wyłączony');
  $('app').className = ok ? 'on' : 'off';
  $('off').hidden = ok;
  if (ok) { scan(); return; } // program właśnie ruszył albo działał od początku
  for (const id of ['scan', 'empty', 'more']) $(id).hidden = true;
  $('list').replaceChildren();
  last = '';
}

(async () => {
  const code = (navigator.language || 'en').slice(0, 2);
  setLang(LANGS[code] ? code : 'en', (globalThis.MB_TEXTS || {})[LANGS[code] ? code : 'en']);
  const forced = Number(new URLSearchParams(location.search).get('tab')); // otwarte jako zwykła karta
  tabId = forced || (await browser.tabs.query({ active: true, currentWindow: true }))[0].id;
  $('more').onclick = () => { all = true; paint(); };
  $('again').onclick = scan;
  label();
  version();
  await ping();
  setInterval(paint, 1000);
  setInterval(ping, 3000);
})();
