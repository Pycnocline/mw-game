// 年表只使用本机宿主返回的过滤视图。令牌和库存不写入本地存储。
const el = id => document.getElementById(id);
const node = (tag, value) => {
  const n = document.createElement(tag);
  if (value !== undefined) n.textContent = value;
  return n;
};

async function request(path, token, body) {
  const response = await fetch(path, {
    method: body === undefined ? "GET" : "POST",
    headers: { Authorization: "Bearer " + token },
    cache: "no-store",
    body
  });
  if (!response.ok) throw new Error(await response.text());
  return response;
}

function card(base, token) {
  const box = node("section");
  box.className = "card";
  box.append(node("b", base.name));
  box.append(node("p", `变更 ${base.changes}　待确认 ${base.pending}　已过期 ${base.expired}`));
  const form = node("form");
  const item = node("input");
  item.placeholder = "物品标识";
  item.required = true;
  item.setAttribute("aria-label", "物品标识");
  const output = node("output");
  form.append(item, node("button", "查询库存"), output);
  form.addEventListener("submit", async event => {
    event.preventDefault();
    try {
      const response = await request("/api/query", token, `!库存 ${item.value.trim()} ${base.name}`);
      output.textContent = `库存 ${await response.text()}`;
    } catch (error) {
      output.textContent = error.message;
    }
  });
  box.append(form);
  const table = node("table");
  const head = node("tr");
  head.append(node("th", "游戏时间（毫秒）"), node("th", "最近变更的方块"));
  table.append(head);
  for (const entry of base.recent) {
    const row = node("tr");
    row.append(node("td", entry.at_ms), node("td", entry.block));
    table.append(row);
  }
  if (base.recent.length) box.append(table);
  return box;
}

el("access").addEventListener("submit", async event => {
  event.preventDefault();
  const token = el("token").value;
  el("token").value = "";
  el("bases").replaceChildren();
  el("where").textContent = "";
  try {
    const response = await request("/api/chronicle", token);
    const data = await response.json();
    el("where").textContent = `截至游戏时间 ${data.now_ms} 毫秒`;
    el("status").textContent = data.bases.length ? "每个基地最多显示最近 32 条变更。" : "当前玩家没有可见的基地。";
    el("bases").replaceChildren(...data.bases.map(base => card(base, token)));
  } catch (error) {
    el("status").textContent = error.message;
  }
});
