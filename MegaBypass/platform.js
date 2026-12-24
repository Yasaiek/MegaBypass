// MegaBypass by Yasaiek – połączenie panelu z programem (src/app.rs, Core::call).
(() => {
  const MB = globalThis.MB;
  const subs = new Set();
  const emit = (ev) => subs.forEach((f) => { try { f(ev); } catch (e) { console.error(e); } });
  const subscribe = (cb) => { subs.add(cb); return () => subs.delete(cb); };

  const makeApp = () => {
    const pending = new Map();
    let seq = 1;
    // program woła te dwie funkcje
    window.__mb = {
      event: emit,
      reply(id, v) {
        const p = pending.get(id);
        if (!p) return;
        pending.delete(id);
        if (v && v.__error) p.reject(new Error(v.__error)); else p.resolve(v);
      },
    };
    const call = (method, args = {}) =>
      new Promise((resolve, reject) => {
        const id = seq++;
        pending.set(id, { resolve, reject });
        window.ipc.postMessage(JSON.stringify([id, method, args]));
      });
    return {
      name: 'app',
      subscribe,
      settingsGet: (defaults) => call('settingsGet', { defaults }),
      settingsSet: (obj) => call('settingsSet', { values: obj }),
      bridge: (path, opts = {}) => call('bridge', { path, method: opts.method || 'GET', body: opts.body || '' }),
      nav: (url) => call('nav', { url }),
      extract: () => call('extract', { source: 'JSON.stringify((' + MB.extractor.toString() + ')())' }),
      done: () => call('done', {}),
      async abort() { await call('done', {}); emit({ kind: 'closed' }); },
      pickFolder: (start) => call('pickFolder', { start: start || '' }),
      openExternal: (url) => call('openExternal', { url }),
      appCall: call,
    };
  };

  MB.platformReady = window.ipc ? Promise.resolve(makeApp()) : Promise.reject(new Error('Ten panel działa tylko w aplikacji MegaBypass.'));
  MB.platformReady.then((p) => { MB.platform = p; }).catch(() => {});
})();
