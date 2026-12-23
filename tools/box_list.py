"""把格子表写成长方体清单；格式见 `crates/mw-world/src/boxlist.rs`。

`cells` 是 `{(x, y, z): 键}`。长方体先沿 x、再沿 z、再沿 y 尽量扩大；左右对称的部分可以只写一半。
"""


def _boxes(cells):
    left = dict(cells)
    out = []
    for p in sorted(cells, key=lambda p: (p[1], p[2], p[0])):
        key = left.get(p)
        if key is None:
            continue
        lo, hi = list(p), list(p)
        for axis in (0, 2, 1):
            while True:
                spans = [range(lo[i], hi[i] + 1) for i in range(3)]
                spans[axis] = (hi[axis] + 1,)
                if not all(left.get((x, y, z)) == key for x in spans[0] for y in spans[1] for z in spans[2]):
                    break
                hi[axis] += 1
        for x in range(lo[0], hi[0] + 1):
            for y in range(lo[1], hi[1] + 1):
                for z in range(lo[2], hi[2] + 1):
                    del left[(x, y, z)]
        out.append((key, *lo, *hi))
    return out


def _rows(cells):
    plain = [(*box, "") for box in _boxes(cells)]
    both = {p for p, key in cells.items() if cells.get((-p[0], p[1], p[2])) == key}
    half = {p: cells[p] for p in both if p[0] <= 0}
    rest = {p: key for p, key in cells.items() if p not in both}
    mirrored = [(*box, " m" if box[1] < 0 else "") for box in _boxes(half)]
    mirrored += [(*box, "") for box in _boxes(rest)]
    return min(plain, mirrored, key=len)


def encode(cells):
    """一组格子的清单正文：按键分段，段内按坐标排序。"""
    lines = []
    last = None
    for key, x0, y0, z0, x1, y1, z1, flag in sorted(_rows(cells), key=lambda r: (r[0], r[2], r[3], r[1])):
        if key != last:
            lines.append(f"= {key}\n")
            last = key
        lines.append(f"{x0} {y0} {z0} {x1} {y1} {z1}{flag}\n")
    return "".join(lines)
