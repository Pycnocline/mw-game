// 世界地图页：画布、拖动缩放、维度切换、图层与坐标搜索。只读，只走 /api/map。
import { TILE, TileCache } from "./map-tiles.js";
import { esc } from "./format.js";

export async function mountMap(app, token) {
  const auth = { headers: { Authorization: "Bearer " + token }, cache: "no-store" };
  const dims = (await (await fetch("/api/map/dims", auth)).json()).dims;
  app.innerHTML = `<h1>世界地图</h1>
    <p class="map-bar"><label>维度 <select id="dim">${dims.map(d => `<option>${esc(d)}</option>`).join("")}</select></label>
    <label><input type="checkbox" id="l-claims" checked> 领地</label>
    <label><input type="checkbox" id="l-waypoints" checked> 路标</label>
    <label><input type="checkbox" id="l-cameras" checked> 探头</label>
    <form id="go" style="display:inline"><input id="coords" placeholder="x z" size="12" aria-label="坐标"><button>跳转</button></form>
    <span id="pos" class="dim"></span></p>
    <canvas id="map" style="width:100%;height:65vh;background:#1b1d22;touch-action:none"></canvas>`;
  const cv = app.querySelector("#map"), ctx = cv.getContext("2d");
  const st = { x: 0, z: 0, scale: 2, dim: dims[0], layers: {} }; // scale：每个方块占几个像素
  let ws = null, raf = 0;
  const redraw = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; draw(); }); };
  const cache = new TileCache(token, redraw);

  async function loadLayers() {
    for (const kind of ["claims", "waypoints", "cameras"]) {
      const res = await fetch(`/api/map/${st.dim}/layer/${kind}`, auth);
      st.layers[kind] = res.ok ? (await res.json()).markers : [];
    }
    redraw();
  }

  function draw() {
    const r = cv.getBoundingClientRect(), dpr = devicePixelRatio || 1;
    cv.width = Math.round(r.width * dpr); cv.height = Math.round(r.height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, r.width, r.height);
    const level = Math.max(0, Math.min(4, Math.ceil(Math.log2(1 / st.scale))));
    const span = TILE << level; // 一块瓦片覆盖的方块数
    const toX = bx => (bx - st.x) * st.scale + r.width / 2, toZ = bz => (bz - st.z) * st.scale + r.height / 2;
    const x0 = Math.floor((st.x - r.width / 2 / st.scale) / span), x1 = Math.floor((st.x + r.width / 2 / st.scale) / span);
    const z0 = Math.floor((st.z - r.height / 2 / st.scale) / span), z1 = Math.floor((st.z + r.height / 2 / st.scale) / span);
    if ((x1 - x0 + 1) * (z1 - z0 + 1) > 120) return;
    for (let tz = z0; tz <= z1; tz++) for (let tx = x0; tx <= x1; tx++) {
      const c = cache.get(st.dim, level, tx, tz);
      if (c) ctx.drawImage(c, toX(tx * span), toZ(tz * span), span * st.scale, span * st.scale);
    }
    if (app.querySelector("#l-claims").checked) {
      ctx.strokeStyle = "#f2c14e"; ctx.fillStyle = "#f2c14e"; ctx.font = "12px sans-serif";
      for (const c of st.layers.claims || []) {
        ctx.strokeRect(toX(c.x), toZ(c.z), c.w * st.scale, c.h * st.scale);
        ctx.fillText(c.name, toX(c.x) + 4, toZ(c.z) + 14);
      }
    }
    if (app.querySelector("#l-waypoints").checked) {
      ctx.fillStyle = "#ff5a5f"; ctx.font = "12px sans-serif";
      for (const w of st.layers.waypoints || []) {
        ctx.beginPath(); ctx.arc(toX(w.x), toZ(w.z), 4, 0, 7); ctx.fill();
        ctx.fillText(w.name, toX(w.x) + 7, toZ(w.z) + 4);
      }
    }
    if (app.querySelector("#l-cameras").checked) {
      ctx.fillStyle = "#4da3ff"; ctx.font = "12px sans-serif";
      for (const c of st.layers.cameras || []) {
        ctx.fillRect(toX(c.x) - 5, toZ(c.z) - 5, 10, 10);
        ctx.fillText(c.name || "探头", toX(c.x) + 8, toZ(c.z) + 4);
      }
    }
  }

  function subscribe() {
    if (ws) { ws.onclose = null; ws.close(); }
    const sock = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
    ws = sock;
    sock.onopen = () => sock.send(JSON.stringify({ token, map: st.dim }));
    sock.onmessage = ev => {
      const m = JSON.parse(ev.data);
      if (m.type === "tile") { cache.stale(m.dim, ...m.tile.slice(0, 3)); redraw(); }
    };
    sock.onclose = () => { if (ws === sock) setTimeout(() => ws === sock && subscribe(), 3000); };
  }

  let drag = null;
  let pressed = null;
  // 点一下（没拖动）探头标记就打开它的画面。
  function cameraAt(e) {
    if (!app.querySelector("#l-cameras").checked) return null;
    const r = cv.getBoundingClientRect();
    return (st.layers.cameras || []).find(c =>
      Math.hypot((c.x - st.x) * st.scale + r.width / 2 - (e.clientX - r.left), (c.z - st.z) * st.scale + r.height / 2 - (e.clientY - r.top)) <= 9);
  }
  cv.addEventListener("pointerdown", e => { pressed = drag = { x: e.clientX, z: e.clientY }; cv.setPointerCapture(e.pointerId); });
  cv.addEventListener("pointermove", e => {
    const r = cv.getBoundingClientRect();
    app.querySelector("#pos").textContent = ` x ${Math.round(st.x + (e.clientX - r.left - r.width / 2) / st.scale)}  z ${Math.round(st.z + (e.clientY - r.top - r.height / 2) / st.scale)}`;
    if (!drag) return;
    st.x -= (e.clientX - drag.x) / st.scale; st.z -= (e.clientY - drag.z) / st.scale;
    drag = { x: e.clientX, z: e.clientY };
    redraw();
  });
  cv.addEventListener("pointerup", e => {
    drag = null;
    const still = pressed && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.z) < 6;
    pressed = null;
    const camera = still && cameraAt(e);
    if (camera) location.hash = `#/camera/${encodeURIComponent(camera.id)}`;
  });
  cv.addEventListener("wheel", e => {
    e.preventDefault();
    st.scale = Math.max(1 / 16, Math.min(16, st.scale * (e.deltaY < 0 ? 1.25 : 0.8)));
    redraw();
  }, { passive: false });
  app.querySelector("#dim").addEventListener("change", e => { st.dim = e.target.value; loadLayers(); subscribe(); redraw(); });
  for (const id of ["#l-claims", "#l-waypoints", "#l-cameras"]) app.querySelector(id).addEventListener("change", redraw);
  app.querySelector("#go").addEventListener("submit", e => {
    e.preventDefault();
    const m = app.querySelector("#coords").value.match(/-?\d+/g);
    if (m && m.length >= 2) { st.x = Number(m[0]); st.z = Number(m[m.length - 1]); redraw(); }
  });
  window.addEventListener("resize", redraw);
  await loadLayers();
  // 路标没有推送消息，定时重取。
  const layerTimer = setInterval(() => loadLayers().catch(() => {}), 5000);
  subscribe();
  redraw();
  return () => { clearInterval(layerTimer); if (ws) { ws.onclose = null; ws.close(); } window.removeEventListener("resize", redraw); };
}
