// 离线预演页：同步一份工厂快照存在本机，推演“再跑 N 小时”和“加上排队的指令会怎样”。
// 只读：结果不会写回任何地方。
import { esc } from "./format.js";
import { describe } from "./commands.js";

const DB = "mw-rehearsal";
const REASONS = {
  paused: ["", "过压", "档位不符", "无供电", "电量不足", "端口限流", "线路过载", "远程链路过载", "母线过载"],
  idle: ["", "无订单", "档位太低", "缺输入", "输出满", "槽位忙", "缺流体", "流体满"]
};
const STATES = { running: "运转", paused: "停摆", idle: "闲置" };
const ERRORS = {
  partial_access: "工厂里有你没有写权限的区域，不能拍快照。",
  no_access: "没有网页权限。",
  not_supported: "这个宿主不提供工厂快照。",
  too_frequent: "同步得太频繁，几秒后再试。"
};

function store(mode, run) {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open(DB, 1);
    open.onupgradeneeded = () => open.result.createObjectStore("s");
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const tx = open.result.transaction("s", mode);
      const req = run(tx.objectStore("s"));
      tx.oncomplete = () => { open.result.close(); resolve(req.result); };
      tx.onerror = () => reject(tx.error);
    };
  });
}

async function sync(who) {
  const res = await fetch("/api/snapshot", { headers: { Authorization: "Bearer " + who.token }, cache: "no-store" });
  if (!res.ok) {
    const reason = await res.text();
    throw new Error(ERRORS[reason] || reason);
  }
  const saved = { at: Date.now(), account: who.account, bytes: await res.arrayBuffer() };
  await store("readwrite", s => s.put(saved, "snapshot"));
  return saved;
}

export function stopped(report) {
  const out = new Map();
  for (const m of report.machines) {
    if (m.state === "running") continue;
    const item = m.reason_item ? " " + (report.names[m.reason_item] || m.reason_item) : "";
    const why = `${report.names[m.block.replace("base:", "")] || m.block}：${STATES[m.state]} ${REASONS[m.state]?.[m.reason] || ""}${item}`;
    if (!out.has(why)) out.set(why, []);
    out.get(why).push(m.pos.join(" "));
  }
  return out;
}

function tables(now, base, changed) {
  const names = { ...now.names, ...base.names, ...(changed?.names || {}) };
  const keys = [...new Set([now, base, changed].flatMap(r => r ? Object.keys(r.totals) : []))].sort();
  const cell = (r, k) => `<td>${r.totals[k] || 0}</td>`;
  const rows = keys.map(k => `<tr><th>${esc(names[k] || k)}</th>${cell(now, k)}${cell(base, k)}${changed ? cell(changed, k) : ""}</tr>`).join("");
  const last = changed || base;
  const halts = [...stopped(last)].map(([why, at]) => `<li>${esc(why)}（${at.length} 台：${esc(at.slice(0, 4).join("；"))}）</li>`).join("");
  return `<section class="card"><b>库存（机器与箱子内，不含管道在途）</b><table>
      <tr><th>物品</th><th>快照时</th><th>照现状</th>${changed ? "<th>加上改动</th>" : ""}</tr>${rows}</table></section>
    <section class="card"><b>到时没在运转的机器</b><ul>${halts || "<li>没有</li>"}</ul></section>`;
}

function run(job, progress) {
  return new Promise((resolve, reject) => {
    const worker = new Worker("rehearsal-worker.js", { type: "module" });
    worker.onmessage = ({ data }) => {
      if (data.progress !== undefined) return progress(data.progress);
      worker.terminate();
      data.error ? reject(new Error(data.error)) : resolve(data);
    };
    worker.onerror = e => { worker.terminate(); reject(new Error(e.message)); };
    worker.postMessage(job);
  });
}

export function mountRehearsal(el, queue, who) {
  el.innerHTML = `<section class="card"><b>离线预演</b> <span class="tag">预演，不会改动游戏</span>
      <p class="dim">快照存在这台设备上，断开后照样能算。其间别人改了工厂，实际结果会不同。</p>
      <p><button data-do="sync">同步快照</button> <span id="synced"></span></p>
      <label>往后推演小时数 <input id="hours" type="number" min="1" max="48" value="8"></label>
      <label><input id="with" type="checkbox" checked> 加上意图队列里还没执行的改动</label>
      <p><button data-do="run">开始预演</button> <span id="state" role="status"></span></p></section>
    <div id="result"></div>`;
  const $ = q => el.querySelector(q);
  let saved = null;
  const show = () => {
    if (!$("#synced")) return;
    $("#synced").textContent = saved ? `快照时间 ${new Date(saved.at).toLocaleString()}` : "还没有快照";
    $("[data-do=run]").disabled = !saved;
  };
  store("readonly", s => s.get("snapshot")).then(s => { saved = s || null; show(); });
  const click = async event => {
    const what = event.target.dataset.do;
    if (!what) return;
    const state = $("#state");
    event.target.disabled = true;
    try {
      if (what === "sync") {
        state.textContent = "同步中…";
        saved = await sync(who());
        state.textContent = "";
      } else {
        const hours = Math.min(48, Math.max(1, Number($("#hours").value) || 1));
        const changes = $("#with").checked
          ? queue.items().filter(i => i.account === saved.account && (i.status === "queued" || i.status === "confirm")).map(i => i.cmd)
          : [];
        const job = list => ({ wasm: "rehearsal.wasm", snapshot: saved.bytes, changes: list, ms: hours * 3600000 });
        const progress = label => p => { state.textContent = `${label} ${Math.round(p * 100)}%`; };
        const base = await run(job([]), progress("照现状推演"));
        const changed = changes.length ? await run(job(changes), progress("加上改动推演")) : null;
        const refused = (changed?.refused || []).map(r => `<li class="bad">${esc(describe(r.change))}：${esc(r.reason)}</li>`).join("");
        state.textContent = `${hours} 小时后`;
        $("#result").innerHTML = (refused ? `<ul>${refused}</ul>` : "") + tables(base.start, base.end, changed?.end);
      }
    } catch (error) {
      state.textContent = error.message;
    } finally {
      event.target.disabled = false;
      show();
    }
  };
  el.addEventListener("click", click);
  return () => el.removeEventListener("click", click);
}
