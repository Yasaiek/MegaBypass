// MegaBypass by Yasaiek – połączenie panelu z aplikacją (MegaBypass.pyw, klasa Backend).
(() => {
  const MB = globalThis.MB;
  const subs = new Set();
  const emit = (ev) => subs.forEach((f) => { try { f(ev); } catch (e) { console.error(e); } });
  const subscribe = (cb) => { subs.add(cb); return () => subs.delete(cb); };

  // --------------------------------------------------------------- aplikacja
  const makeApp = () =>
    new Promise((resolve) => {
      // eslint-disable-next-line no-undef
      new QWebChannel(qt.webChannelTransport, (channel) => {
        const backend = channel.objects.backend;
        const pending = new Map();
        let seq = 1;
        backend.reply.connect((id, json) => {
          const p = pending.get(id);
          if (!p) return;
          pending.delete(id);
          let v = null;
          try { v = JSON.parse(json); } catch (e) {}
          if (v && v.__error) p.reject(new Error(v.__error)); else p.resolve(v);
        });
        backend.event.connect((json) => { try { emit(JSON.parse(json)); } catch (e) {} });
        const call = (method, args = {}) =>
          new Promise((res, rej) => {
            const id = seq++;
            pending.set(id, { resolve: res, reject: rej });
            backend.call(id, method, JSON.stringify(args));
          });
        resolve({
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
        });
      });
    });

  const isApp = typeof qt !== 'undefined' && qt.webChannelTransport && typeof QWebChannel !== 'undefined';
  MB.platformReady = isApp ? makeApp() : Promise.reject(new Error('Ten panel działa tylko w aplikacji MegaBypass.'));
  MB.platformReady.then((p) => { MB.platform = p; }).catch(() => {});
})();
