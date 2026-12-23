// 让页面在游戏没开时也打得开：先走网络，连不上才用上次存下的页面和预演模块。接口不缓存。
const CACHE = "mw-console-1";
const SHELL = ["./", "gateway.js", "views.js", "format.js", "map.js", "map-tiles.js", "commands.js", "vault.js", "intents.js",
  "camera.js", "camera-frame.js", "camera-gl.js", "camera-alerts.js",
  "rehearsal.js", "rehearsal-worker.js", "style.css", "console.css", "rehearsal.wasm"];

self.addEventListener("install", event => {
  event.waitUntil(caches.open(CACHE).then(c => Promise.all(SHELL.map(p => c.add(p).catch(() => {})))));
});

self.addEventListener("fetch", event => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET" || url.pathname.startsWith("/api/") || url.pathname === "/ws") return;
  event.respondWith(fetch(event.request).then(res => {
    if (res.ok) {
      const copy = res.clone();
      caches.open(CACHE).then(c => c.put(event.request, copy));
    }
    return res;
  }, () => caches.match(event.request)));
});
