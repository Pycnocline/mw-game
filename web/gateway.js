// 网关页：配对登录，然后经 WebSocket 订阅只读总览。令牌只放在 localStorage，不进地址栏。
import { overview, base } from "./views.js";
import { mountMap } from "./map.js";
import { mountCamera } from "./camera.js";
import { watchAlerts } from "./camera-alerts.js";
import { createQueue } from "./intents.js";
import { mountCommands } from "./commands.js";
import { mountRehearsal } from "./rehearsal.js";

const KEY = "mw-console-token";
const WHO = "mw-console-who";
const queue = createQueue(localStorage, (path, init) => fetch(path, init));
const who = () => {
  const token = localStorage.getItem(KEY);
  const saved = JSON.parse(localStorage.getItem(WHO) || "null");
  return token && saved ? { ...saved, token } : null;
};
const app = document.getElementById("app");
const where = document.getElementById("where");
const logout = document.getElementById("logout");
document.getElementById("tz").textContent = Intl.DateTimeFormat().resolvedOptions().timeZone;
let data = null;
let socket = null;

let unmount = null;
let unwatch = null;

function stopAlerts() {
  if (unwatch) { unwatch(); unwatch = null; }
}

function render(pushed = false) {
  const parts = location.hash.replace(/^#\/?/, "").split("/");
  // 指令和预演不靠总览数据，游戏没开也能用。
  const offline = parts[0] === "orders" || parts[0] === "rehearsal";
  if (pushed && (parts[0] === "map" || parts[0] === "camera" || offline)) return; // 总览推送不重置地图、监控和表单
  if (!data && !(offline && who())) return;
  if (unmount) { unmount(); unmount = null; }
  if (offline) {
    where.textContent = parts[0] === "orders" ? "指令" : "离线预演";
    if (!who()) { app.textContent = "这个登录缺少设备信息，请退出后重新配对。"; return; }
    unmount = (parts[0] === "orders" ? mountCommands(app, queue, who) : mountRehearsal(app, queue, who)) || null;
    return;
  }
  if (parts[0] === "map") {
    where.textContent = "地图";
    app.textContent = "加载地图…";
    mountMap(app, localStorage.getItem(KEY)).then(u => { unmount = u; }, () => { app.textContent = "这个网关没有开放地图。"; });
    return;
  }
  if (parts[0] === "camera") {
    where.textContent = "监控";
    app.textContent = "加载监控…";
    const id = parts[1] === undefined ? undefined : decodeURIComponent(parts[1]);
    mountCamera(app, localStorage.getItem(KEY), id).then(u => { unmount = u; }, () => { app.textContent = "这个网关没有开放监控。"; });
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
  stopAlerts();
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
    const paired = await res.json();
    localStorage.setItem(KEY, paired.token);
    localStorage.setItem(WHO, JSON.stringify({ account: paired.account, device: paired.device }));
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
  ws.onopen = () => {
    ws.send(JSON.stringify({ token }));
    delay = 1000;
    queue.flush(who());
  };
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
  let res;
  try {
    res = await fetch("/api/overview", { headers: { Authorization: "Bearer " + token }, cache: "no-store" });
  } catch {
    app.innerHTML = `<p class="card">连不上游戏。可以到<a href="#/orders">指令</a>页先记下要做的事，或到<a href="#/rehearsal">预演</a>页用上次的快照推演。</p>`;
    logout.hidden = false;
    if (/^#\/(orders|rehearsal)/.test(location.hash)) render();
    setTimeout(() => { if (!data) start(); }, 10000);
    return;
  }
  if (res.status === 401) {
    localStorage.removeItem(KEY);
    return showPair("登录已失效，请重新配对。");
  }
  if (!res.ok) { app.textContent = await res.text(); return; }
  data = await res.json();
  logout.hidden = false;
  render();
  connect(token);
  stopAlerts();
  unwatch = watchAlerts(token);
}

logout.addEventListener("click", async () => {
  const token = localStorage.getItem(KEY);
  localStorage.removeItem(KEY);
  localStorage.removeItem(WHO);
  closeSocket();
  stopAlerts();
  if (token) await fetch("/api/logout", { method: "POST", headers: { Authorization: "Bearer " + token } });
  showPair();
});
window.addEventListener("hashchange", () => render());
// 只有回环地址和 HTTPS 允许 Service Worker；其他情况下页面照常用，只是游戏关了打不开。
navigator.serviceWorker?.register("sw.js").catch(() => {});
start().catch(e => { app.textContent = String(e); });
