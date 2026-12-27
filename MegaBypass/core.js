// MegaBypass by Yasaiek – logika wspólna dla rozszerzenia i aplikacji (bez interfejsu).
(() => {
  const MB = {};
  const MEGA_RE = /https?:\/\/mega(?:\.co)?\.nz\/(?:#F?!|file\/|folder\/)[^\s"'<>\\]+/gi;
  const URL_RE = /https?:\/\/[^\s"'<>\\]+/gi;

  // Skracacze, które bierze bypass.city (końcówki hostów).
  const SHORTENERS = [
    'linkvertise.com', 'linkvertise.net', 'linkvertise.download', 'link-to.net', 'link-target.net',
    'link-center.net', 'link-hub.net', 'direct-link.net', 'up-to-down.net', 'file-link.net',
    'work.ink', 'workink.net', 'bstlar.com', 'bstshrt.com', 'boost.ink', 'bst.gg', 'bst.wtf', 'booo.st',
    'mboost.me', 'letsboost.net', 'rekonise.com', 'sub2unlock.com', 'sub2unlock.net', 'sub2unlock.me',
    'sub2get.com', 'subfinal.com', 'sub1s.com', 'loot-link.com', 'loot-links.com', 'lootlinks.co',
    'lootlink.org', 'lootdest.com', 'lootdest.org', 'lootdest.info', 'links-loot.com', 'linksloot.net',
    'adfoc.us', 'shrinkme.click', 'exe.io', 'exey.io', 'cutty.app', 'cuty.io', 'lockr.to', 'lockr.so',
    'shorte.st', 'tinyurl.com', 'bit.ly', 'is.gd', 'v.gd', 'rebrand.ly', 'vplink.in', 'socialwolvez.com',
    'tinylink.onl', 'linkunlocker.com', 'link2unlock.com', 'mavenlinks.com', 'quickgate.net',
    'boostylink.com', 'linkgec.com', 'empebau.eu',
  ];
  // Pasty – tu link siedzi w treści strony, więc trzeba ją przeczytać.
  const PASTES = [
    'rentry.org', 'rentry.co', 'pastebin.com', 'justpaste.it', 'paste.ee', 'controlc.com',
    'pastelink.net', 'pastes.io', 'privatebin.net', 'paste.gg', 'telegra.ph', 'textbin.net',
  ];

  MB.BRIDGE = 'http://127.0.0.1:47813';
  MB.MAX_DEPTH = 6;

  const hostOf = (u) => { try { return new URL(u).hostname.toLowerCase().replace(/^www\./, ''); } catch (e) { return ''; } };
  const hostIn = (u, list) => { const h = hostOf(u); return !!h && list.some((d) => h === d || h.endsWith('.' + d)); };
  const clean = (u) => String(u).replace(/[),.;\]]+$/, '');

  MB.hostOf = hostOf;
  MB.findMega = (str) => {
    const out = [];
    for (const m of String(str || '').match(MEGA_RE) || []) {
      const c = clean(m);
      if (!out.includes(c)) out.push(c);
    }
    return out;
  };
  MB.findUrls = (str) => {
    const out = [];
    for (const m of String(str || '').match(URL_RE) || []) {
      if (/(\.\.\.|…)$/.test(m)) continue; // link pokazany w skrócie ("…/abc...") to nie jest pełny adres
      const c = clean(m);
      if (!out.includes(c)) out.push(c);
    }
    return out;
  };
  MB.isMega = (url) => /^https?:\/\/mega(\.co)?\.nz\//i.test(String(url).trim()) && MB.findMega(url).length > 0;
  MB.isShortener = (url) => hostIn(url, SHORTENERS);
  MB.isPaste = (url) => hostIn(url, PASTES);
  /** Pojedynczy film z cda.pl (numer filmu zaczyna się cyfrą; /video/najnowsze itp. to nie film). */
  MB.isCda = (url) => /^https?:\/\/(?:(?:www|m)\.)?cda\.pl\/video\/\d[0-9a-z]*(?:[/?#]|$)|^https?:\/\/ebd\.cda\.pl\/\d+x\d+\/\d/i.test(String(url).trim());
  /** Pojedynczy film z VK: zwykła strona (także klip i film otwarty z listy) albo osadzony player video_ext.php. */
  MB.isVk = (url) => {
    const u = String(url).trim().replace(/&amp;/gi, '&');
    if (!/^https?:\/\/(?:[\w-]+\.)?(?:vk\.com|vk\.ru|vkvideo\.ru)\//i.test(u)) return false;
    if (/\/video_ext\.php\?/i.test(u)) return /[?&]oid=-?\d/i.test(u) && /[?&]id=\d/i.test(u);
    return /[/=](?:video|clip)-?\d+_\d/i.test(u);
  };
  const HOSTS = (globalThis.MB_HOSTS || []).map((h) => ({ ...h, rx: new RegExp('^https?://(?:www\\.)?' + h.re, 'i') }));
  /** Strona z listy hosty.js → { key, name, play, via, code } albo null. */
  MB.host = (url) => {
    const u = String(url).trim();
    for (const h of HOSTS) { const m = u.match(h.rx); if (m) return { key: h.key, name: h.name, play: !!h.play, via: !!h.via, own: !!h.own, code: m[1] }; }
    return null;
  };
  /** Osadzony odtwarzacz mega → zwykły link do pliku. */
  MB.plain = (url) => String(url).replace(/^(https?:\/\/mega(?:\.co)?\.nz\/)embed\/?(?:(#!)|([\w-]+#))/i, (_m, base, old, id) => base + (old || 'file/' + id));
  MB.isYt = (url) => (MB.host(url) || {}).key === 'yt';
  /** Duży serwis z filmami (YouTube itp.): link do niego na cudzej stronie to zwykle reklama albo polecany film. */
  MB.isOwn = (url) => !!(MB.host(url) || {}).own;
  /** Cała playlista z YouTube (link do filmu z playlisty to nadal jeden film). */
  MB.isYtList = (url) => /^https?:\/\/(?:(?:www|m|music)\.)?youtube\.com\/(?:playlist|embed\/videoseries)\/?\?(?:\S*&)?list=[\w-]+/i.test(String(url).trim());
  /** Filmy, które aplikacja pobiera sama przez yt-dlp. */
  MB.isVideo = (url) => MB.isCda(url) || MB.isVk(url) || !!MB.host(url);
  /** mega | cda | vk | host (→ lista hosty.js) | short (→ bypass.city) | paste (→ czytam stronę) | other */
  MB.kind = (url) => (MB.isMega(url) ? 'mega' : MB.isCda(url) ? 'cda' : MB.isVk(url) ? 'vk' : MB.host(url) ? 'host' : MB.isShortener(url) ? 'short' : MB.isPaste(url) ? 'paste' : 'other');
  /** Ten sam plik mega bywa zapisany na kilka sposobów (/file/, #!, embed, mega.co.nz), a w kodzie i kluczu liczy się wielkość liter. */
  const MEGA_ID = /^https?:\/\/mega(?:\.co)?\.nz\/(?:embed\/?)?(?:#(F?)!|(file|folder)\/|)([\w-]+)(?:[#!]([\w-]+))?(?:(?:\/(?:file|folder)\/|[!?])([\w-]+))?/i;
  MB.norm = (url) => {
    const m = String(url).trim().match(MEGA_ID);
    if (m) return `mega:${m[1] || /^folder$/i.test(m[2] || '') ? 'd' : 'f'}:${m[3]}:${m[4] || ''}:${m[5] || ''}`;
    return String(url).trim().replace(/\/+$/, '').toLowerCase();
  };

  /** Linki wklejone przez użytkownika: oddzielone przecinkami, liniami, spacjami albo sklejone jeden za drugim. */
  MB.parseInput = (text) => {
    const out = [];
    const split = String(text || '')
      .replace(/([^\s=/&?:%#])(?=https?:\/\/)/gi, '$1 ') // sklejone "…abchttps://…" (ale nie ?url=https://…)
      .split(/[\s,;]+(?=https?:\/\/)|[,;]*\s+|[,;]+$/i);
    for (const raw of split) {
      let t = raw.trim().replace(/^[,;]+|[,;]+$/g, '');
      if (!t) continue;
      t = MB.plain(t);
      if (!/^https?:\/\//i.test(t)) {
        if (/^[\w-]+(\.[\w-]+)+\//.test(t)) t = 'https://' + t; else continue;
      }
      if (!out.includes(t)) out.push(t);
    }
    return out;
  };

  /** Z listy adresów wybiera to, za czym warto iść dalej (skracacze i pasty). YouTube pomijam: na takich stronach to reklama kanału albo poradnik. */
  MB.pickFollow = (urls, skip = []) => {
    const seen = new Set(skip.map(MB.norm));
    const out = [];
    for (const u of urls || []) {
      const k = MB.kind(u);
      if (k !== 'short' && k !== 'paste' && !(MB.isVideo(u) && !MB.isOwn(u) && MB.platform && MB.platform.name === 'app')) continue;
      const n = MB.norm(u);
      if (seen.has(n)) continue;
      // ucięta kopia linku, który już przerabiam (strony lubią pokazywać adres w skrócie)
      if ([...seen].some((v) => v.length > n.length && v.startsWith(n))) continue;
      // sama strona główna skracacza to nie link do odblokowania
      try { if (new URL(u).pathname.replace(/\/+$/, '') === '') continue; } catch (e) { continue; }
      seen.add(n);
      out.push(u);
    }
    return out;
  };

  const walkStrings = (v, cb, depth = 0) => {
    if (depth > 12 || v == null) return;
    if (typeof v === 'string') cb(v);
    else if (Array.isArray(v)) v.forEach((x) => walkStrings(x, cb, depth + 1));
    else if (typeof v === 'object') Object.values(v).forEach((x) => walkStrings(x, cb, depth + 1));
  };

  /** Odpowiedź API bypass.city → { mega:[], urls:[], other, error, pending } */
  MB.parseApi = (body) => {
    const res = { mega: [], urls: [], other: null, error: null, pending: false };
    let j;
    try { j = JSON.parse(body); } catch (e) { return res; }
    if (!j || typeof j !== 'object') return res;
    const inner = j.result && typeof j.result === 'object' ? j.result : j;
    if (typeof j.errorMessage === 'string' && j.errorMessage) res.error = j.errorMessage;
    else if (typeof j.message === 'string' && j.message && inner.data === undefined) res.error = j.message;
    if (j.status && !j.result && !res.error) res.pending = true;
    if (inner.isLongLivedToken) { res.pending = true; return res; }
    walkStrings(inner, (s) => {
      MB.findMega(s).forEach((m) => { if (!res.mega.includes(m)) res.mega.push(m); });
      MB.findUrls(s).forEach((u) => { if (!res.urls.includes(u)) res.urls.push(u); });
    });
    if (typeof inner.data === 'string' && /^https?:\/\//i.test(inner.data)) res.other = inner.data;
    return res;
  };

  /**
   * Czeka aż strona bypass.city odda wynik. `subscribe(cb)` podaje zdarzenia
   * {kind, data} z karty/okna i zwraca funkcję wypisującą.
   * Wynik: { mega:[...], urls:[...], other } ; rzuca Error z opisem po polsku.
   */
  MB.waitBypass = (subscribe, { timeoutMs = 240000, onState = () => {} } = {}) => {
    let cancel = () => {};
    const promise = new Promise((resolve, reject) => {
      const mega = [];
      const urls = [];
      let other = null;
      let finished = false;
      let settleTimer = null;
      let doneTimer = null;
      let off = () => {};

      const cleanup = () => {
        finished = true;
        clearTimeout(settleTimer); clearTimeout(doneTimer); clearTimeout(deadline);
        try { off(); } catch (e) {}
      };
      const ok = (v) => { if (!finished) { cleanup(); resolve(v); } };
      const fail = (m) => { if (!finished) { cleanup(); reject(new Error(m)); } };
      cancel = fail;
      const addUrls = (list) => { for (const u of list || []) if (!urls.includes(u)) urls.push(u); };
      const addMega = (list) => {
        let added = false;
        for (const m of list || []) if (!mega.includes(m)) { mega.push(m); added = true; }
        if (mega.length && (added || !settleTimer)) {
          clearTimeout(settleTimer);
          // chwila na dosłanie reszty (np. kilka linków z pasty)
          settleTimer = setTimeout(() => ok({ mega, urls, other }), 900);
        }
      };
      const noMegaSoon = () => {
        clearTimeout(doneTimer);
        doneTimer = setTimeout(() => {
          if (mega.length) return;
          if (other || urls.length) ok({ mega: [], urls, other });
          else fail('strona skończyła, ale nie znalazłem linku');
        }, 2500);
      };

      off = subscribe((ev) => {
        if (finished || !ev) return;
        const d = ev.data || {};
        if (ev.kind === 'state') onState(d.state);
        else if (ev.kind === 'api' || ev.kind === 'prop') {
          const r = MB.parseApi(d.body || '');
          if (ev.kind === 'prop' && d.url) {
            MB.findMega(d.url).forEach((m) => { if (!r.mega.includes(m)) r.mega.push(m); });
            if (!r.other && /^https?:\/\//i.test(d.url)) r.other = d.url;
          }
          addUrls(r.urls);
          if (r.mega.length) addMega(r.mega);
          else if (r.error) fail('bypass.city: ' + r.error);
          else if (r.other) { other = r.other; noMegaSoon(); }
          else if (r.pending) onState('working');
        } else if (ev.kind === 'dom') {
          addUrls(d.urls);
          if (d.mega && d.mega.length) addMega(d.mega); else if (d.done) noMegaSoon();
        } else if (ev.kind === 'url') {
          // auto-redirect: strona sama przeszła na gotowy link
          if (d.url && MB.isMega(d.url)) addMega(MB.findMega(d.url));
          else if (d.url && /^https?:\/\//i.test(d.url) && !/(^|\.)(bypass\.city|adbypass\.org)$/.test(hostOf(d.url))) {
            other = other || d.url;
            noMegaSoon();
          }
        } else if (ev.kind === 'failed') {
          setTimeout(() => fail('bypass.city: ' + String(d.text || 'nie udało się').replace(/\s+/g, ' ')), 600);
        } else if (ev.kind === 'closed') {
          fail('karta została zamknięta');
        }
      });
      const deadline = setTimeout(() => fail('za długo bez wyniku (captcha nierozwiązana?)'), timeoutMs);
    });
    promise.cancel = (m) => cancel(m || 'przerwano');
    promise.catch(() => {});
    return promise;
  };

  /** Uruchamiane NA stronie (pasta itp.): zbiera wszystkie adresy z linków, pól i tekstu. */
  MB.extractor = function () {
    const urls = [];
    const add = (s) => {
      const m = String(s || '').match(/https?:\/\/[^\s"'<>\\]+/gi) || [];
      for (const u of m) {
        if (/(\.\.\.|…)$/.test(u)) continue;
        const c = u.replace(/[),.;\]]+$/, '');
        if (urls.indexOf(c) < 0) urls.push(c);
      }
    };
    try {
      document.querySelectorAll('a[href]').forEach((a) => add(a.href));
      document.querySelectorAll('input, textarea').forEach((e) => add(e.value));
      add(document.body ? document.body.innerText : '');
    } catch (e) {}
    return { url: location.href, title: document.title, urls: urls.slice(0, 800) };
  };

  globalThis.MB = MB;
})();
