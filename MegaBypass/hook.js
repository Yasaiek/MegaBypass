// MegaBypass by Yasaiek – działa w kontekście strony bypass.city.
// Niczego na stronie nie zmienia: tylko podgląda odpowiedź z gotowym linkiem
// (tę samą, którą strona pokazuje pod przyciskiem "Open bypassed Link").
(() => {
  if (window.__sowkaMegaBypass) return;
  window.__sowkaMegaBypass = true;

  const TAG = 'sowka-megabypass';
  const send = (kind, data) => {
    try { window.postMessage({ source: TAG, kind, data }, location.origin); } catch (e) {}
  };

  const wanted = (u) => {
    try {
      const p = new URL(u, location.href).pathname;
      return /\/bypass\/?$/.test(p) || /\/long-lived\/[^/]+\/status\/?$/.test(p);
    } catch (e) { return false; }
  };

  // 1) odpowiedź API strony
  const origFetch = window.fetch;
  if (typeof origFetch === 'function') {
    window.fetch = function (...args) {
      const p = origFetch.apply(this, args);
      try {
        const req = args[0];
        const url = typeof req === 'string' ? req : (req && req.url) || String(req);
        if (wanted(url)) {
          p.then((r) => r.clone().text())
            .then((t) => { if (t && t.length < 3e6) send('api', { url, body: t }); })
            .catch(() => {});
        }
      } catch (e) {}
      return p;
    };
  }

  // 2) zapas: link zapisany w przycisku wyniku
  let propSent = false;
  const probe = () => {
    if (propSent) return;
    const el = document.getElementById('open-bypassed-link') || document.getElementById('copy-link');
    if (!el) return;
    const key = Object.keys(el).find((k) => k.startsWith('__reactFiber$'));
    let f = key && el[key];
    let n = 0;
    while (f && n++ < 30) {
      const mp = f.memoizedProps;
      if (mp && typeof mp === 'object') {
        if (mp.data && typeof mp.data === 'object' && typeof mp.data.data === 'string') {
          let body = '';
          try { body = JSON.stringify(mp.data); } catch (e) {}
          propSent = true;
          send('prop', { url: mp.data.data, body });
          return;
        }
        if (el.id === 'open-bypassed-link' && typeof mp.url === 'string' && /^https?:/i.test(mp.url)) {
          propSent = true;
          send('prop', { url: mp.url, body: '' });
          return;
        }
      }
      f = f.return;
    }
  };
  setInterval(probe, 700);
})();
