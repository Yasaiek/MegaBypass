// MegaBypass by Yasaiek – języki. Kluczem jest polski tekst, tłumaczenia leżą w folderze jezyki (jeden plik na język).
// {0}, {1}… w kluczu to miejsca na wartości; one też są tłumaczone. Czego nie ma w słowniku (ścieżki, nazwy), zostaje bez zmian.
const LANGS = { pl: 'Polski', en: 'English', de: 'Deutsch', fr: 'Français', es: 'Español', it: 'Italiano', pt: 'Português', ru: 'Русский', uk: 'Українська', tr: 'Türkçe', ja: '日本語', zh: '简体中文' };
let LANG = 'pl';
let DICT = {};
let RULES = [];
const tCache = new Map();

function setLang(code, dict) {
  LANG = LANGS[code] ? code : 'pl';
  DICT = LANG === 'pl' ? {} : dict || {};
  tCache.clear();
  RULES = Object.keys(DICT).filter((k) => /\{\d\}/.test(k)).sort((a, b) => b.replace(/\{\d\}/g, '').length - a.replace(/\{\d\}/g, '').length)
    .map((k) => ({ rx: new RegExp('^' + k.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replace(/\{\d\}/g, '(.+?)') + '$', 's'), order: [...k.matchAll(/\{(\d)\}/g)].map((m) => Number(m[1])), to: DICT[k], lead: k.startsWith('{0}') }));
  document.documentElement.lang = LANG;
  for (const e of document.querySelectorAll('[data-t]')) { if (e.dataset.pl === undefined) e.dataset.pl = e.textContent; e.textContent = T(e.dataset.pl); }
  for (const [sel, attr] of [['[data-tp]', 'placeholder'], ['[data-tt]', 'title'], ['[data-ta]', 'aria-label']]) {
    for (const e of document.querySelectorAll(sel)) { const k = 'pl' + attr.replace(/\W/g, ''); if (e.dataset[k] === undefined) e.dataset[k] = e.getAttribute(attr); e.setAttribute(attr, T(e.dataset[k])); }
  }
}

function T(text) {
  const s = String(text ?? '');
  if (LANG === 'pl' || !/[\p{L}]/u.test(s)) return s;
  let out = tCache.get(s);
  if (out !== undefined) return out;
  out = find(s);
  if (tCache.size > 3000) tCache.clear();
  tCache.set(s, out);
  return out;
}
function find(s) {
  if (DICT[s] !== undefined) return DICT[s];
  for (const r of RULES) {
    const m = s.match(r.rx);
    if (!m || (r.lead && / — | · /.test(m[1]))) continue; // sklejone zdanie: tłumaczę je po kawałku, niżej
    const val = {};
    r.order.forEach((n, i) => { val[n] = T(m[i + 1]); });
    return r.to.replace(/\{(\d)\}/g, (_x, n) => val[n] ?? '');
  }
  // zdania sklejone z kawałków: "a · b", "a → b", "a — b", "Strona: powód"
  for (const sep of [' · ', ' → ', ' — ']) if (s.includes(sep)) return s.split(sep).map(T).join(sep);
  const m = s.match(/^([^:\n]{1,60}): (.+)$/s);
  if (m && !/^https?$/.test(m[1])) return T(m[1]) + (LANG === 'fr' ? ' : ' : ': ') + T(m[2]);
  return s;
}
