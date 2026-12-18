import { overview, base, pair } from "./views.js";

const app = document.getElementById("app");
const where = document.getElementById("where");
document.getElementById("tz").textContent = Intl.DateTimeFormat().resolvedOptions().timeZone;
let data = null;

function render() {
  const parts = location.hash.replace(/^#\/?/, "").split("/");
  if (parts[0] === "base") {
    app.innerHTML = base(data, Number(parts[1]), Number(parts[2]));
    where.textContent = "基地";
  } else if (parts[0] === "pair") {
    app.innerHTML = pair();
    where.textContent = "配对";
  } else {
    app.innerHTML = overview(data);
    where.textContent = "总览";
  }
}

async function main() {
  const res = await fetch("mock/views.json");
  if (!res.ok) throw new Error("无法加载样例视图：" + res.status);
  data = await res.json();
  window.addEventListener("hashchange", render);
  render();
}

main().catch(e => { app.textContent = String(e); });
