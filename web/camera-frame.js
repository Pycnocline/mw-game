// 解码监控画面（格式见 mw-camera 的 frame 模块），并把差量叠到当前画面上。

export function decode(buffer) {
  const v = new DataView(buffer);
  let at = 0;
  const u8 = () => v.getUint8(at++);
  const i8 = () => v.getInt8(at++);
  const u16 = () => (at += 2, v.getUint16(at - 2, true));
  const u32 = () => (at += 4, v.getUint32(at - 4, true));
  const i32 = () => (at += 4, v.getInt32(at - 4, true));
  const u64 = () => (at += 8, Number(v.getBigUint64(at - 8, true)));
  const list = (read) => Array.from({ length: u16() }, read);
  if (String.fromCharCode(u8(), u8(), u8(), u8()) !== "MWC1") throw new Error("不是监控画面");
  const kind = u8(), truncated = u8() === 1, rev = u32(), gameMs = u64();
  if (kind === 2) return { kind, truncated, rev, gameMs };
  const triple = (read) => [read(), read(), read()];
  const volume = { origin: triple(i32), axes: triple(() => triple(i8)), size: triple(u8) };
  const pairs = list(() => [u16(), u16()]);
  const machines = list(() => ({ index: u16(), status: u8(), progress: u16(), shortfall: u32() }));
  const cargo = list(() => ({ index: u16(), item: u16(), count: u32() }));
  const actors = list(() => ({ pos: triple(i32).map(n => n / 32), player: u8() === 1, species: u16() }));
  return { kind, truncated, rev, gameMs, volume, pairs, machines, cargo, actors };
}

export function cellPosition(volume, index) {
  const [, w, h] = volume.size;
  const local = [Math.floor(index / (w * h)), Math.floor(index / h) % w, index % h];
  return [0, 1, 2].map(i => volume.origin[i] + local.reduce((sum, n, k) => sum + n * volume.axes[k][i], 0));
}

// 返回新的画面状态；差量接不上时返回 null，调用方应重新订阅取首帧。
export function apply(state, frame) {
  if (frame.kind === 2) return { dark: true, rev: frame.rev, gameMs: frame.gameMs };
  let cells;
  if (frame.kind === 0) {
    cells = new Uint16Array(frame.volume.size.reduce((a, b) => a * b, 1));
    let at = 0;
    for (const [length, block] of frame.pairs) {
      cells.fill(block, at, at + length);
      at += length;
    }
  } else {
    if (!state || state.dark || frame.rev !== state.rev + 1) return null;
    cells = state.cells;
    for (const [index, block] of frame.pairs) cells[index] = block;
  }
  const blocksChanged = frame.kind === 0 || frame.pairs.length > 0;
  return { ...frame, cells, blocksChanged, dark: false };
}
