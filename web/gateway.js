// 网关页：配对登录，然后经 WebSocket 订阅只读总览。令牌只放在 localStorage，不进地址栏。
import { overview, base } from "./views.js";
import { mountMap } from "./map.js";

const KEY = "mw-console-token";
const app = document.getElementById("app");
const where = document.getElementById("where");
const logout = document.getElementById("logout");
document.getElementById("tz").textContent = Intl.DateTimeFormat().resolvedOptions().timeZone;
let data = null;
let socket = null;

let unmount = null;

function render(pushed = false) {
  if (!data) return;
  const parts = location.hash.replace(/^#\/?/, "").split("/");
  if (pushed && parts[0] === "map") return; // 总览推送不重置地图
  if (unmount) { unmount(); unmount = null; }
  if (parts[0] === "map") {
    where.textContent = "地图";
    app.textContent = "加载地图…";
    mountMap(app, localStorage.getItem(KEY)).then(u => { unmount = u; }, () => { app.textContent = "这个网关没有开放地图。"; });
    return;
  }
  if (parts[0] === "base") {
    app.innerHTML = base(data, Number(parts[1]), Number(parts[2]));
    where.textContent = "基地";
  } else {
    app.innerHTML = overview(data);
    where.textContent = "总览";
  }
}

function showPair(message) {
  closeSocket();
  data = null;
  logout.hidden = true;
  where.textContent = "配对";
  app.innerHTML = `<form class="card" id="pair">
    <p>在游戏里打开网页控制台，取得 8 位配对码，五分钟内有效，只能用一次。</p>
    <label>配对码 <input id="code" maxlength="8" autocomplete="off" required></label>
    <label>设备名称 <input id="name" maxlength="24" value="浏览器"></label>
    <button>配对</button>
    <p id="msg" class="bad" role="status"></p></form>`;
  document.getElementById("msg").textContent = message || "";
  document.getElementById("pair").addEventListener("submit", async event => {
    event.preventDefault();
    const res = await fetch("/api/pair", {
      method: "POST",
      cache: "no-store",
      body: JSON.stringify({ code: event.target.code.value.trim(), name: event.target.name.value })
    });
    if (!res.ok) return showPair(await res.text());
    localStorage.setItem(KEY, (await res.json()).token);
    start();
  });
}

function closeSocket() {
  if (socket) { socket.onclose = null; socket.close(); socket = null; }
}

function connect(token, delay = 1000) {
  closeSocket();
  const ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/ws");
  socket = ws;
  ws.onopen = () => ws.send(JSON.stringify({ token }));
  ws.onmessage = event => {
    const msg = JSON.parse(event.data);
    if (msg.type === "view") {
      data = msg.data;
      render(true);
    } else if (msg.type === "error") {
      localStorage.removeItem(KEY);
      showPair("登录已失效，请重新配对。");
    }
  };
  ws.onclose = () => { if (socket === ws) setTimeout(() => socket === ws && connect(token, Math.min(delay * 2, 30000)), delay); };
}

async function start() {
  const token = localStorage.getItem(KEY);
  if (!token) return showPair();
  const res = await fetch("/api/overview", { headers: { Authorization: "Bearer " + token }, cache: "no-store" });
  if (res.status === 401) {
    localStorage.removeItem(KEY);
    return showPair("登录已失效，请重新配对。");
  }
  if (!res.ok) { app.textContent = await res.text(); return; }
  data = await res.json();
  logout.hidden = false;
  render();
  connect(token);
}

logout.addEventListener("click", async () => {
  const token = localStorage.getItem(KEY);
  localStorage.removeItem(KEY);
  closeSocket();
  if (token) await fetch("/api/logout", { method: "POST", headers: { Authorization: "Bearer " + token } });
  showPair();
});
window.addEventListener("hashchange", () => render());
start().catch(e => { app.textContent = String(e); });
