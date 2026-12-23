// 库网下单：终端、可做的物品和订单都来自游戏，与游戏里终端看到的是同一份。
// 指令进意图队列，和别的指令走同一条路；这里只读。
import { esc } from "./format.js";

const STATE = {
  running: "进行中", queued: "等待算力", no_power: "缺电", output_full: "产物堆满",
  no_machine: "没有可用机器", machine_busy: "机器忙", overdue: "超时未回料",
  offline: "终端离线", storage_full: "存储已满", cancelling: "撤单中", cancelled: "已撤单",
  done: "完成", keeping: "保持中", keep_short: "保持中（缺料）"
};
const ENDED = new Set(["done", "cancelled"]);
const EVERY_MS = 2000;

export const vaultOrder = (terminal, item, qty) =>
  ({ type: "PlaceOrder", terminal, recipe: item, qty, deadline_ms: null });
export const vaultKeep = (terminal, item, target) =>
  ({ type: "SetTarget", terminal, item, keep_at_least: target, keep_at_most: null });
export const vaultCancel = (terminal, order) => ({ type: "CancelOrder", terminal, order });

export function mountVault(el, queue, who) {
  el.innerHTML = `<form class="card"><b>库网下单</b>
      <label>终端 <select name="terminal"></select></label>
      <label>物品 <select name="item"></select></label>
      <label>数量 <input name="n" type="number" min="1" max="1000000" value="1" required></label>
      <button value="order">下单</button><button value="keep">保持库存</button>
      <p class="dim" role="status">正在读取终端…</p><p class="bad" role="alert"></p></form>
    <section class="card"><b>库网订单</b><table></table></section>`;
  const form = el.querySelector("form");
  const table = el.querySelector("table");
  const note = el.querySelector("[role=status]");
  const bad = el.querySelector(".bad");
  let terminals = [];
  let timer = 0;
  let closed = false;

  const current = () => terminals.find(t => String(t.at) === form.terminal.value);

  // 选项没变就不重建，免得打断正在操作的下拉框。
  function options(select, rows) {
    const html = rows.map(([value, text]) => `<option value="${esc(value)}">${esc(text)}</option>`).join("");
    if (select.dataset.html === html) return;
    const kept = select.value;
    select.dataset.html = html;
    select.innerHTML = html;
    if (rows.some(([value]) => String(value) === kept)) select.value = kept;
  }

  function draw() {
    options(form.terminal, terminals.map(t => [String(t.at), `终端 ${t.at.join(" ")}`]));
    const t = current();
    options(form.item, (t?.items || []).map(i => [i.key, `${i.name}（现有 ${i.stock}）`]));
    for (const b of form.querySelectorAll("button")) b.disabled = !t?.items.length;
    table.innerHTML = (t?.orders || []).map(o => {
      const amount = o.state.startsWith("keep") ? `不少于 ${o.qty}` : `${o.qty}（${o.done}/${o.total} 批）`;
      const stop = ENDED.has(o.state) ? "清掉" : "撤单";
      return `<tr><td>${esc(o.name)}</td><td>${amount}</td><td>${STATE[o.state] || esc(o.state)}</td>
        <td><button data-order="${o.id}">${stop}</button></td></tr>`;
    }).join("") || "<tr><td>没有订单</td></tr>";
  }

  async function load() {
    try {
      const res = await fetch("/api/orders", { headers: { Authorization: "Bearer " + who().token }, cache: "no-store" });
      if (!res.ok) throw new Error(await res.text());
      const body = await res.json();
      terminals = body.terminals;
      note.textContent = body.pending ? "正在读取终端…"
        : !terminals.length ? "没有可下单的终端：要有通电在线、你有权限使用的库网终端。"
        : current()?.items.length === 0 ? "这个终端的网络里还没有工艺卡。" : "";
      draw();
    } catch (e) {
      note.textContent = "读不到终端：" + (e.message || "连不上游戏");
    }
    if (!closed) timer = setTimeout(load, EVERY_MS);
  }

  async function send(cmd) {
    bad.textContent = "";
    try {
      queue.add(who().account, cmd);
      await queue.flush(who());
    } catch (e) {
      bad.textContent = e.message;
    }
  }

  form.addEventListener("submit", event => {
    event.preventDefault();
    const t = current();
    const n = Number(form.n.value);
    if (!t || !form.item.value || !Number.isInteger(n) || n < 1) return;
    send((event.submitter?.value === "keep" ? vaultKeep : vaultOrder)(t.at, form.item.value, n));
  });
  form.terminal.addEventListener("change", draw);
  table.addEventListener("click", event => {
    const id = event.target.dataset.order;
    const t = current();
    if (id !== undefined && t) send(vaultCancel(t.at, Number(id)));
  });
  draw();
  load();
  return () => { closed = true; clearTimeout(timer); };
}
