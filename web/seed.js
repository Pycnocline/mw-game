// 种子预览：在浏览器里用 WebAssembly 生成地形，按和网关相同的瓦片格式解码、着色。
// 没有服务端、不读存档。wasm 由 tools/build_seed_preview.py 生成到本目录。
import { TILE, decode, paint } from "./map-tiles.js";

const el = id => document.getElementById(id);
const status = el("status");
let wasm = null;

async function load() {
  if (wasm) return wasm;
  const res = await fetch("seed-preview.wasm");
  if (!res.ok) throw new Error("找不到 seed-preview.wasm，先运行 python3 -B tools/build_seed_preview.py");
  const bytes = await res.arrayBuffer();
  wasm = { ...(await WebAssembly.instantiate(bytes, {})).instance.exports, size: bytes.byteLength };
  return wasm;
}

function tile(w, seed, tx, tz) {
  const lo = Number(BigInt.asUintN(32, seed)), hi = Number(BigInt.asUintN(32, seed >> 32n));
  if (w.mwp_tile(lo, hi, tx, tz) !== 0) throw new Error("瓦片坐标超出范围");
  const bytes = new Uint8Array(w.memory.buffer, w.mwp_out_ptr(), w.mwp_out_len()).slice();
  return decode(bytes.buffer);
}

async function render() {
  let seed;
  try { seed = BigInt.asIntN(64, BigInt(el("seed").value.trim())); } catch (_) { status.textContent = "种子须为整数。"; return; }
  const n = Number(el("span").value), half = n / 2;
  const cv = el("view"), ctx = cv.getContext("2d");
  cv.width = cv.height = n * TILE;
  ctx.imageSmoothingEnabled = false;
  ctx.clearRect(0, 0, cv.width, cv.height);
  status.textContent = "加载生成器…";
  let w;
  try { w = await load(); } catch (e) { status.textContent = e.message; return; }
  const t0 = performance.now();
  for (let tz = 0; tz < n; tz++) for (let tx = 0; tx < n; tx++) {
    await new Promise(r => setTimeout(r, 0)); // 让出主线程，页面保持可操作
    ctx.drawImage(paint(tile(w, seed, tx - half, tz - half)), tx * TILE, tz * TILE);
    status.textContent = `已生成 ${tz * n + tx + 1}/${n * n} 块，用时 ${Math.round(performance.now() - t0)} ms`;
  }
  const ms = Math.round(performance.now() - t0);
  status.textContent = `完成：${n * n} 块瓦片，${w.mwp_chunks_generated()} 个区块，${ms} ms；生成器 ${(w.size / 1024).toFixed(0)} KiB；原点在画面中心。`;
}

el("form").addEventListener("submit", e => { e.preventDefault(); render(); });
render();
