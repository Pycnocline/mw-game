"""厂区造型的公用零件：盒、厂房、圆筒、球罐、管廊、道路、树，以及写出数据文件。

坐标：x 向东，z 向南，y 是离地高度，y=0 为地面那一层。后放的盖住先放的。
"""
import math


class Site:
    """一座厂区：方块表加机位表。"""

    def __init__(self):
        self.cells = {}
        self.stands = []
        self.views = []
        # 运转的厂区才有：管道往哪边流、开工前哪只柜放什么、哪只罐灌什么、成品进哪只柜。
        self.arrows, self.goods, self.fluids, self.product = [], [], [], None

    def put(self, x, y, z, key):
        self.cells[(round(x), round(y), round(z))] = key

    def box(self, x, y, z, key):
        """`x`、`y`、`z` 各是一个数或闭区间。"""
        span = lambda v: range(v, v + 1) if isinstance(v, int) else range(v[0], v[1] + 1)
        for i in span(x):
            for j in span(y):
                for k in span(z):
                    self.cells[(i, j, k)] = key

    def stand(self, what, x, y, z):
        """一台机器的主格（可带朝向，如 `car_final_t4:south`），或一辆整车（载具图纸名）。最后才放。"""
        self.stands.append((what, x, y, z))

    def view(self, name, eye, look, hours):
        """`eye`、`look` 是机位和看向的点。"""
        dx, dy, dz = (b - a for a, b in zip(eye, look))
        yaw = math.degrees(math.atan2(dx, -dz))
        pitch = math.degrees(math.atan2(dy, math.hypot(dx, dz)))
        self.views.append((name, *eye, round(yaw, 2), round(pitch, 2), hours))

    # ---- 圆形 ----
    def ring(self, cx, cz, r, y, key, thick=1.0):
        n = int(r) + 1
        ys = (y, y) if isinstance(y, int) else y
        for i in range(-n, n + 1):
            for k in range(-n, n + 1):
                d = math.hypot(i, k)
                if r - thick < d + 0.5 <= r + 0.5:
                    self.box(cx + i, ys, cz + k, key)

    def disc(self, cx, cz, r, y, key):
        self.ring(cx, cz, r, y, key, r + 2)

    def tank(self, cx, cz, r, h, body, band, top="metal_block", base=1):
        """立式圆罐：箍、顶盖边沿和护栏。"""
        self.disc(cx, cz, r, (base, base + h), body)
        for y in range(base + 4, base + h, 6):
            self.ring(cx, cz, r, y, band)
        self.disc(cx, cz, r - 1, base + h + 1, top)
        self.ring(cx, cz, r, base + h + 1, "fence_steel")
        for y in range(base, base + h + 1):
            self.put(cx, y, cz + r + 1, "catwalk_ladder_steel")

    def sphere(self, cx, cy, cz, r, key, stripe=None):
        n = int(r) + 1
        for i in range(-n, n + 1):
            for j in range(-n, n + 1):
                for k in range(-n, n + 1):
                    if i * i + j * j + k * k <= (r + 0.3) ** 2:
                        self.put(cx + i, cy + j, cz + k, stripe if stripe and j == 0 else key)

    def dome(self, cx, cz, r, y, key):
        n = int(r) + 1
        for j in range(n + 1):
            for i in range(-n, n + 1):
                for k in range(-n, n + 1):
                    if i * i + (1.4 * j) ** 2 + k * k <= (r + 0.4) ** 2:
                        self.put(cx + i, y + j, cz + k, key)

    def stack(self, cx, cz, r, h, body, stripes=None, lamp="dye_red"):
        """烟囱：上细下粗，顶上三道色带。"""
        for y in range(1, h + 1):
            t = r + (1.5 * (1 - y / 12) if y < 12 else 0) - (0.8 if y > h * 0.6 else 0)
            band = stripes and y > h - 18 and ((h - y) // 3) % 2 == 0
            self.ring(cx, cz, t, y, stripes if band else body, 1.2)
        self.ring(cx, cz, r + 0.4, h - 19, "catwalk_steel")

    # ---- 线形 ----
    def beam(self, a, b, key, w=0):
        """两点之间一根粗 `w` 的梁。"""
        n = int(max(abs(q - p) for p, q in zip(a, b))) or 1
        for i in range(n + 1):
            p = [round(u + (v - u) * i / n) for u, v in zip(a, b)]
            self.box((p[0], p[0] + w), (p[1], p[1] + w), (p[2], p[2] + w), key)

    def gallery(self, a, b, wall, glass, w=4, h=4, leg=14):
        """带窗的斜廊或空中连廊，下面按间距立桁架腿。"""
        axis = 0 if abs(b[0] - a[0]) >= abs(b[2] - a[2]) else 2
        n = abs(b[axis] - a[axis])
        for i in range(n + 1):
            p = [round(u + (v - u) * i / n) for u, v in zip(a, b)]
            for s in range(w + 1):
                for y in range(h + 1):
                    q = [p[0], p[1] + y, p[2]]
                    q[2 - axis] += s
                    edge = s in (0, w)
                    key = wall if y in (0, h) or (edge and i % 6 == 0) else glass if edge else "air"
                    self.put(*q, key)
            if leg and i % leg == leg // 2:
                for s in (0, w):
                    q = [p[0], 0, p[2]]
                    q[2 - axis] += s
                    self.box(q[0], (1, p[1] - 1), q[2], "plant_column")
                for y in range(4, p[1] - 1, 6):
                    q = [p[0], y, p[2]]
                    r = list(q)
                    r[2 - axis] += w
                    self.beam(q, r, "plant_truss")

    def pipe_rack(self, a, b, y, pipes, w=5):
        """水平管廊：两层托架，上面并排走 `pipes` 里的颜色。"""
        axis = 0 if a[0] != b[0] else 1
        lo, hi = sorted((a[axis], b[axis]))
        for t in range(lo, hi + 1):
            at = lambda s, h, key: self.put(*((t, h, a[1] + s) if axis == 0 else (a[0] + s, h, t)), key)
            for s in range(w + 1):
                if (t - lo) % 8 == 0:
                    at(s, y, "plant_truss")
                    at(s, y + 3, "plant_truss")
            if (t - lo) % 8 == 0:
                for h in range(1, y + 4):
                    at(0, h, "plant_column")
                    at(w, h, "plant_column")
            for i, key in enumerate(pipes):
                if key:
                    at(1 + i % (w - 1), y + 1 + 3 * (i // (w - 1)), key)

    # ---- 房屋 ----
    def hall(self, xs, zs, h, wall="plant_wall", roof="plant_roof", base="concrete", accent=None, bay=8,
             bands=((3, 5),), column="plant_column", glass="plant_window_band", parapet=2, floor="concrete"):
        """平顶厂房：柱列凸出墙面一格，带形窗凹在柱间，女儿墙压一道色带。"""
        (x0, x1), (z0, z1) = xs, zs
        self.box(xs, (1, h), zs, "air")
        self.box(xs, 0, zs, floor)
        self.box(xs, h + 1, zs, roof)
        for y in range(1, h + 2 + parapet):
            key = base if y <= 1 else accent if accent and y == h + 1 else wall
            for lo, hi in bands:
                key = glass if lo <= y <= hi else key
            self.box((x0, x1), y, z0, key), self.box((x0, x1), y, z1, key)
            self.box(x0, y, zs, key), self.box(x1, y, zs, key)
        for x in list(range(x0, x1, bay)) + [x1]:
            self.box(x, (1, h + 1), z0 - 1, column), self.box(x, (1, h + 1), z1 + 1, column)
        for z in list(range(z0, z1, bay)) + [z1]:
            self.box(x0 - 1, (1, h + 1), z, column), self.box(x1 + 1, (1, h + 1), z, column)

    def trusses(self, xs, zs, y, step=8, depth=2):
        """屋顶下的桁架，沿 z 跨过厂房。"""
        for x in range(xs[0] + step, xs[1], step):
            for d in range(depth):
                self.box(x, y - d, (zs[0] + 1, zs[1] - 1), "plant_truss")

    def lights(self, xs, zs, y, key="vault_panel_lit_bright", step=(6, 5)):
        for x in range(xs[0] + 3, xs[1] - 1, step[0]):
            for z in range(zs[0] + 3, zs[1] - 1, step[1]):
                self.box((x, x + 2), y, z, key)

    def door(self, x, z, w, h, axis="x", key="air"):
        """门洞，`axis` 是门宽的方向；四周一圈深色框。"""
        for i in range(-1, w + 1):
            for y in range(1, h + 2):
                frame = i in (-1, w) or y == h + 1
                self.put(x + (i if axis == "x" else 0), y, z + (i if axis == "z" else 0), "plant_column" if frame else key)

    def vents(self, xs, zs, y, step=(9, 9)):
        """屋顶风机：方箱上一圈百叶。"""
        for x in range(xs[0], xs[1] - 3, step[0]):
            for z in range(zs[0], zs[1] - 3, step[1]):
                self.box((x, x + 3), (y, y + 1), (z, z + 3), "panel")
                self.box((x + 1, x + 2), y + 2, (z + 1, z + 2), "floor_grate")

    # ---- 场地 ----
    def road(self, xs, zs):
        self.box(xs, 0, zs, "cooled_basalt")
        long_x = xs[1] - xs[0] >= zs[1] - zs[0]
        mid = (zs[0] + zs[1]) // 2 if long_x else (xs[0] + xs[1]) // 2
        a, b = xs if long_x else zs
        for t in range(a + 2, b, 8):
            for d in range(4):
                if t + d < b:
                    self.put(*((t + d, 0, mid) if long_x else (mid, 0, t + d)), "vault_crystal_block")

    def lamp(self, x, z, h=7, key="vault_lamp_lit"):
        self.box(x, (1, h), z, "fence_steel")
        self.put(x, h + 1, z, key)

    def tree(self, x, z, h=5, leaf="leaves_maple", log="log", r=2.6):
        self.box(x, (1, h), z, log)
        for i in range(-3, 4):
            for j in range(-2, 4):
                for k in range(-3, 4):
                    if i * i + 1.3 * j * j + k * k <= r * r + ((x * 7 + i * 3 + z * 5 + k) % 3) * 0.6 and (i or k or j > 0):
                        self.cells.setdefault((x + i, h + j, z + k), leaf)

    # ---- 写出 ----
    def boxes(self):
        """把同种方块并成长方体，减小数据。"""
        left = dict(self.cells)
        for p in sorted(self.cells):
            key = left.get(p)
            if key is None:
                continue
            hi = list(p)
            for axis in (0, 2, 1):
                while True:
                    face = [(p[i], hi[i]) if i != axis else (hi[i] + 1, hi[i] + 1) for i in range(3)]
                    cells = [(x, y, z) for x in range(face[0][0], face[0][1] + 1)
                             for y in range(face[1][0], face[1][1] + 1) for z in range(face[2][0], face[2][1] + 1)]
                    if any(left.get(c) != key for c in cells):
                        break
                    hi[axis] += 1
            for x in range(p[0], hi[0] + 1):
                for y in range(p[1], hi[1] + 1):
                    for z in range(p[2], hi[2] + 1):
                        del left[(x, y, z)]
            yield key, p, hi

    def text(self, tool):
        """数据文件：`view` 行是机位，`= 方块名` 之后每行一个长方体的两角。"""
        by_key = {}
        for key, a, b in self.boxes():
            by_key.setdefault(key, []).append(" ".join(map(str, (*a, *b))))
        out = [f"# 由 tools/{tool} 生成，不要手改。"]
        out += ["view " + " ".join(map(str, v)) for v in self.views]
        for key in sorted(by_key):
            out += [f"= {key}", *by_key[key]]
        out += ["+ " + " ".join(map(str, v)) for v in self.stands]
        out += ["> " + " ".join(map(str, (*a, *b))) for a, b in self.arrows]
        out += ["* " + " ".join(map(str, (*at, key, n))) for at, key, n in self.goods]
        out += ["% " + " ".join(map(str, (*at, key, n))) for at, key, n in self.fluids]
        out += ["! " + " ".join(map(str, self.product))] if self.product else []
        return "\n".join(out) + "\n"
