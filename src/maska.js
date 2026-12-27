// Nowa tożsamość: obraz, dźwięk i karta graficzna wyglądają na stronie inaczej niż u poprzedniej, ale przez całą sesję tak samo.
// Działa w każdej ramce, zanim ruszą skrypty strony. SEED i GPU wstawia program (mask.rs).
(() => {
  'use strict';
  const seed = SEED, gpu = GPU, R = Reflect, MAX = 1 << 24;
  const mix = (a, b) => { let h = Math.imul(a ^ seed, 0x9e3779b1) ^ Math.imul(b + 0x7f4a7c15, 0x85ebca6b); h = Math.imul(h ^ (h >>> 15), 0xc2b2ae35); return (h ^ (h >>> 13)) >>> 0; };
  // Proxy na oryginalnej funkcji: nazwa, liczba argumentów i zapis zostają takie jak w przeglądarce
  const wrap = (o, k, f) => { const d = o && R.getOwnPropertyDescriptor(o, k); if (d && typeof d.value === 'function') R.defineProperty(o, k, { ...d, value: new Proxy(d.value, { apply: f }) }); };
  /** Zmienia najmłodszy bit w części punktów i tylko na krawędziach. Jednolite tło zostaje nietknięte, różnicy nie widać. */
  const noise = (d) => {
    if (!(d instanceof Uint8Array || d instanceof Uint8ClampedArray) || d.length > MAX) return;
    let was = 0;
    for (let i = 4; i < d.length; i += 4) {
      const now = d[i] | d[i + 1] << 8 | d[i + 2] << 16, left = was;
      if (i === 4) { was = now; continue; }
      was = now;
      if (now === left || d[i + 3] !== 255) continue;
      const h = mix(i, now);
      if ((h & 7) === 0) d[i + (h >>> 8) % 3] ^= 1;
    }
  };
  const C2 = CanvasRenderingContext2D.prototype, read = C2.getImageData, put = C2.putImageData, draw = C2.drawImage, ctx = HTMLCanvasElement.prototype.getContext;
  /** Kopia płótna z szumem. Oryginału nie ruszam, żeby zmiany się nie nakładały. */
  const copy = (c) => {
    if (!c.width || !c.height || c.width * c.height * 4 > MAX) return c;
    try {
      const n = document.createElement('canvas'); n.width = c.width; n.height = c.height;
      const x = R.apply(ctx, n, ['2d']);
      R.apply(draw, x, [c, 0, 0]);
      const d = R.apply(read, x, [0, 0, n.width, n.height]); noise(d.data); R.apply(put, x, [d, 0, 0]);
      return n;
    } catch (e) { return c; } // płótno z cudzym obrazkiem: oryginał sam zgłosi błąd
  };
  const pixels = (f, me, a) => { const d = R.apply(f, me, a); noise(d.data); return d; };
  wrap(C2, 'getImageData', pixels);
  if (self.OffscreenCanvasRenderingContext2D) wrap(OffscreenCanvasRenderingContext2D.prototype, 'getImageData', pixels);
  for (const k of ['toDataURL', 'toBlob']) wrap(HTMLCanvasElement.prototype, k, (f, me, a) => R.apply(f, me instanceof HTMLCanvasElement ? copy(me) : me, a));
  for (const G of [self.WebGLRenderingContext, self.WebGL2RenderingContext]) {
    if (!G) continue;
    // tylko po włączeniu WEBGL_debug_renderer_info, inaczej przeglądarka oddaje null
    wrap(G.prototype, 'getParameter', (f, me, a) => { const v = R.apply(f, me, a); return typeof v !== 'string' ? v : a[0] === 37445 ? gpu[0] : a[0] === 37446 ? gpu[1] : v; });
    wrap(G.prototype, 'readPixels', (f, me, a) => { const r = R.apply(f, me, a); if (a[6]) noise(a[6]); return r; });
  }
  if (self.AudioBuffer) {
    const seen = new WeakMap(), get = AudioBuffer.prototype.getChannelData, k = 1 + ((mix(1, 2) % 2000) - 1000) * 1e-9;
    const touch = (b, ch) => {
      const s = seen.get(b) || new Set(); if (s.has(ch) || b.length > 500000) return;
      const d = R.apply(get, b, [ch]); s.add(ch); seen.set(b, s);
      for (let i = 0; i < d.length; i++) d[i] *= k + (mix(i, 3) % 200) * 1e-9;
    };
    wrap(AudioBuffer.prototype, 'getChannelData', (f, me, a) => { const d = R.apply(f, me, a); touch(me, a[0] >>> 0); return d; });
    wrap(AudioBuffer.prototype, 'copyFromChannel', (f, me, a) => { try { touch(me, a[1] >>> 0); } catch (e) { /* błąd zgłosi oryginał */ } return R.apply(f, me, a); });
  }
  // WebGPU podaje prawdziwą kartę graficzną; wiele komputerów i tak go nie ma
  if (self.Navigator) delete Navigator.prototype.gpu;
})();
