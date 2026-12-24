// MegaBypass by Yasaiek – szuka na stronie linków do filmów i mega (także w ramkach i w atrybutach, których nie widać).
(() => {
  const api = globalThis.browser || chrome;
  const ATTRS = ['href', 'src', 'data-src', 'data-url', 'data-link', 'data-href', 'data-video', 'data-embed', 'data-iframe', 'value'];
  const SEL = ATTRS.map((a) => (a === 'href' ? 'a[href]' : a === 'src' ? 'iframe[src],embed[src]' : a === 'value' ? 'option[value],input[value]' : `[${a}]`)).join(',');
  const seen = new Set();
  let timer = null;

  let watch = null;
  const scan = () => {
    timer = null;
    if (!(api.runtime && api.runtime.id)) { if (watch) watch.disconnect(); return; } // rozszerzenie właśnie się zaktualizowało: nową wersję wczyta odświeżenie strony
    const found = [];
    for (const el of document.querySelectorAll(SEL)) {
      for (const a of ATTRS) {
        let v = el.getAttribute(a);
        if (!v || v.length > 3000 || !/[./]/.test(v)) continue;
        if (v.startsWith('//')) v = location.protocol + v;
        if (!/^https?:\/\//i.test(v)) continue;
        v = MB.plain(v.trim());
        if (seen.has(v) || !(MB.isMega(v) || MB.isVideo(v)) || (el.tagName === 'A' && MB.isOwn(v))) continue; // polecane filmy z YouTube itp. to nie to, co jest na stronie
        seen.add(v);
        found.push({ url: v, frame: el.tagName === 'IFRAME' });
      }
    }
    if (found.length) Promise.resolve(api.runtime.sendMessage({ kind: 'found', list: found.slice(0, 200) })).catch(() => {});
  };
  scan();
  watch = new MutationObserver(() => { if (!timer) timer = setTimeout(scan, 700); });
  watch.observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ATTRS });
})();
