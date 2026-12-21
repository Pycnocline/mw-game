// 地图瓦片：解码服务端的列数据，缓存并带 ETag 重新验证。令牌只放在请求头里。
export const TILE = 64;
const up = (v, n) => Math.floor((v * 255 + Math.floor((n - 1) / 2)) / (n - 1));

export function decode(buf) {
  const b = new Uint8Array(buf), dv = new DataView(buf);
  if (b.length < 16 || b[0] !== 0x4d || b[1] !== 0x54 || b[2] !== 1) throw new Error("瓦片格式无效");
  const t = { level: b[3], tx: dv.getInt32(4, true), tz: dv.getInt32(8, true), base: dv.getInt32(12, true),
    color: new Uint8Array(TILE * TILE), rel: new Uint8Array(TILE * TILE) };
  let at = 0;
  for (let i = 16; i + 2 < b.length + 0 && at < TILE * TILE; i += 3) {
    const n = b[i] + 1;
    t.color.fill(b[i + 1], at, at + n);
    t.rel.fill(b[i + 2], at, at + n);
    at += n;
  }
  if (at !== TILE * TILE) throw new Error("瓦片数据不完整");
  return t;
}

// 按相邻格的高度差加浅色或深色，让起伏看得出来。未知格保持透明。
export function paint(t) {
  const cv = document.createElement("canvas");
  cv.width = cv.height = TILE;
  const img = new ImageData(TILE, TILE);
  for (let i = 0; i < TILE * TILE; i++) {
    const c = t.color[i];
    if (!c) continue;
    const k = c - 1;
    const left = i % TILE ? t.rel[i - 1] : t.rel[i];
    const shade = Math.max(-40, Math.min(40, (t.rel[i] - left) * 12));
    const rgb = [up(Math.floor(k / 42), 6), up(Math.floor(k / 6) % 7, 7), up(k % 6, 6)];
    for (let j = 0; j < 3; j++) img.data[i * 4 + j] = Math.max(0, Math.min(255, rgb[j] + shade));
    img.data[i * 4 + 3] = 255;
  }
  cv.getContext("2d").putImageData(img, 0, 0);
  return cv;
}

export class TileCache {
  constructor(token, onReady) {
    this.token = token;
    this.onReady = onReady;
    this.tiles = new Map(); // key -> { etag, canvas, loading, stale }
  }
  key(dim, l, x, z) { return `${dim}/${l}/${x}/${z}`; }
  get(dim, l, x, z) {
    const k = this.key(dim, l, x, z);
    let e = this.tiles.get(k);
    if (!e) { e = { etag: null, canvas: null, loading: false, stale: true }; this.tiles.set(k, e); }
    if (e.stale && !e.loading) this.load(k, e, `/api/map/${dim}/tile/${l}/${x}/${z}`);
    return e.canvas;
  }
  stale(dim, l, x, z) {
    const e = this.tiles.get(this.key(dim, l, x, z));
    if (e) e.stale = true;
  }
  async load(k, e, path) {
    e.loading = true;
    try {
      const headers = { Authorization: "Bearer " + this.token };
      if (e.etag) headers["If-None-Match"] = e.etag;
      const res = await fetch(path, { headers, cache: "no-store" });
      e.stale = false;
      if (res.status === 200) {
        e.etag = res.headers.get("ETag");
        e.canvas = paint(decode(await res.arrayBuffer()));
        this.onReady();
      }
    } catch (_) {
      e.stale = false; // 失败时保留旧图，等下次平移再试
      setTimeout(() => { e.stale = true; }, 5000);
    } finally {
      e.loading = false;
    }
  }
}
