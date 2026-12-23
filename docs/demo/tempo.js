'use strict';
/* Zwierzak na dole menu pokazuje prędkość pobierania: ślimak, żółw, królik, gepard, rakieta.
   Im szybciej leci pobieranie, tym szybciej biegnie. Wyłączone animacje = stoi w miejscu. */
const Tempo = (() => {
  const M = 1048576;
  // [od ilu bajtów/s, nazwa, najwolniejszy i najszybszy krok w sekundach, przesuw ziemi]
  const LEVELS = [[0, 'Ślimak', 2.6, 1.5, 9], [M, 'Żółw', 1.3, 0.8, 5], [4 * M, 'Królik', 0.85, 0.55, 2.2], [12 * M, 'Gepard', 0.5, 0.3, 1.1], [35 * M, 'Rakieta', 0.3, 0.14, 0.7]];
  const leg = (x, y, h, w, c, late) => `<rect class="leg${late ? ' late' : ''}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${w / 2}" fill="${c}"/>`;
  const ART = [
    '<g class="crawl"><path d="M28 54c5-1 9-6 20-6h28c8 0 7-15 14-15 8 0 9 9 5 15-3 5-8 6-14 6z" fill="#f0cda2"/><path d="M28 54c14-3 40-3 60-3l-7 3z" fill="#cfa06d"/><path d="M89 35l-3-12M95 35l3-12" stroke="#f0cda2" stroke-width="2.4" stroke-linecap="round"/><circle cx="86" cy="22" r="2.6" fill="#2b2118"/><circle cx="98" cy="22" r="2.6" fill="#2b2118"/><path d="M91 43q3 2.5 6 0" fill="none" stroke="#2b2118" stroke-width="1.5" stroke-linecap="round"/><circle cx="56" cy="34" r="17" fill="#d9773f"/><path d="M56 51a17 17 0 0 0 12-29 17 17 0 0 1-12 29z" fill="#b1552a"/><path d="M56 34c0-4 6-4 6 1s-7 8-11 4-3-13 5-14 14 6 13 12" fill="none" stroke="#7d3517" stroke-width="2.6" stroke-linecap="round"/></g>',
    `${leg(40, 42, 12, 8, '#4f9e4a', 1)}${leg(72, 42, 12, 8, '#4f9e4a')}<g class="bob"><path d="M32 45l-8 3 9 1z" fill="#6cc05f"/><path d="M80 44c6 0 6-12 14-12 8 0 10 6 9 9-1 5-6 6-11 6z" fill="#6cc05f"/><circle cx="97" cy="37" r="1.9" fill="#17241a"/><path d="M98 43q3 0 4-2" fill="none" stroke="#17241a" stroke-width="1.3" stroke-linecap="round"/><path d="M30 46a28 25 0 0 1 56 0z" fill="#2f8f63"/><path d="M58 21a28 25 0 0 1 28 25H66c4-10 0-19-8-25z" fill="#1f6e4b"/><path d="M58 24l9 7-3 10H52l-3-10zM49 31l-13 3M67 31l12 3M52 41l-4 5M64 41l4 5" fill="none" stroke="#8fe0ae" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/><rect x="28" y="44" width="60" height="5" rx="2.5" fill="#c9b458"/></g>${leg(34, 45, 10, 8, '#6cc05f')}${leg(78, 45, 10, 8, '#6cc05f', 1)}`,
    '<ellipse class="shade" cx="58" cy="54.5" rx="22" ry="2.5" fill="#000" opacity=".35"/><g class="hop"><g class="ears"><path d="M76 24C66 20 58 10 61 6c5-2 14 7 19 15z" fill="#d8d3e4"/><path d="M79 22C72 14 68 4 72 2c5 0 10 10 11 18z" fill="#f4f1fa"/><path d="M79 18c-4-5-7-11-6-13 3 1 6 7 7 12z" fill="#f5a9bd"/></g><circle cx="33" cy="38" r="6" fill="#fff"/><ellipse cx="53" cy="38" rx="20" ry="13" fill="#f4f1fa"/><path d="M35 44a20 13 0 0 0 37-1c-9 5-26 6-37 1z" fill="#cfc8de"/><circle cx="80" cy="28" r="10.5" fill="#f4f1fa"/><circle cx="84" cy="26" r="2" fill="#251f33"/><circle cx="90.5" cy="29" r="1.8" fill="#f08ca6"/><path class="hind" d="M40 40c-3 8-9 9-12 13 5 3 15 1 20-5 4-5-3-14-8-8z" fill="#ddd7ea"/><path class="fore" d="M66 43c3 5 8 6 12 9-4 3-12 1-16-5z" fill="#f4f1fa"/></g>',
    `${leg(38, 38, 17, 5.5, '#c98427', 1)}${leg(76, 38, 17, 5.5, '#c98427')}<g class="run"><path class="tail" d="M34 33C22 32 20 20 8 23" fill="none" stroke="#f2b04a" stroke-width="4.5" stroke-linecap="round"/><path d="M30 32c4-8 16-7 26-6s18-3 26-4c4 4 5 12 0 17-7 5-16 2-26 2s-22 4-26-3z" fill="#f2b04a"/><path d="M36 41c10 2 34 3 45-1-5 7-17 5-25 5s-15 1-20-4z" fill="#fbe3b5"/><circle cx="86" cy="15" r="3.5" fill="#c98427"/><path d="M79 25c-1-8 5-12 11-11 7 1 12 5 13 10 0 3-4 5-9 5-6 1-13 1-15-4z" fill="#f2b04a"/><path d="M95 23c4 0 7 0 8 2-1 3-6 5-10 4z" fill="#fbe3b5"/><circle cx="93" cy="20" r="1.8" fill="#2b1c08"/><path d="M94 22l1 5" stroke="#2b1c08" stroke-width="1.3" stroke-linecap="round"/><circle cx="103" cy="23.5" r="1.6" fill="#2b1c08"/><g fill="#5c3a10"><circle cx="40" cy="31" r="2"/><circle cx="48" cy="29" r="1.7"/><circle cx="46" cy="36" r="1.9"/><circle cx="56" cy="32" r="2"/><circle cx="64" cy="29" r="1.7"/><circle cx="65" cy="36" r="1.9"/><circle cx="73" cy="31" r="2"/><circle cx="37" cy="37" r="1.5"/></g></g>${leg(32, 38, 17, 5.5, '#f2b04a')}${leg(81, 37, 18, 5.5, '#f2b04a', 1)}`,
    '<g class="fly"><path class="flame" d="M34 30C22 20 14 26 2 30c12 4 20 10 32 0z" fill="#ff8a3c"/><path class="flame late" d="M34 30c-8-6-12-3-20 0 8 3 12 6 20 0z" fill="#ffe08a"/><path d="M44 21L32 9c-3 6-1 13 2 17zM44 39L32 51c-3-6-1-13 2-17z" fill="#e0445a"/><path d="M34 21c22-6 46-4 66 9-20 13-44 15-66 9-3-6-3-12 0-18z" fill="#f1f3fa"/><path d="M33 34c22 3 46 3 67-4-20 13-44 15-66 9z" fill="#b9c0d6"/><path d="M80 21.5c7 2 14 5 20 8.5-6 3.5-13 6.5-20 8.5 3-6 3-11 0-17z" fill="#e0445a"/><circle cx="64" cy="29" r="6.5" fill="#2a3350"/><circle cx="64" cy="29" r="4.6" fill="#6fd0ff"/><path d="M61 28a3.5 3.5 0 0 1 3-2.5" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/><path d="M46 27.5h-16v5h16z" fill="#e0445a"/></g>',
  ];
  let box = null, scene = null, name = null, level = -1, soft = 0;

  /** "26.4 MB/s + filmy 3.10 MB/s" → bajty na sekundę razem. */
  const parse = (t) => [...String(t || '').matchAll(/([\d.,]+)\s*([KMGT]?)i?B\/s/gi)].reduce((s, m) => s + (parseFloat(m[1].replace(',', '.')) || 0) * 1024 ** ' KMGT'.indexOf(m[2].toUpperCase() || ' '), 0);

  const make = () => {
    box = document.createElement('span');
    box.className = 'tempo';
    box.innerHTML = '<span class="sky"><i></i><i></i><i></i></span><span class="ground"></span>';
    scene = box;
    name = document.createElement('small');
    document.getElementById('pill').append(box, name);
  };
  const animal = (n, how) => {
    for (const old of scene.querySelectorAll('.pet')) {
      if (old.dataset.gone) { old.remove(); continue; }
      old.dataset.gone = 1; old.setAttribute('class', 'pet ' + (how === 'faster' ? 'behind' : 'ahead'));
      setTimeout(() => old.remove(), 900);
    }
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    s.setAttribute('viewBox', '0 0 112 60'); s.setAttribute('class', 'pet enter'); s.setAttribute('aria-hidden', 'true');
    s.innerHTML = ART[n];
    scene.append(s);
  };

  /** Prędkość w bajtach/s; 0 = nic się nie pobiera i zwierzak znika (chyba że pobieranie tylko na chwilę stanęło). */
  const show = (bps, busy) => {
    if (!bps && busy && level >= 0) bps = 1;
    const pill = document.getElementById('pill');
    pill.classList.toggle('going', bps > 0);
    if (!bps) { soft = 0; level = -1; if (box) for (const p of box.querySelectorAll('.pet')) p.remove(); return; }
    if (!box) make();
    soft = soft ? soft * 0.6 + bps * 0.4 : bps; // chwilowe skoki nie zmieniają zwierzaka co sekundę
    let n = LEVELS.length - 1;
    while (n && soft < LEVELS[n][0] * (n <= level ? 0.8 : 1)) n--;
    if (n !== level) { animal(n, n > level ? 'faster' : 'slower'); level = n; box.dataset.level = n; }
    const [from, label, slow, fast, ground] = LEVELS[n], to = n + 1 < LEVELS.length ? LEVELS[n + 1][0] : 100 * M;
    // kroki co 1/4, bo każda zmiana długości przestawia trwającą animację
    const k = Math.round(Math.min(1, Math.max(0, (soft - from) / (to - from))) * 4) / 4;
    box.style.setProperty('--step', (slow + (fast - slow) * k).toFixed(2) + 's');
    box.style.setProperty('--ground', (ground * (1.25 - k * 0.5)).toFixed(2) + 's');
    if (name.textContent !== T(label)) name.textContent = T(label);
  };
  return { show, parse, LEVELS };
})();
