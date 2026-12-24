// MegaBypass by Yasaiek – motywy. Palety jak w Looreku i Orbeku, plus własna.
// acc = akcent, g1/g2 = dwa końce gradientu, on = tekst na akcencie, bg/card = tła (rgb)
const THEMES = {
  megabypass: { acc: '176,156,255', g1: '139,92,246', g2: '34,211,238', on: '#120a2a', bg: [14, 14, 18], card: [24, 24, 31] },
  loorek: { acc: '76,195,255', g1: '54,179,255', g2: '138,99,255', on: '#00232f', bg: [10, 11, 18], card: [19, 22, 34] },
  aurora: { acc: '80,232,180', g1: '40,206,168', g2: '92,140,255', on: '#002a1e', bg: [7, 11, 16], card: [15, 24, 32] },
  sunset: { acc: '255,154,98', g1: '255,118,86', g2: '226,78,160', on: '#2e1200', bg: [10, 10, 18], card: [24, 20, 34] },
  sakura: { acc: '255,150,196', g1: '255,118,176', g2: '178,140,255', on: '#33061a', bg: [11, 10, 18], card: [25, 20, 34] },
  ocean: { acc: '70,170,255', g1: '32,138,255', g2: '40,212,212', on: '#001833', bg: [6, 11, 18], card: [14, 24, 38] },
  forest: { acc: '140,215,100', g1: '86,186,92', g2: '222,188,80', on: '#0f2600', bg: [8, 11, 15], card: [16, 24, 30] },
  cherry: { acc: '255,120,130', g1: '232,62,84', g2: '255,140,90', on: '#2d0006', bg: [14, 9, 12], card: [30, 19, 25] },
  autumn: { acc: '255,176,72', g1: '240,128,48', g2: '208,78,60', on: '#2e1800', bg: [10, 10, 17], card: [23, 21, 33] },
  winter: { acc: '170,218,255', g1: '118,188,255', g2: '188,168,255', on: '#0a2236', bg: [9, 12, 18], card: [19, 25, 36] },
  swieta: { acc: '255,206,122', g1: '214,46,60', g2: '242,158,62', on: '#2e0a06', bg: [8, 14, 12], card: [18, 29, 26] },
  choinka: { acc: '132,226,160', g1: '26,146,92', g2: '226,178,72', on: '#04260f', bg: [15, 9, 11], card: [31, 19, 23] },
  graphite: { acc: '222,226,236', g1: '150,160,188', g2: '108,118,158', on: '#10131c', bg: [8, 8, 10], card: [20, 20, 24] },
};
const THEME_NAMES = { auto: 'Auto (pora roku)', megabypass: 'MegaBypass', loorek: 'Loorek', aurora: 'Zorza', sunset: 'Zachód słońca', sakura: 'Sakura',
  ocean: 'Ocean', forest: 'Las', cherry: 'Wiśnia', autumn: 'Jesień', winter: 'Zima', swieta: 'Święta', choinka: 'Choinka', graphite: 'Grafit' };
let theme = 'megabypass';
let deco = true; // ozdoby świąteczne
const isXmas = (d = new Date()) => d.getMonth() === 11 || (d.getMonth() === 0 && d.getDate() <= 6);

/** Lampki u góry i śnieg za kartami. Śnieg przesuwa karta graficzna, a lampki to jedna zmiana klasy na sekundę, więc nie zwalniają okna. */
function paintDeco() {
  if (!document.body) return;
  const on = deco && (isXmas() || theme === 'swieta' || theme === 'choinka');
  let box = document.getElementById('xmas');
  if (!on) { if (box) box.remove(); return; }
  if (box) return;
  box = document.createElement('div');
  box.id = 'xmas';
  box.setAttribute('aria-hidden', 'true');
  for (const c of ['snow far', 'snow near', 'wire', 'bulbs a', 'bulbs b']) box.append(Object.assign(document.createElement('i'), { className: c }));
  document.body.append(box);
}
setInterval(() => {
  const box = document.getElementById('xmas');
  if (!box || document.hidden) return;
  const live = document.hasFocus() && !document.body.classList.contains('calm'); // okno w tle nie zajmuje karty graficznej
  box.classList.toggle('still', !live);
  if (live) box.classList.toggle('blink');
}, 1000);

function applyTheme(name) {
  if (name) theme = name === 'auto' || THEMES[name] ? name : 'megabypass';
  const m = new Date().getMonth();
  const t = THEMES[theme] || THEMES[isXmas() ? 'swieta' : m === 11 || m < 2 ? 'winter' : m < 5 ? 'sakura' : m < 8 ? 'forest' : 'autumn'];
  const s = document.documentElement.style;
  const shade = (k) => `rgb(${t.card.map((x) => Math.round(x * k)).join(',')})`;
  const vars = { '--acc-rgb': t.acc, '--g1-rgb': t.g1, '--g2-rgb': t.g2, '--on': t.on, '--bg': `rgb(${t.bg})`, '--side': `rgb(${t.bg.map((x) => Math.round(x * 0.72))})`,
    '--card': shade(1), '--card2': shade(1.3), '--card3': shade(1.65), '--line': shade(1.75) };
  for (const k in vars) s.setProperty(k, vars[k]);
  paintDeco();
}

/** Kafelki motywów; pick(nazwa) po wyborze. */
function paintThemes(box, pick) {
  box.textContent = '';
  for (const k of Object.keys(THEME_NAMES)) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'thm' + (k === theme ? ' on' : '');
    b.setAttribute('aria-pressed', String(k === theme));
    const i = document.createElement('i');
    i.style.background = k === 'auto' ? 'conic-gradient(rgb(170,218,255) 0 25%, rgb(255,150,196) 0 50%, rgb(140,215,100) 0 75%, rgb(255,176,72) 0)'
      : `linear-gradient(135deg, rgb(${THEMES[k].g1}), rgb(${THEMES[k].g2}))`;
    b.append(i, T(THEME_NAMES[k]));
    b.addEventListener('click', () => { applyTheme(k); paintThemes(box, pick); pick(k); });
    box.append(b);
  }
}
applyTheme();
setInterval(() => { if (theme === 'auto') applyTheme(); }, 3600000);
