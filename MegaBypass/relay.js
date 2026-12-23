// MegaBypass by Yasaiek – przekazuje wynik ze strony bypass.city do panelu
// (w rozszerzeniu wiadomością, w aplikacji przez kolejkę window.__mbq).
(() => {
  if (window.__sowkaRelay) return;
  window.__sowkaRelay = true;

  const TAG = 'sowka-megabypass';
  const MEGA_RE = /https?:\/\/mega(?:\.co)?\.nz\/(?:#F?!|file\/|folder\/)[^\s"'<>\\]+/gi;
  const URL_RE = /https?:\/\/[^\s"'<>\\]+/gi;
  const hasExt = typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.id;
  let alive = true;

  // Karta otwarta przez MegaBypass (ma ?redirect=) – włącz na stronie "auto redirect",
  // żeby po captchy sama przeszła na gotowy link.
  try {
    if (/[?&]redirect=/.test(location.search)) localStorage.setItem('is-set-auto-redirect', 'true');
  } catch (e) {}

  const forward = (kind, data) => {
    if (!alive) return;
    if (!hasExt) {
      (window.__mbq = window.__mbq || []).push({ kind, data });
      return;
    }
    try {
      const p = chrome.runtime.sendMessage({ mb: 1, kind, data });
      if (p && p.catch) p.catch(() => {});
    } catch (e) {
      alive = false; // rozszerzenie przeładowane – ta karta już nic nie wyśle
    }
  };

  window.addEventListener('message', (ev) => {
    if (ev.source !== window || !ev.data || ev.data.source !== TAG) return;
    forward(ev.data.kind, ev.data.data);
  });

  let lastState = '';
  let lastDom = '';
  let failedSent = false;

  const tick = () => {
    if (!alive || !document.body) return;
    const main = document.querySelector('main') || document.body;
    const text = main.innerText || '';

    const state = /solve the captcha/i.test(text) ? 'captcha' : 'working';
    if (state !== lastState) {
      lastState = state;
      forward('state', { state });
    }

    if (!failedSent && /bypass failed/i.test(document.title)) {
      failedSent = true;
      const alert = main.querySelector('[role="alert"]');
      forward('failed', { text: ((alert && alert.innerText) || 'Bypass failed').slice(0, 300) });
    }

    // wynik widoczny na stronie (także linki wyciągnięte z pasty)
    const done = !!(document.getElementById('open-bypassed-link') || document.getElementById('copy-link')
      || document.getElementById('new-link'));
    if (done) {
      const mega = new Set();
      const urls = new Set();
      const take = (s) => {
        (String(s).match(MEGA_RE) || []).forEach((m) => mega.add(m));
        (String(s).match(URL_RE) || []).forEach((u) => { if (!/(\.\.\.|…)$/.test(u)) urls.add(u.replace(/[),.;\]]+$/, '')); });
      };
      main.querySelectorAll('a[href]').forEach((a) => take(a.href));
      main.querySelectorAll('input, textarea').forEach((e) => take(e.value));
      take(text);
      const sig = [...mega].sort().join('\n') + '|' + urls.size;
      if (sig !== lastDom) {
        lastDom = sig;
        forward('dom', { mega: [...mega], urls: [...urls].slice(0, 300), done: true });
      }
    }
  };

  setInterval(tick, 700);
})();
