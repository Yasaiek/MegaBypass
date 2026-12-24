'use strict';
/* Zwierzak na dole menu pokazuje prędkość pobierania: ślimak, żółw, królik, gepard, rakieta.
   Ruch liczy jeden licznik klatek, a nie animacje CSS: zmiana prędkości zmienia tylko tempo i nie przeskakuje
   do innej klatki, a stopy stoją na ziemi (kolano wyliczane z położenia łapy). Wyłączone animacje = stoi w miejscu. */
const Tempo = (() => {
  const M = 1048576, PI2 = Math.PI * 2, DEG = 180 / Math.PI;
  // [od ilu bajtów/s, nazwa, najwolniejszy i najszybszy krok w sekundach]
  const LEVELS = [[0, 'Ślimak', 2.8, 1.8], [M, 'Żółw', 1.35, 0.85], [4 * M, 'Królik', 0.78, 0.56], [12 * M, 'Gepard', 0.52, 0.38], [35 * M, 'Rakieta', 1.6, 1.1]];
  const HOLD = 4000, SURE = 1500, FIRST = 1200, END = 2500; // ms: najkrótszy pobyt zwierzaka, pewność zmiany, pierwszy pomiar, zniknięcie
  const GROUND = 72, WIDE = 130, TALL = 100; // ziemia i rozmiar rysunku; góra to y = -22

  /* ---------- matematyka ruchu ---------- */
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const f2 = (v) => +v.toFixed(2), f4 = (v) => +v.toFixed(4); // skala dokładniej, bo mnoży całe współrzędne
  const wrap = (p) => p - Math.floor(p);
  const wave = (p, shift = 0) => Math.cos(PI2 * (p - shift));
  /** Gładka zamknięta krzywa przez pozy [chwila, wartość]: bez zatrzymywania się w każdej pozie. */
  const curve = (keys) => {
    const n = keys.length, at = (i) => { const k = keys[((i % n) + n) % n]; return [k[0] + Math.floor(i / n), k[1]]; };
    const slope = (i) => { const a = at(i - 1), b = at(i + 1); return (b[1] - a[1]) / (b[0] - a[0]); };
    return (p) => {
      p = wrap(p);
      let i = n - 1;
      while (i >= 0 && keys[i][0] > p) i--;
      const a = at(i), b = at(i + 1), d = b[0] - a[0], u = (p - a[0]) / d, w = 1 - u;
      return a[1] * (1 + 2 * u) * w * w + slope(i) * d * u * w * w + b[1] * u * u * (3 - 2 * u) + slope(i + 1) * d * u * u * (u - 1);
    };
  };
  /** Droga łapy: przez część kroku stoi na ziemi i cofa się razem z nią, potem łukiem leci do przodu. */
  const step = (p, g) => {
    p = wrap(p);
    const half = g.sweep / 2;
    if (p < g.stand) { const u = p / g.stand; return { x: g.mid + half - g.sweep * u, y: 0, tilt: g.push * clamp((u - 0.6) / 0.4, 0, 1) ** 2 }; }
    const u = (p - g.stand) / (1 - g.stand), w = 1 - u, m = -g.sweep * Math.min(1.1, (1 - g.stand) / g.stand);
    const x = -half * (1 + 2 * u) * w * w + m * u * w * w + half * u * u * (3 - 2 * u) + m * u * u * (u - 1);
    return { x: g.mid + x, y: g.lift * Math.sin(Math.PI * u ** (g.late || 1)) ** 1.3, tilt: g.push * (1 - u) ** 2 * (1 + 2.4 * u) - 16 * Math.sin(Math.PI * u) * u };
  };
  /** Biodro w (hx,hy), kostka w (fx,fy), uda i łydki a, b: kąty, przy których kolano patrzy do przodu. */
  const bend = (hx, hy, fx, fy, a, b) => {
    const d = clamp(Math.hypot(fx - hx, fy - hy), Math.abs(a - b) + 1, a + b - 0.12), dir = Math.atan2(fx - hx, fy - hy);
    const up = Math.acos(clamp((a * a + d * d - b * b) / (2 * a * d), -1, 1)), lo = Math.acos(clamp((b * b + d * d - a * a) / (2 * b * d), -1, 1));
    return [-(dir + up) * DEG, (up + lo) * DEG];
  };

  /* ---------- rysunki ---------- */
  const g = (k, body) => `<g data-k="${k}">${body}</g>`;
  /** Noga rysowana od biodra w (0,0): udo, łydka, łapa. */
  const limb = (k, a, b, w, col, paw, toe) => g(k, `<path d="M${-w * 0.62} -3Q${-w * 0.72} ${a * 0.55} ${-w * 0.36} ${a}H${w * 0.36}Q${w * 0.72} ${a * 0.5} ${w * 0.62} -3Q0 ${-w * 0.7} ${-w * 0.62} -3Z" fill="${col}"/>`
    + `<g data-k="${k}L"><circle r="${w * 0.36}" fill="${col}"/><path d="M${-w * 0.36} 0L${-w * 0.25} ${b}H${w * 0.25}L${w * 0.36} 0Z" fill="${col}"/>`
    + `<g data-k="${k}P"><path d="M${-w * 0.3} -1.6Q${-w * 0.42} 2.4 ${-w * 0.1} 2.4H${toe - 1.6}Q${toe + 0.8} 2.3 ${toe + 0.2} 0.6Q${toe - 1} -1.5 ${w * 0.25} -1.7Z" fill="${paw}"/></g></g>`);
  const shade = '<ellipse data-k="shade" cy="73.6" ry="2.5" fill="#000" opacity=".28"/>';
  const O = '#f3a93c', OD = '#cf7f1f', CR = '#ffe9c4', BR = '#4a2b10', G = '#b9a08c', GD = '#927763', GL = '#efe3d6', PK = '#f2a7b0';
  const SPOTS = [[42, 32.5, 2], [51, 30.7, 1.8], [49, 37, 2], [58, 34, 2.1], [65, 31.3, 1.8], [66, 37.4, 1.8], [73, 34, 2], [80, 31, 1.7], [80.5, 37.4, 1.8], [38, 38, 1.7], [56, 39.4, 1.4], [88, 33, 1.5]];
  const ART = [
    // ślimak
    `${shade}<g transform="translate(-10 9.5) scale(1.15)">${g('low', '<path d="M28 54c5-1 9-6 20-6h28c8 0 7-15 14-15 8 0 9 9 5 15-3 5-8 6-14 6z" fill="#f0cda2"/><path d="M28 54c14-3 40-3 60-3l-7 3z" fill="#cfa06d"/><path d="M91 43q3 2.5 6 0" fill="none" stroke="#2b2118" stroke-width="1.5" stroke-linecap="round"/>')}${g('eyeA', '<path d="M0 0V-12" stroke="#f0cda2" stroke-width="2.4" stroke-linecap="round"/><circle cy="-13" r="2.6" fill="#2b2118"/>')}${g('eyeB', '<path d="M0 0V-12" stroke="#f0cda2" stroke-width="2.4" stroke-linecap="round"/><circle cy="-13" r="2.6" fill="#2b2118"/>')}${g('shell', '<circle cx="56" cy="34" r="17" fill="#d9773f"/><path d="M56 51a17 17 0 0 0 12-29 17 17 0 0 1-12 29z" fill="#b1552a"/><path d="M56 34c0-4 6-4 6 1s-7 8-11 4-3-13 5-14 14 6 13 12" fill="none" stroke="#7d3517" stroke-width="2.6" stroke-linecap="round"/>')}</g>`,
    // żółw
    `${shade}<g transform="translate(-6 9.5) scale(1.15)">${['A', 'B'].map((k) => g('far' + k, '<rect x="-4" y="-3" width="8" height="13" rx="3.8" fill="#4f9e4a"/>')).join('')}${g('low', `<path d="M32 45l-8 3 9 1z" fill="#6cc05f"/>${g('head', '<path d="M78 44c6 0 8-12 16-12 8 0 10 6 9 9-1 5-6 6-11 6z" fill="#6cc05f"/><circle cx="97" cy="37" r="1.9" fill="#17241a"/><circle cx="97.6" cy="36.4" r=".6" fill="#fff"/><path d="M98 43q3 0 4-2" fill="none" stroke="#17241a" stroke-width="1.3" stroke-linecap="round"/>')}<path d="M30 46a28 25 0 0 1 56 0z" fill="#2f8f63"/><path d="M58 21a28 25 0 0 1 28 25H66c4-10 0-19-8-25z" fill="#1f6e4b"/><path d="M58 24l9 7-3 10H52l-3-10zM49 31l-13 3M67 31l12 3M52 41l-4 5M64 41l4 5" fill="none" stroke="#8fe0ae" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/><rect x="28" y="44" width="60" height="5" rx="2.5" fill="#c9b458"/>`)}${['A', 'B'].map((k) => g('near' + k, '<rect x="-4" y="-3" width="8" height="13" rx="3.8" fill="#6cc05f"/>')).join('')}</g>`,
    // królik
    `${shade}${g('body', `${limb('fb', 10, 10, 7.5, GD, GD, 5)}${limb('hb', 12, 12, 9, GD, GD, 13)}${g('tail', '<circle cx="29" cy="47" r="7.5" fill="#fff"/><path d="M23 50a7.5 7.5 0 0 0 12 1l-3-6z" fill="#dcd2c8"/>')}<path data-k="skin" fill="${G}"/><path data-k="belly" fill="${GL}"/>`
      + g('head', `${g('earB', `<path d="M-3 1C-12-6-20-16-17-19.5C-12-22 1-11 4-2Z" fill="${GD}"/>`)}<path d="M80 36C79 26 86 18.5 95 18.5C104 18.5 111 24 112 31C112.5 37 107 42 99 43.5C90 46 81 44 80 36Z" fill="${G}"/><path d="M96 37C102 32 108 29 112 31C112.5 37 107 42 99 43.5C96 44.2 93 44.5 90 44C91 41 93 39 96 37Z" fill="${GL}"/>${g('earF', `<path d="M-4 2C-10-9-13-21-8.5-23C-3-23.5 5-11 5-.5Z" fill="${G}"/><path d="M-2.2-3C-6-10.5-8.5-17.5-7-19.2C-4-18.5 1-10 1.5-3.5Z" fill="${PK}"/>`)}<ellipse cx="101" cy="28.5" rx="3" ry="3.5" fill="#2a1c14"/><circle cx="102.2" cy="27" r="1.2" fill="#fff"/><path d="M110.5 29.3q3 .2 2.6 2.1q-1 1.6-2.8.9q-1-1.6.2-3z" fill="#d9707f"/><path d="M110.5 33.5Q109 36.5 105.8 35.7" fill="none" stroke="#6d5443" stroke-width="1.2" stroke-linecap="round"/><ellipse cx="98" cy="35.5" rx="3" ry="2" fill="${PK}" opacity=".6"/>`)
      + limb('ff', 10, 10, 8, G, GL, 5.5) + limb('hf', 12, 12, 10, G, GL, 14) + g('hip', `<ellipse rx="12.5" ry="11.5" fill="${G}"/><path d="M-8-4Q-3-10 4-8" fill="none" stroke="#d2bca9" stroke-width="2" stroke-linecap="round"/>`))}`,
    // gepard
    `${shade}${g('body', `${limb('hb', 15, 16.5, 9, OD, OD, 5)}${limb('fb', 14.5, 16, 7.5, OD, OD, 4.6)}<path data-k="tail" fill="none" stroke="${O}" stroke-width="4.6" stroke-linecap="round"/><path data-k="rings" fill="none" stroke="${BR}" stroke-width="4.7"/><path data-k="tip" fill="none" stroke="${BR}" stroke-width="4.7" stroke-linecap="round"/><path data-k="skin" fill="${O}"/><path data-k="belly" fill="${CR}"/>`
      + limb('hf', 15, 16.5, 10.5, O, CR, 5.4) + limb('ff', 14.5, 16, 8.6, O, CR, 5) + g('spots', SPOTS.map(([, , r]) => `<ellipse rx="${f2(r * 1.15)}" ry="${f2(r * 0.85)}" fill="${BR}"/>`).join(''))
      + g('head', `<path d="M84 28C88 19 95 15 101 13L108 27C104 34 97 39 89 40Z" fill="${O}"/><circle cx="98.5" cy="9.5" r="4" fill="${OD}"/><circle cx="98.8" cy="10" r="2" fill="${BR}"/><path d="M94 17C95 9 103 6.5 110 8.5C116 10.5 118 14.5 121 17.5C123.5 20 122 24.5 117 25.5C111 27 105 28 100 26C96 24 93.5 21 94 17Z" fill="${O}"/><path d="M110 19C114 16.5 118 16 121 17.5C123.5 20 122 24.5 117 25.5C113 26.5 109 27 106 26.5C107 24 107.5 21 110 19Z" fill="${CR}"/><circle cx="104" cy="8.2" r="4.3" fill="${O}"/><circle cx="104" cy="8.6" r="2.3" fill="${BR}"/><ellipse cx="111" cy="15.3" rx="2.3" ry="2.7" fill="${BR}"/><circle cx="111.9" cy="14.3" r=".9" fill="#fff"/><path d="M112.5 17.5Q115 20 114 24.5" fill="none" stroke="${BR}" stroke-width="1.5" stroke-linecap="round"/><path d="M119.3 16.6q3.2.2 2.9 2.1q-.8 1.4-2.3 1.1q-1.5-1.4-.6-3.2z" fill="${BR}"/><path d="M120.5 20.3Q119 23 116.5 22.3" fill="none" stroke="${BR}" stroke-width="1.1" stroke-linecap="round"/><g fill="${BR}"><circle cx="99" cy="19" r="1.2"/><circle cx="102.5" cy="22.5" r="1.2"/><circle cx="97" cy="28" r="1.4"/><circle cx="100" cy="32" r="1.3"/><circle cx="93" cy="32.5" r="1.4"/></g>`))}`,
    // rakieta
    `${shade}${g('body', `<g transform="translate(-8 -4) scale(1.15)">${g('fireA', '<path d="M2 0C-10-10-18-4-30 0C-18 4-10 10 2 0z" fill="#ff8a3c"/>')}${g('fireB', '<path d="M2 0c-8-6-12-3-19 0 7 3 11 6 19 0z" fill="#ffe08a"/>')}<path d="M44 21L32 9c-3 6-1 13 2 17zM44 39L32 51c-3-6-1-13 2-17z" fill="#e0445a"/><path d="M34 21c22-6 46-4 66 9-20 13-44 15-66 9-3-6-3-12 0-18z" fill="#f1f3fa"/><path d="M33 34c22 3 46 3 67-4-20 13-44 15-66 9z" fill="#b9c0d6"/><path d="M80 21.5c7 2 14 5 20 8.5-6 3.5-13 6.5-20 8.5 3-6 3-11 0-17z" fill="#e0445a"/><circle cx="64" cy="29" r="6.5" fill="#2a3350"/><circle cx="64" cy="29" r="4.6" fill="#6fd0ff"/><path d="M61 28a3.5 3.5 0 0 1 3-2.5" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/><path d="M46 27.5h-16v5h16z" fill="#e0445a"/></g>`)}`,
  ];

  /* ---------- ruch poszczególnych zwierzaków ---------- */
  const put = (e, x, y, a = 0, more = '') => e.setAttribute('transform', `translate(${f2(x)} ${f2(y)}) rotate(${f2(a)})${more}`);
  const turn = (e, dx, dy, a, x, y) => e.setAttribute('transform', `translate(${f2(dx)} ${f2(dy)}) rotate(${f2(a)} ${x} ${y})`);
  /** Tułów z bezwzględnych punktów, wyginany funkcją W przy każdej klatce. */
  const shape = (d) => { const parts = d.match(/[A-Z]|-?[\d.]+/g); return (W) => { let out = ''; for (let i = 0; i < parts.length; i++) { if (/[A-Z]/.test(parts[i])) out += parts[i]; else { const [x, y] = W(+parts[i], +parts[++i]); out += `${f2(x)} ${f2(y)} `; } } return out; }; };
  /** Kręgosłup: arch > 0 = grzbiet w górę i tułów krótszy. */
  const spine = (cx, half, arch, long) => (x, y) => { const t = (x - cx) / half; return [cx + (x - cx) * long, y - arch * (1 - Math.min(1.4, t * t))]; };
  /** Noga na tułowiu przesuniętym o dy i pochylonym o tilt wokół (cx,cy); łapa ustawiana względem ziemi. */
  const leg = (el, k, hip, p, gait, B) => {
    const s = step(p, gait), rad = -B.tilt / DEG, cos = Math.cos(rad), sin = Math.sin(rad), toe = Math.max(0, Math.sin(s.tilt / DEG)) * gait.toe;
    const wx = hip[0] + s.x - B.cx, wy = GROUND - 2.3 - s.y - toe - B.dy - B.cy;
    const fx = B.cx + wx * cos - wy * sin, fy = B.cy + wx * sin + wy * cos, [a, b] = bend(hip[0], hip[1], fx, fy, gait.a, gait.b);
    put(el[k], hip[0], hip[1], a); put(el[k + 'L'], 0, gait.a, b); put(el[k + 'P'], 0, gait.b, s.tilt - B.tilt - a - b);
  };
  const setShade = (el, cx, rx, high) => { el.shade.setAttribute('cx', f2(cx)); el.shade.setAttribute('rx', f2(rx * (1 - high * 0.35))); el.shade.setAttribute('opacity', f2(0.3 - high * 0.15)); };
  const speed = (gait) => gait.sweep / gait.stand; // ile ziemi mija na jeden krok

  const TURTLE = { sweep: 11, stand: 0.64, mid: 0, lift: 3.2, push: 0 };
  const HARE_H = { a: 12, b: 12, sweep: 27, stand: 0.3, mid: -3, lift: 7, push: 52, toe: 12 }, HARE_F = { a: 10, b: 10, sweep: 18, stand: 0.2, mid: 3, lift: 15, late: 1.7, push: 35, toe: 4 };
  const CAT_H = { a: 15, b: 16.5, sweep: 33, stand: 0.24, mid: 1, lift: 11, push: 48, toe: 4 }, CAT_F = { a: 14.5, b: 16, sweep: 33, stand: 0.24, mid: 2, lift: 12, push: 48, toe: 4 };
  const hareSkin = shape('M31 50C30 36 42 28 56 30C68 31.5 75 33 84 36C93 39 95 50 88 57C80 63 66 62.5 54 63C41 64 32 61 31 50Z'), hareBelly = shape('M54 63C66 62.5 80 63 88 57C91 54 92.5 50.5 92.4 47C84 55 70 56.5 58 57C48 58 42 60 38 60.5C42 63 48 63.5 54 63Z');
  const hareUp = curve([[0, 1], [0.13, 2], [0.28, -3.5], [0.43, -12], [0.57, -5.5], [0.68, 1], [0.84, -2]]), hareTilt = curve([[0, 3], [0.16, -4], [0.3, -10], [0.45, -3], [0.6, 7], [0.72, 8], [0.88, 5]]), hareEar = curve([[0, 6], [0.2, -12], [0.42, -26], [0.62, -8], [0.76, 8]]), hareArch = curve([[0, 3], [0.2, 0], [0.4, -2.2], [0.62, 0.5], [0.82, 4]]);
  const catSkin = shape('M34 34C38 25 50 27 60 28.5C72 29 82 24 92 25C101 27 102 41 95 45C86 49 78 43.5 66 42.5C56 42 50 48 41 47C33 46 31 40 34 34Z'), catBelly = shape('M41 47C50 48 56 42 66 42.5C78 43.5 86 49 95 45C97 43.8 98.3 42 99 40C90 42.5 80 40 68 39.5C56 39 48 44 36 43.5C37.3 45.6 39 46.7 41 47Z');

  // move(części rysunku, faza kroku, czas); go = ile jednostek ziemi mija na krok
  const MOVES = [
    { go: 13, rest: 0.1, move(el, p) {
      const s = wave(p);
      el.low.setAttribute('transform', `translate(92 54) scale(${f4(1 + 0.045 * s)} ${f4(1 - 0.025 * s)}) translate(-92 -54)`);
      turn(el.shell, -1.7 * s, 0.5 * wave(p, 0.2), 1.6 * wave(p, 0.25), 56, 50);
      put(el.eyeA, 89, 35 + 0.3 * s, -14 + 6 * wave(p, 0.3)); put(el.eyeB, 95, 35 + 0.3 * s, 14 + 6 * wave(p, 0.38)); setShade(el, 62, 41 + 2 * s, 0);
    } },
    { go: speed(TURTLE) * 1.15, rest: 0.1, move(el, p) {
      const bob = 0.6 * wave(p * 2, 0.1);
      put(el.low, 0, bob, 0); turn(el.head, 0.8 * wave(p, 0.3), 0.7 * wave(p, 0.15), 3 * wave(p, 0.2), 84, 44);
      for (const [k, x, shift] of [['nearA', 38, 0], ['farB', 76, 0.12], ['farA', 44, 0.5], ['nearB', 82, 0.62]]) { const s = step(p + shift, TURTLE); put(el[k], x, 44.4 - s.y, -Math.atan2(s.x, 9.5) * DEG); }
      setShade(el, 64, 36, 0);
    } },
    { go: speed(HARE_H), rest: 0.04, move(el, p) {
      const B = { dy: hareUp(p), tilt: hareTilt(p), cx: 62, cy: 50 }, arch = hareArch(p), W = spine(60, 32, arch, 1 - arch * 0.012);
      turn(el.body, 0, B.dy, B.tilt, B.cx, B.cy); el.skin.setAttribute('d', hareSkin(W)); el.belly.setAttribute('d', hareBelly(W));
      const hip = W(46, 51), arm = W(80, 51), neck = W(84, 40), rump = W(31, 47);
      leg(el, 'hf', hip, p, HARE_H, B); leg(el, 'hb', [hip[0] + 3, hip[1]], p + 0.035, HARE_H, B); leg(el, 'ff', arm, p + 0.42, HARE_F, B); leg(el, 'fb', [arm[0] + 4, arm[1] - 1], p + 0.49, HARE_F, B);
      put(el.hip, hip[0] - 0.5, hip[1] - 1, 7 * wave(p, 0.8)); turn(el.tail, rump[0] - 31, rump[1] - 47, 0, 31, 47);
      turn(el.head, neck[0] - 84, neck[1] - 40, -B.tilt * 0.65, 84, 40); put(el.earF, 93, 20, hareEar(p - 0.03)); put(el.earB, 90, 20, hareEar(p - 0.08) * 0.9); setShade(el, 63, 27, clamp(-B.dy / 12, 0, 1));
    } },
    { go: speed(CAT_H), rest: 0.33, move(el, p) {
      const long = wave(p, 0.33), B = { dy: -1.9 * wave(p * 2, 0.66) + 0.6, tilt: 3.2 * Math.sin(PI2 * (p - 0.33)), cx: 67, cy: 38 }, W = spine(67, 33, 1.4 - 3.4 * long, 1 + 0.045 * long);
      turn(el.body, 0, B.dy, B.tilt, B.cx, B.cy); el.skin.setAttribute('d', catSkin(W)); el.belly.setAttribute('d', catBelly(W));
      SPOTS.forEach(([x, y], i) => { const q = W(x, y); put(el.spots.children[i], q[0], q[1], -18); });
      const hip = W(43.5, 40), arm = W(91, 40), neck = W(94, 31), rump = W(36, 34);
      leg(el, 'hf', hip, p, CAT_H, B); leg(el, 'hb', [hip[0] + 4, hip[1]], p + 0.09, CAT_H, B); leg(el, 'ff', arm, p + 0.5, CAT_F, B); leg(el, 'fb', [arm[0] - 3, arm[1]], p + 0.6, CAT_F, B);
      turn(el.head, neck[0] - 94, neck[1] - 31, -B.tilt * 0.8 + 1.5 * long, 94, 31);
      // ogon: fala biegnąca od nasady do końca
      const pts = [];
      for (let i = 0; i <= 8; i++) { const t = i / 8; pts.push([rump[0] + 1 - 32 * t, rump[1] + 2 - 9 * Math.sin(t * 2.2) + 5 * t * wave(p, 0.2 + t * 0.45)]); }
      const line = (from, to) => pts.slice(from, to + 1).map((q, i) => (i ? 'L' : 'M') + f2(q[0]) + ' ' + f2(q[1])).join(''), bit = (i) => { const a = pts[i], b = pts[i + 1]; return `M${f2(a[0] + (b[0] - a[0]) * 0.3)} ${f2(a[1] + (b[1] - a[1]) * 0.3)}L${f2(a[0] + (b[0] - a[0]) * 0.75)} ${f2(a[1] + (b[1] - a[1]) * 0.75)}`; };
      el.tail.setAttribute('d', line(0, 8)); el.rings.setAttribute('d', bit(3) + bit(4) + bit(5) + bit(6)); el.tip.setAttribute('d', line(7, 8)); setShade(el, 66, 39, 0.35 + 0.35 * wave(p * 2, 0.66));
    } },
    { go: 700, rest: 0, move(el, p, t) {
      // płomień i kołysanie z fal o różnej długości: nic się równo nie powtarza
      const up = 2.2 * Math.sin(t * 2.1) + 1.3 * Math.sin(t * 3.7 + 1), fire = 0.5 * Math.sin(t * 23) + 0.3 * Math.sin(t * 37 + 2) + 0.2 * Math.sin(t * 61 + 1);
      turn(el.body, 2 * Math.sin(t * 1.3), up, 1.5 * Math.sin(t * 1.7 + 0.6) - 1, 60, 30);
      put(el.fireA, 34, 30, 0, ` scale(${f4(0.95 + 0.17 * fire)} ${f4(0.95 - 0.09 * fire)})`); put(el.fireB, 34, 30, 0, ` scale(${f4(0.95 + 0.176 * Math.sin(t * 29 + 1))} 1)`); setShade(el, 64, 34, 0.75 - up * 0.05);
    } },
  ];

  /* ---------- scena: ziemia, wiatr i jeden zwierzak naraz ---------- */
  const scenes = new Set(), LOOP = 240; // co ile pikseli powtarza się wzór ziemi
  const still = () => document.body.classList.contains('calm') || document.documentElement.classList.contains('still');
  let frame = 0, last = 0;

  const makeScene = (onSwap) => {
    const box = document.createElement('span');
    box.className = 'tempo';
    box.innerHTML = '<span class="sky"><i></i><i></i><i></i></span><span class="ground"><i></i></span>';
    const s = { box, onSwap, n: -1, want: -1, pet: null, el: null, x: 0, vx: 0, out: 0, phase: 0, step: 1, stepTo: 1, v: 0, shift: 0, t: Math.random() * 50, W: 198, H: 80, seen: true, winds: [...box.querySelectorAll('.sky i')].map((e, i) => ({ e, x: -1e4, wait: i * 0.35 })), strip: box.querySelector('.ground i') };
    const size = () => { if (box.clientWidth) { s.W = box.clientWidth; s.H = Math.min(box.clientHeight, (s.W * TALL) / (WIDE - 6)); fit(s); } };
    s.size = size;
    if (typeof ResizeObserver === 'function') new ResizeObserver(() => { size(); wake(); }).observe(box);
    if (typeof IntersectionObserver === 'function') new IntersectionObserver((e) => { s.seen = e[e.length - 1].isIntersecting; wake(); }).observe(box);
    scenes.add(s);
    return s;
  };
  const fit = (s) => { if (s.pet) { s.pet.style.height = f2(s.H) + 'px'; s.pet.style.marginLeft = f2((-s.H * WIDE) / TALL / 2) + 'px'; } };
  const drop = (s) => { if (s.pet) s.pet.remove(); s.pet = s.el = null; s.n = -1; s.out = 0; };
  const edge = (s) => s.W / 2 + (WIDE / 2) * (s.H / TALL) + 6;
  const enter = (s, side) => {
    const pet = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    pet.setAttribute('viewBox', `0 ${TALL * -0.22} ${WIDE} ${TALL}`);
    pet.setAttribute('class', 'pet');
    pet.setAttribute('aria-hidden', 'true');
    pet.innerHTML = ART[s.want];
    s.el = {};
    for (const e of pet.querySelectorAll('[data-k]')) s.el[e.dataset.k] = e;
    s.pet = pet; s.n = s.want; s.out = 0; s.phase = MOVES[s.n].rest; s.step = s.stepTo; s.vx = 0; s.x = side * edge(s);
    fit(s);
    s.box.append(pet);
    s.box.dataset.level = s.n;
    if (s.onSwap) s.onSwap(s.n);
  };
  const paint = (s) => {
    if (s.pet) { MOVES[s.n].move(s.el, s.phase, s.t); s.pet.style.transform = `translateX(${f2(s.x)}px)`; }
    s.strip.style.transform = `translateX(${f2(-s.shift)}px)`;
  };
  const advance = (s, dt) => {
    const px = s.H / TALL;
    if (s.pet && s.want !== s.n && !s.out) s.out = s.want > s.n ? -1 : 1; // szybszy wyprzedza: stary zostaje z tyłu; wolniejszy: stary ucieka do przodu
    if (s.pet && s.want === s.n) s.out = 0; // zdążył się rozmyślić: wraca z miejsca, w którym jest
    if (s.out) {
      s.vx += s.out * 620 * dt;
      s.x += s.vx * dt;
      if (Math.abs(s.x) > edge(s) && s.x * s.out > 0) { const side = s.out; drop(s); if (s.want >= 0) enter(s, side); else if (s.onSwap) s.onSwap(-1); }
    } else if (!s.pet && s.want >= 0) enter(s, -1);
    else if (s.pet) { const k = 4.2; s.vx += (-k * k * s.x - 2 * k * s.vx) * dt; s.x += s.vx * dt; }
    s.step += (s.stepTo - s.step) * (1 - Math.exp(-dt * 1.6));
    const go = s.pet ? MOVES[s.n].go / s.step : 0; // prędkość ziemi w jednostkach rysunku na sekundę
    s.v += (go - s.v) * (1 - Math.exp(-dt * 3));
    if (s.pet) s.phase = wrap(s.phase + (dt / s.step) * clamp((s.v + s.vx / px) / go, 0.3, 1.5)); // wbiegając, przebiera nogami szybciej
    s.t += dt;
    s.shift = (s.shift + s.v * px * dt) % LOOP;
    for (const w of s.winds) {
      if (w.x < -90) {
        w.wait -= dt;
        if (w.wait > 0 || s.v < 70) { w.e.style.opacity = 0; continue; }
        w.x = s.W + 4; w.wait = 0.05 + Math.random() * 0.9; w.fast = 0.9 + Math.random() * 0.5;
        w.e.style.top = f2(6 + Math.random() * 62) + '%'; w.e.style.width = Math.round(18 + Math.random() * 34) + 'px'; w.e.style.opacity = 1;
      }
      w.x -= Math.max(60, s.v * px * w.fast) * dt;
      w.e.style.transform = `translateX(${f2(w.x)}px)`;
    }
  };
  const quiet = (s) => { // bez animacji: sama poza
    if (s.want !== s.n) { drop(s); if (s.want >= 0) enter(s, 0); else if (s.onSwap) s.onSwap(-1); }
    s.x = s.vx = s.v = 0; if (s.n >= 0) s.phase = MOVES[s.n].rest;
    for (const w of s.winds) { w.x = -1e4; w.e.style.opacity = 0; }
    paint(s);
  };
  const tick = (dt) => { for (const s of scenes) if (s.seen && (s.pet || s.want >= 0)) { advance(s, dt); paint(s); } };
  const loop = (now) => {
    if (last && now - last < 12.5) { frame = requestAnimationFrame(loop); return; } // ekran 144 Hz nie potrzebuje podwójnej pracy
    frame = 0;
    const dt = last ? Math.min(0.05, (now - last) / 1000) : 1 / 60; // po przycięciu komputera rusza dalej, zamiast przeskakiwać
    last = now;
    if (still()) { last = 0; scenes.forEach(quiet); return; }
    tick(dt);
    for (const s of scenes) if (s.seen && (s.pet || s.want >= 0)) { frame = requestAnimationFrame(loop); return; }
    last = 0;
  };
  const wake = () => { if (!frame) frame = requestAnimationFrame(loop); };
  if (typeof MutationObserver === 'function') for (const e of [document.documentElement, document.body]) new MutationObserver(wake).observe(e, { attributes: true, attributeFilter: ['class'] });

  /* ---------- podłączenie do prędkości ---------- */
  let main = null, name = null, soft = 0, level = -1, shown = -1, first = 0, seenAt = 0, since = 0, changed = 0, ending = 0;

  /** "26.4 MB/s + filmy 3.1 MB/s" → bajty na sekundę razem. */
  const parse = (t) => [...String(t || '').matchAll(/([\d.,]+)\s*([KMGT]?)i?B\/s/gi)].reduce((s, m) => s + (parseFloat(m[1].replace(',', '.')) || 0) * 1024 ** ' KMGT'.indexOf(m[2].toUpperCase() || ' '), 0);

  const label = () => { const t = shown < 0 ? '' : T(LEVELS[shown][1]); if (name.textContent !== t) name.textContent = t; };
  const make = () => {
    main = makeScene((n) => {
      shown = n;
      label();
      if (n < 0 && level < 0) document.getElementById('pill').classList.remove('going');
    });
    name = document.createElement('small');
    document.getElementById('pill').append(main.box, name);
  };
  const finish = () => {
    ending = 0; level = -1; soft = first = since = 0;
    if (!main) return;
    main.want = -1;
    if (!main.pet) document.getElementById('pill').classList.remove('going');
    wake();
  };

  /** Prędkość w bajtach/s; 0 = nic się nie pobiera. Krótka przerwa między plikami nie zdejmuje zwierzaka. */
  const show = (bps, busy) => {
    const now = performance.now();
    if (!bps && busy && first) bps = 1;
    if (!bps) { if (first && !ending) ending = setTimeout(finish, END); if (name) label(); return; }
    if (ending) { clearTimeout(ending); ending = 0; }
    if (!main) make();
    document.getElementById('pill').classList.add('going');
    main.size();
    // średnia z ostatnich sekund: chwilowe skoki nie zmieniają zwierzaka
    soft = first ? soft + (bps - soft) * (1 - Math.exp(-(now - seenAt) / 2000)) : bps;
    if (!first) first = now;
    seenAt = now;
    let n = LEVELS.length - 1;
    while (n && soft < LEVELS[n][0] * (n <= level ? 0.8 : 1)) n--;
    if (n === level) since = 0;
    else if (!since) since = now;
    if (level < 0 ? now - first >= FIRST || still() : n !== level && now - since >= SURE && now - changed >= HOLD) { level = n; changed = now; since = 0; }
    if (level >= 0) {
      const [from, , slow, fast] = LEVELS[level], to = level + 1 < LEVELS.length ? LEVELS[level + 1][0] : 100 * M;
      main.want = level;
      main.stepTo = slow + (fast - slow) * clamp((soft - from) / (to - from), 0, 1);
    }
    label();
    wake();
  };

  /** Osobna, stale biegnąca scenka z jednym zwierzakiem (na stronę programu). */
  const demo = (n) => {
    const s = makeScene();
    s.stepTo = s.step = (LEVELS[n][2] + LEVELS[n][3]) / 2;
    s.want = n;
    enter(s, 0); // od razu na miejscu
    s.v = MOVES[n].go / s.step;
    paint(s);
    wake();
    return s.box;
  };
  return { show, parse, demo, tick, LEVELS, scenes };
})();
