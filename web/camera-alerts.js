// 探头告警推送：拆除或断电时在页面右下角弹出卡片，附当时的画面。对外只有 watchAlerts。
import { apply, decode } from "./camera-frame.js";
import { createRenderer } from "./camera-gl.js";

const SEEN = "mw-console-alerts-seen";
const SHOWN = 3;
const KINDS = { removed: "已被拆除或破坏", "power-lost": "断电了" };

const clock = ms => {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};

const seen = () => JSON.parse(sessionStorage.getItem(SEEN) || "[]");
const key = a => `${a.seq}:${a.game_ms}:${a.id}`;

// 画面用监控页同一套渲染器画到一块屏外画布上，再取成图片。
function pictures(token) {
  let ready = null;
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "position:fixed;left:-9999px;width:320px;height:180px";
  const load = async () => {
    const [index, listing] = await Promise.all([
      fetch("/camera-atlas.json").then(r => r.json()),
      fetch("/api/cameras", { headers: { Authorization: "Bearer " + token }, cache: "no-store" }).then(r => r.json()),
    ]);
    const image = new Image();
    image.src = "/camera-atlas.png";
    await image.decode();
    document.body.append(canvas);
    return { index, blocks: listing.blocks, image };
  };
  return {
    async draw(buffer) {
      const state = apply(null, decode(buffer));
      if (!state || state.dark) return null;
      const { index, blocks, image } = await (ready ||= load());
      const renderer = createRenderer(canvas, image, index, blocks);
      renderer.set(state);
      renderer.draw(state, null, 1);
      return canvas.toDataURL();
    },
    close: () => canvas.remove(),
  };
}

function card(alert) {
  const box = document.createElement("section");
  box.className = "card alert";
  const title = document.createElement("b");
  title.className = "bad";
  title.textContent = `${alert.name || "未命名探头"}${KINDS[alert.kind] || "告警"}`;
  const where = document.createElement("p");
  where.className = "dim";
  where.textContent = `位置 ${alert.pos.join(" ")}，游戏时间 ${clock(alert.game_ms)}`;
  const link = document.createElement("a");
  link.href = alert.kind === "removed" ? "#/camera" : `#/camera/${encodeURIComponent(alert.id)}`;
  link.textContent = "打开监控";
  const close = document.createElement("button");
  close.textContent = "知道了";
  close.onclick = () => {
    sessionStorage.setItem(SEEN, JSON.stringify([...seen(), key(alert)].slice(-64)));
    box.remove();
  };
  box.append(title, where, link, close);
  return box;
}

// 订阅告警，返回停止订阅的函数。网关没有开放监控时静默结束。
export function watchAlerts(token) {
  const panel = document.createElement("div");
  panel.id = "alerts";
  panel.setAttribute("role", "status");
  document.body.append(panel);
  const picture = pictures(token);
  const shown = new Set();
  let socket = null, closed = false, pending = null;

  function connect(delay = 1000) {
    socket = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`);
    socket.binaryType = "arraybuffer";
    socket.onopen = () => { socket.send(JSON.stringify({ token, alerts: true })); delay = 1000; };
    socket.onmessage = event => {
      if (typeof event.data === "string") {
        const message = JSON.parse(event.data);
        if (message.type !== "camera-alert") { closed = true; return; }
        pending = null;
        if (shown.has(key(message)) || seen().includes(key(message))) return;
        shown.add(key(message));
        const box = card(message);
        panel.prepend(box);
        while (panel.children.length > SHOWN) panel.lastChild.remove();
        pending = box;
        return;
      }
      const box = pending;
      pending = null;
      if (!box) return;
      picture.draw(event.data).then(url => {
        if (!url || closed) return;
        const img = document.createElement("img");
        img.src = url;
        img.alt = "告警时的画面";
        box.insertBefore(img, box.querySelector("a"));
      }, () => {});
    };
    socket.onclose = () => {
      if (!closed) setTimeout(() => { if (!closed) connect(Math.min(delay * 2, 30000)); }, delay);
    };
  }
  connect();
  return () => {
    closed = true;
    socket?.close();
    picture.close();
    panel.remove();
  };
}
