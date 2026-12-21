import { esc, clock, ago, pct } from "./format.js";

export function overview(data) {
  const cards = data.territories.map(t => `
    <h2>${esc(t.name)} <span class="tag">${esc(t.role)}</span></h2>
    <div class="grid">${t.bases.map(b => baseCard(data, t, b)).join("")}</div>`).join("");
  return `<h1>我的领地</h1>${cards}`;
}

function baseCard(data, t, b) {
  const alerts = b.alerts.length;
  const lag = b.live ? "实时" : `已结算至 ${clock(b.settled_to_ms)}（${ago(data.now_ms, b.settled_to_ms)}）`;
  const grid = b.power.load > b.power.supply ? `<span class="bad">电网欠供</span>` : `<span class="ok">电网正常</span>`;
  return `<a class="card" href="#/base/${t.team}/${b.id}">
    <b>${esc(b.name)}</b> ${b.public ? '<span class="tag">公开</span>' : ""}
    <div class="dim">${lag}</div>
    <div>${grid} · 告警 <span class="${alerts ? "warn" : "dim"}">${alerts}</span></div>
  </a>`;
}

export function base(data, team, id) {
  const t = data.territories.find(x => x.team === team);
  const b = t && t.bases.find(x => x.id === id);
  if (!b) return `<p class="bad">没有这个基地，或没有权限查看。</p>`;
  const p = b.power;
  return `<h1>${esc(b.name)}</h1>
    <p class="dim">${b.live ? "实时" : "已结算至 " + clock(b.settled_to_ms)} · 视图版本 ${data.version}</p>
    <h2>电网</h2>
    <p>发电 ${p.supply} · 负载 ${p.load} 单位/秒 · 储能 ${p.stored}/${p.capacity}
       · 欠供设备 <span class="${p.unserved_machines ? "bad" : "ok"}">${p.unserved_machines}</span></p>
    <h2>库存</h2>${stock(b)}
    <h2>机器</h2>${machines(b)}
    <h2>订单</h2>${orders(data, b)}
    <h2>告警</h2>${alertList(b)}`;
}

function stock(b) {
  if (!b.stock.length) return `<p class="dim">没有库存数据。</p>`;
  return `<table><tr><th>物品</th><th>数量</th><th>容量</th><th></th></tr>${b.stock.map(s => {
    const w = pct(s.amount, s.capacity);
    return `<tr><td>${esc(s.item)}</td><td>${s.amount}</td><td>${s.capacity}</td>
      <td style="width:35%"><div class="bar ${w >= 90 ? "full" : ""}"><i style="width:${w}%"></i></div></td></tr>`;
  }).join("")}</table>`;
}

function machines(b) {
  if (!b.machines.length) return `<p class="dim">没有机器。</p>`;
  return `<table><tr><th>机器</th><th>状态</th><th>原因</th></tr>${b.machines.map(m => {
    const cls = m.state === "运行" ? "ok" : "warn";
    const why = m.reason ? esc(m.reason) + (m.gap ? `（缺 ${m.gap}）` : "") : "";
    return `<tr><td>${esc(m.label)}</td><td class="${cls}">${esc(m.state)}</td><td>${why}</td></tr>`;
  }).join("")}</table>`;
}

function orders(data, b) {
  if (!b.orders.length) return `<p class="dim">没有进行中的订单。</p>`;
  return `<table><tr><th>配方</th><th>进度</th><th>预计完成</th></tr>${b.orders.map(o =>
    `<tr><td>${esc(o.recipe)}</td><td>${o.done}/${o.qty}</td>
     <td class="${o.late ? "bad" : ""}">${clock(o.eta_ms)}${o.late ? "（将延迟：" + esc(o.late_reason) + "）" : ""}</td></tr>`).join("")}</table>`;
}

function alertList(b) {
  if (!b.alerts.length) return `<p class="dim">没有告警。</p>`;
  return `<table>${b.alerts.map(a =>
    `<tr><td>${clock(a.at_ms)}</td><td class="warn">${esc(a.kind)}</td><td>${esc(a.subject)}${a.count > 1 ? " ×" + a.count : ""}</td></tr>`).join("")}</table>`;
}

export function pair() {
  return `<h1>配对新设备</h1>
    <p>在游戏里打开“控制台”面板，点“配对新设备”，把显示的 8 位配对码填在这里。配对码 5 分钟内有效，只能用一次。</p>
    <p class="dim">（本页仅用于样例预览，真实配对在网关页进行。）</p>`;
}
