// 监控页：探头列表和单个探头的实时画面。只读；令牌与总览页共用。
import { esc } from "./format.js";
import { apply, cellPosition, decode } from "./camera-frame.js";
import { createRenderer } from "./camera-gl.js";

const NAMES = ["空闲", "生产中", "缺料", "缺电", "堵塞"];

const clock = ms => {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};

async function listing(token) {
  const res = await fetch("/api/cameras", { headers: { Authorization: "Bearer " + token }, cache: "no-store" });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

function overview(app, cameras, lost = []) {
  const alerts = [
    ...lost.map(c => `${esc(c.name || "未命名探头")}（${c.pos.join(" ")}）已被拆除或破坏，发现于游戏时间 ${clock(c.game_ms)}`),
    ...cameras.filter(c => !c.powered).map(c => `${esc(c.name || "未命名探头")}（${c.pos.join(" ")}）断电`),
  ];
  app.innerHTML = `<h1>监控</h1>${alerts.map(a => `<p class="bad">告警：${a}</p>`).join("")}<div class="grid">${cameras.map(c => `
    <a class="card" href="#/camera/${encodeURIComponent(c.id)}"><b>${esc(c.name || "未命名探头")}</b>
    <div class="dim">${c.pos.join(" ")}</div><div class="${c.powered ? "ok" : "bad"}">${c.powered ? "有电" : "断电"}</div></a>`).join("") || "<p>没有可看的探头。</p>"}</div>`;
}

export async function mountCamera(app, token, id) {
  const { cameras, lost, blocks } = await listing(token);
  if (id === undefined) {
    overview(app, cameras, lost);
    // 列表页自己刷新，断电和被拆的探头几秒内出现告警。
    const timer = setInterval(() => listing(token).then(l => overview(app, l.cameras, l.lost), () => {}), 5000);
    return () => clearInterval(timer);
  }
  const camera = cameras.find(c => c.id === id);
  app.innerHTML = `<h1>${esc(camera?.name || "监控")}</h1>
    <p><a href="#/camera">全部探头</a> <span id="status" class="dim">连接中…</span></p>
    <canvas id="view" style="width:100%;height:65vh;background:#12141a;touch-action:none"></canvas>
    <p id="detail" class="dim">点画面里的机器看详情。拖动旋转，滚轮缩放。</p>`;
  const canvas = app.querySelector("#view"), status = app.querySelector("#status"), detail = app.querySelector("#detail");
  const [index, image] = await Promise.all([
    fetch("/camera-atlas.json").then(r => r.json()),
    new Promise((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error("图集加载失败"));
      img.src = "/camera-atlas.png";
    }),
  ]);
  const renderer = createRenderer(canvas, image, index, blocks);
  let state = null, previous = null, arrived = 0, span = 500, socket = null, closed = false, chosen = null, raf = 0;

  function describe() {
    const m = chosen !== null && state && !state.dark && state.machines.find(x => x.index === chosen);
    if (!m) return;
    detail.textContent = `机器 ${cellPosition(state.volume, m.index).join(" ")}：${NAMES[m.status] || "未知"}，` +
      `进度 ${Math.round(m.progress / 10)}%${m.shortfall ? `，缺 ${m.shortfall}` : ""}`;
  }

  function draw() {
    const mix = Math.min(1, (performance.now() - arrived) / span);
    renderer.draw(state, previous, mix);
    raf = mix < 1 && state && !state.dark && state.actors.length ? requestAnimationFrame(draw) : 0;
  }
  const redraw = () => { if (!raf) raf = requestAnimationFrame(draw); };

  function connect() {
    socket = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`);
    socket.binaryType = "arraybuffer";
    socket.onopen = () => socket.send(JSON.stringify({ token, camera: id }));
    socket.onmessage = event => {
      if (typeof event.data === "string") {
        closed = true;
        status.textContent = JSON.parse(event.data).reason === "no-camera" ? "没有这个探头或无权查看。" : "登录已失效。";
        return;
      }
      const next = apply(state, decode(event.data));
      if (!next) return socket.close();
      if (next.dark) {
        status.textContent = `断电。最后画面于游戏时间 ${clock(next.gameMs)}`;
      } else {
        previous = state && !state.dark ? state : null;
        span = previous ? Math.min(2000, Math.max(100, next.gameMs - previous.gameMs)) : 500;
        arrived = performance.now();
        renderer.set(next);
        status.textContent = `游戏时间 ${clock(next.gameMs)}${next.truncated ? "（画面过大，远处已省略）" : ""}`;
      }
      state = next;
      describe();
      redraw();
    };
    socket.onclose = () => {
      if (closed) return;
      state = null;
      setTimeout(() => { if (!closed) connect(); }, 1000);
    };
  }

  let drag = null, moved = 0;
  canvas.onpointerdown = e => { drag = [e.clientX, e.clientY]; moved = 0; canvas.setPointerCapture(e.pointerId); };
  canvas.onpointermove = e => {
    if (!drag) return;
    const dx = e.clientX - drag[0], dy = e.clientY - drag[1];
    moved += Math.abs(dx) + Math.abs(dy);
    renderer.orbit.yaw -= dx * 0.008;
    renderer.orbit.pitch = Math.max(-1.4, Math.min(1.4, renderer.orbit.pitch + dy * 0.008));
    drag = [e.clientX, e.clientY];
    redraw();
  };
  canvas.onpointerup = e => {
    drag = null;
    if (moved > 6) return;
    const box = canvas.getBoundingClientRect();
    const hit = renderer.pick(state, e.clientX - box.left, e.clientY - box.top);
    chosen = hit ? hit.index : null;
    describe();
  };
  canvas.onwheel = e => {
    e.preventDefault();
    renderer.orbit.distance = Math.max(4, Math.min(100, renderer.orbit.distance * Math.exp(e.deltaY * 0.001)));
    redraw();
  };
  connect();
  return () => {
    closed = true;
    socket?.close();
    cancelAnimationFrame(raf);
  };
}
