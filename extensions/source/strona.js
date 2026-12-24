// MegaBypass by Yasaiek – uruchamiane w ramce strony tylko po kliknięciu ikony rozszerzenia. Raz zbiera adresy i kończy pracę.
(() => {
  const ATTRS = ['href', 'src', 'data-src', 'data-url', 'data-link', 'data-href', 'data-video', 'data-embed', 'data-iframe', 'value'];
  const SEL = ATTRS.map((a) => (a === 'href' ? 'a[href]' : a === 'src' ? 'iframe[src],embed[src]' : a === 'value' ? 'option[value],input[value]' : `[${a}]`)).join(',');
  const links = new Map(); // adres → { url, frame: osadzony, a: tylko zwykły link }
  for (const el of document.querySelectorAll(SEL)) {
    for (const at of ATTRS) {
      let v = el.getAttribute(at);
      if (!v || v.length > 3000 || !/[./]/.test(v)) continue;
      v = v.trim();
      if (v.startsWith('//')) v = location.protocol + v;
      if (!/^https?:\/\//i.test(v)) continue;
      const l = links.get(v) || { url: v, frame: false, a: true };
      if (el.tagName === 'IFRAME') l.frame = true;
      if (el.tagName !== 'A') l.a = false;
      if (links.size < 20000) links.set(v, l);
    }
  }

  // filmy, które strona już wczytała: przeglądarka pamięta adresy, a odtwarzacz ma swój w currentSrc
  const films = new Map();
  const file = (u) => u.split('#')[0].split('?')[0];
  for (const e of performance.getEntriesByType('resource')) {
    const f = file(e.name), hls = /\.m3u8$/i.test(f) || /\/(?:master|playlist|index)\.txt$/i.test(f) || /mpegurl/i.test(e.contentType || '');
    if (hls && /^https?:/i.test(f) && films.size < 50 && !films.has(f)) films.set(f, { url: e.name, hls });
  }
  for (const v of document.querySelectorAll('video')) {
    const u = v.currentSrc || '';
    if (/^https?:/i.test(u) && !(v.duration < 5) && !films.has(file(u))) films.set(file(u), { url: u, hls: /\.m3u8$/i.test(file(u)) });
  }
  return { links: [...links.values()], films: [...films.values()] };
})();
