"use strict";
// 纯静态：数据来自 data.js（由 mw-wiki 随发版生成），不访问网络。
const D = window.MW_WIKI;
const $ = (id) => document.getElementById(id);
const list = $("list"), detail = $("detail"), q = $("q");

function el(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === "class") e.className = v; else e.setAttribute(k, v);
  }
  for (const k of kids) e.append(k);
  return e;
}

if (!D || D.format !== 1) {
  detail.textContent = "缺少 data.js 或格式不符。请运行 cargo run -p mw-wiki -- target/wiki 生成整个站点。";
} else {
  const byKey = new Map(D.items.map((i) => [i.key, i]));
  const name = (k) => (byKey.get(k) || { name: k }).name;
  const makers = new Map(), users = new Map();
  const push = (m, k, r) => { if (!m.has(k)) m.set(k, []); m.get(k).push(r); };
  const ins = (r) => r.type === "shaped"
    ? [...new Set(r.cells.filter(Boolean))].map((k) => ({ item: k }))
    : r.inputs;
  for (const r of D.recipes) {
    push(makers, r.output.item, r);
    for (const s of ins(r)) push(users, s.item, r);
  }
  const stationName = (s) =>
    s === "hand" ? "随身 2×2" : s === "workbench" ? "工作台 3×3" : D.stations[s] || s;
  const link = (k, n) => el("a", { href: "#" + encodeURIComponent(k) }, (n ? n + "× " : "") + name(k));

  function recipeBox(r, role) {
    const box = el("div", { class: "recipe" });
    const hand = r.station === "hand" || r.station === "workbench";
    const note = r.type === "process" && !hand ? `${r.time_ms / 1000} 秒 · 能量 ${r.energy}`
      : r.type === "shaped" ? "有序" : r.type === "shapeless" ? "无序" : "";
    if (note) box.append(el("div", { class: "dim" }, note));
    if (r.type === "shaped") {
      const g = el("div", { class: "grid" });
      g.style.gridTemplateColumns = `repeat(${r.w},auto)`;
      for (const c of r.cells) g.append(el("span", {}, c ? link(c) : ""));
      box.append(g);
    } else {
      const row = el("div", {});
      r.inputs.forEach((s, i) => { if (i) row.append(" + "); row.append(link(s.item, s.n)); });
      box.append(row);
    }
    const out = el("div", {}, "→ ", link(r.output.item, r.output.n));
    box.append(out);
    return box;
  }

  function section(title, rs) {
    if (!rs || !rs.length) return null;
    const s = el("div", {}, el("h3", {}, `${title}（${rs.length}）`));
    // 按制作地点分组，机器名一目了然。
    const groups = new Map();
    for (const r of rs) push(groups, stationName(r.station), r);
    for (const [st, g] of groups) {
      s.append(el("div", { class: "dim" }, st));
      g.forEach((r) => s.append(recipeBox(r)));
    }
    return s;
  }

  function show(key) {
    const it = byKey.get(key);
    detail.replaceChildren();
    if (!it) { detail.append(el("p", { class: "hint" }, "在左侧选择物品，查看来源、用途与加工机器。")); return; }
    detail.append(el("h2", {}, it.name), el("div", { class: "dim" }, `${it.key} · 堆叠 ${it.stack}`));
    const src = section("怎么得到", makers.get(key));
    const use = section("能做什么", users.get(key));
    const mach = [...new Set((users.get(key) || []).concat(makers.get(key) || [])
      .filter((r) => r.type === "process" && r.station !== "hand" && r.station !== "workbench").map((r) => stationName(r.station)))];
    if (!src && !use) detail.append(el("p", { class: "hint" }, "没有配方记录，可能来自采集或掉落。"));
    if (src) detail.append(src);
    if (use) detail.append(use);
    if (mach.length) detail.append(el("h3", {}, "涉及的加工机器"), el("div", {}, mach.join("、")));
    for (const a of list.querySelectorAll("a")) a.classList.toggle("on", a.dataset.k === key);
  }

  function render() {
    const t = q.value.trim().toLowerCase();
    list.replaceChildren();
    let n = 0;
    for (const it of D.items) {
      if (t && !it.name.toLowerCase().includes(t) && !it.key.toLowerCase().includes(t)) continue;
      if (++n > 500) { list.append(el("p", { class: "hint" }, "结果过多，请继续输入。")); break; }
      const a = el("a", { href: "#" + encodeURIComponent(it.key), "data-k": it.key },
        el("i", { class: "sw", style: `background:#${it.color.toString(16).padStart(6, "0")}` }), it.name);
      list.append(a);
    }
    show(decodeURIComponent(location.hash.slice(1)));
  }
  q.addEventListener("input", render);
  addEventListener("hashchange", () => show(decodeURIComponent(location.hash.slice(1))));
  render();
}
