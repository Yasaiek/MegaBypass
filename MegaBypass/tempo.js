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
    '<g class="rabbit"><ellipse class="shade" cx="64" cy="74" rx="26" ry="2.8" fill="#000" opacity=".3"/><g class="body"><g class="j fb" style="transform-origin:83px 50px"><path d="M79 47Q80 58 84 67q1 3.5 4.5 3.5h4q2.3-2.7-1.5-4.2Q88 58 88 48Z" fill="#927763"/></g><g class="j hb" style="transform-origin:47px 52px"><path d="M41 50Q34 60 38 66q1 5 7 5h15q3-3.5-2-5l-9-1.5Q52 58 53 52Z" fill="#927763"/></g><circle cx="29" cy="47" r="7.5" fill="#fff"/><path d="M23 50a7.5 7.5 0 0 0 12 1l-3-6z" fill="#dcd2c8"/><path d="M31 50C30 36 42 28 56 30C68 31.5 75 33 84 36C93 39 95 50 88 57C80 63 66 62.5 54 63C41 64 32 61 31 50Z" fill="#b9a08c"/><path d="M54 63C66 62.5 80 63 88 57C91 54 92.5 50.5 92.4 47C84 55 70 56.5 58 57C48 58 42 60 38 60.5C42 63 48 63.5 54 63Z" fill="#efe3d6"/><g class="j head" style="transform-origin:84px 40px"><g class="j earb" style="transform-origin:90px 20px"><path d="M87 21C78 14 70 4 73 0.5C78-2 91 9 94 18Z" fill="#927763"/></g><path d="M80 36C79 26 86 18.5 95 18.5C104 18.5 111 24 112 31C112.5 37 107 42 99 43.5C90 46 81 44 80 36Z" fill="#b9a08c"/><path d="M96 37C102 32 108 29 112 31C112.5 37 107 42 99 43.5C96 44.2 93 44.5 90 44C91 41 93 39 96 37Z" fill="#efe3d6"/><g class="j earf" style="transform-origin:93px 20px"><path d="M89 22C83 11 80-1 84.5-3C90-3.5 98 9 98 19.5Z" fill="#b9a08c"/><path d="M90.8 17C87 9.5 84.5 2.5 86 .8C89 1.5 94 10 94.5 16.5Z" fill="#f2a7b0"/></g><ellipse cx="101" cy="28.5" rx="3" ry="3.5" fill="#2a1c14"/><circle cx="102.2" cy="27" r="1.2" fill="#fff"/><path d="M110.5 29.3q3 .2 2.6 2.1q-1 1.6-2.8.9q-1-1.6.2-3z" fill="#d9707f"/><path d="M110.5 33.5Q109 36.5 105.8 35.7" fill="none" stroke="#6d5443" stroke-width="1.2" stroke-linecap="round"/><ellipse cx="98" cy="35.5" rx="3" ry="2" fill="#f2a7b0" opacity=".6"/></g><g class="j ff" style="transform-origin:78px 51px"><path d="M73 47Q73 58 77 67q1 4 5 4h4.5q2.5-3-1.5-4.5Q82 58 83 49Z" fill="#b9a08c"/><path d="M77 67q1 4 5 4h4.5q2.5-3-1.5-4.5q-1.5 1.5-8 .5z" fill="#efe3d6"/></g><g class="j hf" style="transform-origin:46px 50px"><path d="M34 51C33 40 42 36 50 38C59 40.5 60 52 54 59Q52 62 49 64.5l11 1.5q5 2 2 5.5H43q-7 0-8-6Q34 60 34 51Z" fill="#b9a08c"/><path d="M38 45Q43 38.5 50.5 41" fill="none" stroke="#d2bca9" stroke-width="2" stroke-linecap="round"/><path d="M56 56Q53.5 61 49 64.5" fill="none" stroke="#927763" stroke-width="1.6" stroke-linecap="round"/><path d="M36 66q2 5.5 7 5.5h19q3-3.5-2-5.5l-6-.8q-9 2.5-18 .8z" fill="#efe3d6"/></g></g></g>',
    '<g class="cheetah"><ellipse class="shade" cx="66" cy="74" rx="38" ry="2.6" fill="#000" opacity=".3"/><g class="body"><g class="j hb up" style="transform-origin:45px 42px"><path d="M39 39Q39.4 48.6 41.96 53H48.04Q51.4 47.5 51 39Z" fill="#cf7f1f"/><g class="j hb lo" style="transform-origin:45px 53px"><circle cx="45" cy="53" r="3.2" fill="#cf7f1f"/><path d="M41.8 53L42.76 67H47.4L48.2 53Z" fill="#cf7f1f"/><path d="M42.28 64.8h4.96q4.96 0 5.28 2.7q0 1.2-1.3 1.2H42.28q-1.4-2 0-3.9z" fill="#cf7f1f"/></g></g><g class="j fb up" style="transform-origin:90px 42px"><path d="M84.75 39Q85.1 49.2 87.34 54H92.66Q95.6 48 95.25 39Z" fill="#cf7f1f"/><g class="j fb lo" style="transform-origin:90px 54px"><circle cx="90" cy="54" r="2.8" fill="#cf7f1f"/><path d="M87.2 54L88.04 68H92.1L92.8 54Z" fill="#cf7f1f"/><path d="M87.62 65.8h4.34q4.34 0 4.62 2.7q0 1.2-1.3 1.2H87.62q-1.4-2 0-3.9z" fill="#cf7f1f"/></g></g><g class="j tail" style="transform-origin:35px 35px"><path d="M37 36C24 38 20 24 6 27" fill="none" stroke="#f3a93c" stroke-width="5" stroke-linecap="round"/><path d="M6 27l5-.8M14 27l3 1.2M21 30.5l2.5 1.8" stroke="#4a2b10" stroke-width="5" stroke-linecap="butt" fill="none"/><circle cx="6" cy="27" r="2.5" fill="#4a2b10"/></g><path d="M34 34C38 25 50 27 60 28.5C72 29 82 24 92 25C101 27 102 41 95 45C86 49 78 43.5 66 42.5C56 42 50 48 41 47C33 46 31 40 34 34Z" fill="#f3a93c"/><path d="M41 47C50 48 56 42 66 42.5C78 43.5 86 49 95 45C97 43.8 98.3 42 99 40C90 42.5 80 40 68 39.5C56 39 48 44 36 43.5C37.3 45.6 39 46.7 41 47Z" fill="#ffe9c4"/><g fill="#4a2b10"><ellipse cx="44" cy="33" rx="2.42" ry="1.78" transform="rotate(-18 44 33)"/><ellipse cx="51" cy="30.5" rx="2.07" ry="1.53" transform="rotate(-18 51 30.5)"/><ellipse cx="50" cy="37" rx="2.3" ry="1.7" transform="rotate(-18 50 37)"/><ellipse cx="58" cy="34" rx="2.53" ry="1.87" transform="rotate(-18 58 34)"/><ellipse cx="65" cy="31" rx="2.18" ry="1.61" transform="rotate(-18 65 31)"/><ellipse cx="66" cy="38" rx="2.18" ry="1.61" transform="rotate(-18 66 38)"/><ellipse cx="73" cy="34.5" rx="2.42" ry="1.78" transform="rotate(-18 73 34.5)"/><ellipse cx="80" cy="32" rx="1.95" ry="1.44" transform="rotate(-18 80 32)"/><ellipse cx="81" cy="38" rx="2.07" ry="1.53" transform="rotate(-18 81 38)"/><ellipse cx="38" cy="38" rx="2.07" ry="1.53" transform="rotate(-18 38 38)"/><ellipse cx="43" cy="40.5" rx="1.72" ry="1.27" transform="rotate(-18 43 40.5)"/><ellipse cx="88" cy="33" rx="1.72" ry="1.27" transform="rotate(-18 88 33)"/></g><g class="j head" style="transform-origin:94px 31px"><path d="M86 27C89 19 95 15 101 13L108 27C104 34 97 38 90 38Z" fill="#f3a93c"/><circle cx="98.5" cy="9.5" r="4" fill="#cf7f1f"/><circle cx="98.8" cy="10" r="2" fill="#4a2b10"/><path d="M94 17C95 9 103 6.5 110 8.5C116 10.5 118 14.5 121 17.5C123.5 20 122 24.5 117 25.5C111 27 105 28 100 26C96 24 93.5 21 94 17Z" fill="#f3a93c"/><path d="M110 19C114 16.5 118 16 121 17.5C123.5 20 122 24.5 117 25.5C113 26.5 109 27 106 26.5C107 24 107.5 21 110 19Z" fill="#ffe9c4"/><circle cx="104" cy="8.2" r="4.3" fill="#f3a93c"/><circle cx="104" cy="8.6" r="2.3" fill="#4a2b10"/><ellipse cx="111" cy="15.3" rx="2.3" ry="2.7" fill="#4a2b10"/><circle cx="111.9" cy="14.3" r=".9" fill="#fff"/><path d="M112.5 17.5Q115 20 114 24.5" fill="none" stroke="#4a2b10" stroke-width="1.5" stroke-linecap="round"/><path d="M119.3 16.6q3.2.2 2.9 2.1q-.8 1.4-2.3 1.1q-1.5-1.4-.6-3.2z" fill="#4a2b10"/><path d="M120.5 20.3Q119 23 116.5 22.3" fill="none" stroke="#4a2b10" stroke-width="1.1" stroke-linecap="round"/><g fill="#4a2b10"><circle cx="99" cy="19" r="1.2"/><circle cx="102.5" cy="22.5" r="1.2"/><circle cx="97" cy="28" r="1.4"/><circle cx="100" cy="32" r="1.3"/><circle cx="93" cy="32" r="1.4"/></g></g><g class="j hf up" style="transform-origin:41px 41px"><path d="M33.88 38Q34.35 48.2 37.39 53H44.61Q48.6 47 48.13 38Z" fill="#f3a93c"/><g class="j hf lo" style="transform-origin:41px 53px"><circle cx="41" cy="53" r="3.8" fill="#f3a93c"/><path d="M37.2 53L38.34 67H43.85L44.8 53Z" fill="#f3a93c"/><path d="M37.77 64.8h5.89q5.89 0 6.27 2.7q0 1.2-1.3 1.2H37.77q-1.4-2 0-3.9z" fill="#ffe9c4"/></g></g><g class="j ff up" style="transform-origin:94px 41px"><path d="M88.38 38Q88.75 48.2 91.15 53H96.85Q100 47 99.63 38Z" fill="#f3a93c"/><g class="j ff lo" style="transform-origin:94px 53px"><circle cx="94" cy="53" r="3" fill="#f3a93c"/><path d="M91 53L91.9 67.5H96.25L97 53Z" fill="#f3a93c"/><path d="M91.45 65.3h4.65q4.65 0 4.95 2.7q0 1.2-1.3 1.2H91.45q-1.4-2 0-3.9z" fill="#ffe9c4"/></g></g></g></g>',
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
  const draw = (n) => {
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), big = n === 2 || n === 3; // królik i gepard mają większe rysunki
    s.setAttribute('viewBox', big ? '-2 -8 130 86' : '0 0 112 60');
    s.setAttribute('class', 'pet enter' + (big ? ' big' : ''));
    s.setAttribute('aria-hidden', 'true');
    s.innerHTML = ART[n];
    return s;
  };
  /** Osobna, stale biegnąca scenka z jednym zwierzakiem (na stronę programu). */
  const demo = (n) => {
    const b = document.createElement('span'), [, , slow, fast, ground] = LEVELS[n];
    b.className = 'tempo'; b.dataset.level = n;
    b.innerHTML = '<span class="sky"><i></i><i></i><i></i></span><span class="ground"></span>';
    b.style.setProperty('--step', ((slow + fast) / 2).toFixed(2) + 's'); b.style.setProperty('--ground', ground + 's');
    b.append(draw(n));
    return b;
  };
  const animal = (n, how) => {
    for (const old of scene.querySelectorAll('.pet')) {
      if (old.dataset.gone) { old.remove(); continue; }
      old.dataset.gone = 1; old.classList.remove('enter'); old.classList.add((how === 'faster' ? 'behind' : 'ahead'));
      setTimeout(() => old.remove(), 900);
    }
    scene.append(draw(n));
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
  return { show, parse, demo, LEVELS };
})();
