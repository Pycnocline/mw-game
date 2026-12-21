// 意图队列：离线时记下指令，连上后逐条走和在线时相同的 /api/command。回执只存在本机。
// 独立服务端把回执存盘，单机网关的幂等表只在内存里、重启后同一编号会再执行一次，所以
// “发出去了但没收到回执”的指令不自动重发，留给玩家核对后决定。

const KEY = "mw-intents";
const MAX = 100;

export function createQueue(storage, fetcher, now = () => Date.now()) {
  const read = () => {
    try { return JSON.parse(storage.getItem(KEY)) || { op: 0, items: [] }; } catch { return { op: 0, items: [] }; }
  };
  const state = read();
  // 上次页面在发送途中关掉，结果未知。
  for (const item of state.items) if (item.status === "sending") item.status = "unknown";
  const listeners = new Set();
  const save = () => {
    storage.setItem(KEY, JSON.stringify(state));
    for (const f of listeners) f();
  };
  let busy = false;

  function add(account, cmd) {
    if (state.items.length >= MAX) {
      const done = state.items.findIndex(i => i.status === "done" || i.status === "failed");
      if (done < 0) throw new Error("队列已满");
      state.items.splice(done, 1);
    }
    // 设备内递增且不超过 2^40。
    state.op = Math.max(state.op + 1, Math.floor(now() / 1000) * 100);
    const item = { op: state.op, account, cmd, status: "queued", at: now(), note: "" };
    state.items.push(item);
    save();
    return item;
  }

  const envelope = (item, who) => ({
    account: who.account, device: who.device, op: item.op,
    scope: { team: who.account, base: 1 }, expect: null, cmd: item.cmd
  });

  // 返回 false 表示这一轮不用再发后面的了。
  async function send(item, who, ticket) {
    const body = envelope(item, who);
    item.status = "sending";
    save();
    let res, answer = {};
    try {
      res = await fetcher(ticket ? "/api/command/confirm" : "/api/command", {
        method: "POST",
        headers: { Authorization: "Bearer " + who.token },
        cache: "no-store",
        body: JSON.stringify(ticket ? { ticket, envelope: body } : body)
      });
    } catch {
      item.status = "unknown";
      save();
      return false;
    }
    try { answer = await res.json(); } catch { answer = {}; }
    let more = true;
    if (res.status === 200 && answer.ok) {
      Object.assign(item, { status: "done", note: JSON.stringify(answer.result) });
    } else if (res.status === 202) {
      Object.assign(item, { status: "confirm", ticket: answer.ticket, note: "需要确认" });
    } else if (res.status === 429 || res.status === 401 || answer.reason === "starting") {
      // 宿主还在恢复上次的状态时稍后用同一编号重发。
      item.status = "queued";
      more = false;
    } else {
      Object.assign(item, { status: "failed", note: answer.reason || `HTTP ${res.status}` });
    }
    save();
    return more;
  }

  async function reachable() {
    try { return (await fetcher("/api/mode", { cache: "no-store" })).ok; } catch { return false; }
  }

  // 按记录顺序发排队中的指令。别的账户记下的不发。
  async function flush(who) {
    if (busy || !who) return;
    busy = true;
    try {
      for (const item of state.items) {
        if (item.status !== "queued" || item.account !== who.account) continue;
        if (!(await reachable()) || !(await send(item, who))) break;
      }
    } finally {
      busy = false;
    }
  }

  // 玩家点“确认”：票据过期就回到队列重新取票。
  async function confirm(op, who) {
    const item = state.items.find(i => i.op === op && i.status === "confirm");
    if (!item || busy || !(await reachable())) return;
    busy = true;
    try {
      await send(item, who, item.ticket);
      if (item.status === "failed" && item.note.startsWith("ticket_")) {
        item.status = "queued";
        save();
      }
    } finally {
      busy = false;
    }
  }

  function retry(op) {
    const item = state.items.find(i => i.op === op && (i.status === "unknown" || i.status === "failed"));
    if (item) { item.status = "queued"; item.note = ""; save(); }
  }

  function remove(op) {
    const i = state.items.findIndex(x => x.op === op && x.status !== "sending");
    if (i >= 0) { state.items.splice(i, 1); save(); }
  }

  return {
    add, flush, confirm, retry, remove,
    items: () => state.items,
    onChange: f => { listeners.add(f); return () => listeners.delete(f); }
  };
}
