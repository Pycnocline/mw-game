// 指令页：下单、选配方、维持库存。在线离线都先进意图队列，连得上就立刻发。
import { esc } from "./format.js";
import { mountVault } from "./vault.js";

const STATUS = { queued: "等待上线", sending: "发送中", confirm: "待确认", done: "已执行", failed: "被拒绝", unknown: "结果未知" };

function describeVault(cmd) {
  const at = `终端 ${cmd.terminal}`;
  if (cmd.type === "PlaceOrder") return `${at} 下单 ${cmd.recipe} × ${cmd.qty}`;
  if (cmd.type === "CancelOrder") return `${at} 撤单 #${cmd.order}`;
  return `${at} 保持 ${cmd.item} 不少于 ${cmd.keep_at_least}`;
}

export function describe(cmd) {
  if (cmd.terminal) return describeVault(cmd);
  if (cmd.type === "PlaceOrder") return `请求桌 ${cmd.desk} 下单 ${cmd.recipe} × ${cmd.qty}`;
  if (cmd.type === "SetRecipe") return `机器 ${cmd.at} ${cmd.recipe === null ? "恢复自动选配方" : "锁定配方 " + cmd.recipe}`;
  return `节点 ${cmd.node} 保持 ${cmd.item} 不少于 ${cmd.keep_at_least}`;
}

export function parsePos(text) {
  const n = text.trim().split(/[\s,，]+/).map(Number);
  if (n.length !== 3 || !n.every(Number.isInteger)) throw new Error("坐标写成三个整数，如 12 64 -3");
  return n;
}

function build(form) {
  const f = new FormData(form);
  const pos = parsePos(f.get("pos"));
  const item = String(f.get("item") || "").trim();
  const n = Number(f.get("n"));
  const type = f.get("type");
  if (type === "SetRecipe") return { type, at: pos, recipe: String(f.get("n")).trim() === "" ? null : n };
  if (!/^\w+$/.test(item)) throw new Error("请填物品标识，如 copper_dust");
  if (!Number.isInteger(n) || n < 1) throw new Error("数量要是正整数");
  if (type === "PlaceOrder") return { type, desk: pos, recipe: item, qty: n, deadline_ms: null };
  return { type, node: pos, item, keep_at_least: n, keep_at_most: null };
}

export function mountCommands(el, queue, who) {
  el.innerHTML = `<div id="vault"></div><form class="card" id="order">
      <b>请求桌与机器</b>
      <label>指令 <select name="type"><option value="PlaceOrder">下单</option><option value="SetRecipe">选配方</option><option value="SetTarget">维持库存</option></select></label>
      <label>坐标（请求桌 / 机器 / 节点） <input name="pos" required placeholder="x y z"></label>
      <label>物品标识 <input name="item" placeholder="选配方时不用填"></label>
      <label>数量 / 配方编号 <input name="n" placeholder="配方留空为自动"></label>
      <button>记下并发送</button><p class="bad" role="status"></p></form>
    <section class="card"><b>意图队列</b><p class="dim">连不上时指令留在这里，连上后按顺序发送，由游戏按同样的规则核对。</p>
      <table></table></section>`;
  const form = el.querySelector("#order");
  const table = el.querySelector("#order + section table");
  const draw = () => {
    table.innerHTML = queue.items().map(i => {
      const buttons = [
        i.status === "confirm" ? `<button data-do="confirm" data-op="${i.op}">确认执行</button>` : "",
        i.status === "unknown" || i.status === "failed" ? `<button data-do="retry" data-op="${i.op}">重发</button>` : "",
        i.status === "sending" ? "" : `<button data-do="remove" data-op="${i.op}">删除</button>`
      ].join("");
      const hint = i.status === "unknown" ? "（可能已经执行过，重发前先到总览或游戏里核对）" : "";
      return `<tr><td>${esc(describe(i.cmd))}</td><td>${STATUS[i.status]}${hint}</td><td>${esc(i.note)}</td><td>${buttons}</td></tr>`;
    }).join("") || "<tr><td>队列是空的</td></tr>";
  };
  form.addEventListener("submit", async event => {
    event.preventDefault();
    const msg = form.querySelector(".bad");
    msg.textContent = "";
    try {
      queue.add(who().account, build(form));
      await queue.flush(who());
    } catch (e) {
      msg.textContent = e.message;
    }
  });
  table.addEventListener("click", async event => {
    const { do: what, op } = event.target.dataset;
    if (what === "confirm") await queue.confirm(Number(op), who());
    if (what === "retry") { queue.retry(Number(op)); await queue.flush(who()); }
    if (what === "remove") queue.remove(Number(op));
  });
  draw();
  const unsubscribe = queue.onChange(draw);
  const unmountVault = mountVault(el.querySelector("#vault"), queue, who);
  return () => { unsubscribe(); unmountVault(); };
}
