// 默认从本机年表接口读取。显式预览入口保留给独立的静态页面开发。
let overview, base, pair;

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
  if (new URLSearchParams(location.search).get("preview") !== "1") {
    await import("./console.js");
    return;
  }
  ({ overview, base, pair } = await import("./views.js"));
  document.getElementById("home").textContent = "控制台样例";
  const res = await fetch("mock/views.json");
  if (!res.ok) throw new Error("无法加载样例视图：" + res.status);
  data = await res.json();
  window.addEventListener("hashchange", render);
  render();
}

main().catch(e => { app.textContent = String(e); });
