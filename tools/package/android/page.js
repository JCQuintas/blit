// What the app adds to the page once it has loaded (docs/decisions/0080; Main.java runs
// this). The page asks the browser to keep the display on while something plays
// (crates/platform/src/wake.rs). A WebView has nobody to grant that, so the app stands in:
// the same thing to ask, answered by the app's own hold on the display. Every asking is
// counted, since the page asks again before it gives back what it had.
(() => {
  const app = window.blitfinApp;
  if (!app || navigator.wakeLock?.blitfin) return;
  let held = 0;
  const request = async () => {
    held += 1;
    app.awake(true);
    const lock = {
      released: false,
      release: async () => {
        if (lock.released) return;
        lock.released = true;
        held -= 1;
        if (held === 0) app.awake(false);
      },
    };
    return lock;
  };
  Object.defineProperty(navigator, "wakeLock", { configurable: true, value: { blitfin: true, request } });
})();
