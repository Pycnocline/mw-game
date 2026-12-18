// 显示格式：时间一律按浏览器时区显示，数据里是整数毫秒。
export function esc(s) {
  return String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}
export function clock(ms, offsetMin = -new Date().getTimezoneOffset()) {
  const m = Math.floor(ms / 60000) + offsetMin;
  const d = Math.floor(m / 1440), r = ((m % 1440) + 1440) % 1440;
  const p = n => String(n).padStart(2, "0");
  return `第 ${d} 天 ${p(Math.floor(r / 60))}:${p(r % 60)}`;
}
export function ago(nowMs, thenMs) {
  const s = Math.max(0, Math.floor((nowMs - thenMs) / 1000));
  if (s < 60) return `${s} 秒前`;
  if (s < 3600) return `${Math.floor(s / 60)} 分钟前`;
  return `${Math.floor(s / 3600)} 小时前`;
}
export function pct(a, b) { return b > 0 ? Math.min(100, Math.floor((a * 100) / b)) : 0; }
