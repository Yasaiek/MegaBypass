// MegaBypass by Yasaiek – okienko pod przyciskiem w przeglądarce.
if (typeof browser === 'undefined') globalThis.browser = chrome;
const $ = (id) => document.getElementById(id);
const ask = (m) => browser.runtime.sendMessage(m);
let tabId = null;
let all = false; // pokazuj też zwykłe linki ze strony
let last = '';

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
  const items = await ask({ kind: 'list', tabId });
  const sig = JSON.stringify([all, items.map((i) => [i.key, !!i.stream, i.sent, i.title])]);
  if (sig === last) return; // bez zmian nie przerysowuję, żeby przycisk nie uciekał spod myszy
  last = sig;
  const main = items.filter((i) => i.frame || i.stream);
  const rest = items.filter((i) => !main.includes(i));
  const show = all || !main.length ? [...main, ...rest] : main;
  $('list').replaceChildren(...show.map(row));
  $('empty').hidden = show.length > 0;
  $('more').hidden = show.length === items.length;
  $('more').textContent = T(`Pokaż też linki ze strony (${rest.length})`);
}

async function ping() {
  const r = await ask({ kind: 'ping' });
  $('app').textContent = T(r.ok ? 'program działa' : 'program wyłączony');
  $('app').className = r.ok ? 'on' : 'off';
}

(async () => {
  const code = (navigator.language || 'en').slice(0, 2);
  setLang(LANGS[code] ? code : 'en', (globalThis.MB_TEXTS || {})[LANGS[code] ? code : 'en']);
  const forced = Number(new URLSearchParams(location.search).get('tab')); // otwarte jako zwykła karta
  tabId = forced || (await browser.tabs.query({ active: true, currentWindow: true }))[0].id;
  $('more').onclick = () => { all = true; paint(); };
  ping();
  await paint();
  setInterval(paint, 1000);
  setInterval(ping, 3000);
})();
