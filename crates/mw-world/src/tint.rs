//! 方块光的色调：亮度仍由标量方块光传播决定，色调按附近发光方块的颜色加权得到。
//!
//! 这是一个可替换的简化：不沿光路逐格传色，所以隔墙的光源在亮度为 0 的地方不会染色，
//! 但墙很薄时隔墙的光源会略微影响色调。注册表里没有非白色发光方块时整套计算被跳过。
//!
//! 岩浆湖附近常有上千格光源，逐格求和太慢。沿 x 相邻的同种光源并成一段，
//! 一行 18 格的光色用差分一次算完，查到哪一行才算哪一行。

use mw_coord::Coord;
use std::cell::OnceCell;

use crate::block::{BlockId, BlockRegistry, WHITE};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, CHUNK_SIZE};
use crate::face_buf::BUF;
use crate::world::BlockAccess;

/// 发光方块最远照亮 15 格，所以只需看区块外 14 格（覆盖 44³ 范围）。
const REACH: i32 = 14;
/// 光源最远能影响到的最小 x：范围最左的光源再往左 14 格。差分数组从这里开始。
const FIRST: i32 = -2 * REACH;
/// 差分数组长度，末项为区块外一格，再往右的不用算。
const SPAN: usize = (CHUNK_SIZE + 1 - FIRST) as usize;

/// 发光方块不超过这么多种时，先整行比一遍再决定要不要解开；更多时逐种比反而慢。
const FEW: usize = 6;

/// 沿 x 连续的一段同亮度、同颜色的发光方块，坐标相对区块原点，两端都包含。
#[derive(Clone, Copy, Debug)]
struct Run {
    from: i32,
    to: i32,
    y: i32,
    z: i32,
    level: i32,
    color: [u8; 3],
}

/// 一行 18 格的光色。
type Row = [[u8; 3]; BUF];

/// 某个区块网格附近的发光方块。
#[derive(Clone, Debug, Default)]
pub struct TintField {
    origin: Option<BlockPos>,
    runs: Vec<Run>,
    /// 区块及外扩一格范围内各行的光色，行号为 `y * 18 + z`，用到才算。没有光源时为空。
    rows: Vec<OnceCell<Row>>,
}

/// 逐格收集光源，把相邻的并成段。
struct Collector<'a> {
    registry: &'a dyn BlockRegistry,
    runs: Vec<Run>,
    /// 正在读的区块：调色板各项的亮度与颜色，以及其中发光的下标。逐区块清空重用。
    lights: Vec<Option<(i32, [u8; 3])>>,
    bright: Vec<usize>,
}

impl Collector<'_> {
    fn light(&self, id: BlockId) -> Option<(i32, [u8; 3])> {
        // 差分数组只留了 15 级光的余地。
        let level = i32::from(self.registry.emission(id).min(15));
        (level > 0).then(|| (level, self.registry.emission_color(id)))
    }

    /// 加入 `(x, y, z)` 处的光源。同一行按 x 升序调用。
    fn push(&mut self, [x, y, z]: [i32; 3], (level, color): (i32, [u8; 3])) {
        if let Some(r) = self.runs.last_mut() {
            if (r.to + 1, r.y, r.z, r.level, r.color) == (x, y, z, level, color) {
                r.to = x;
                return;
            }
        }
        self.runs.push(Run {
            from: x,
            to: x,
            y,
            z,
            level,
            color,
        });
    }

    /// 有区块引用时按调色板判断，没有发光方块的区块直接跳过。`d` 为相对中心的区块偏移。
    fn scan_chunk(&mut self, c: &Chunk, d: [i32; 3]) {
        self.lights.clear();
        self.lights.resize(c.palette().len(), None);
        self.bright.clear();
        // 编辑过的区块，调色板里会残留已经不在的方块，不能算进去。
        for (i, id) in c.present_indexed() {
            let light = self.light(id);
            if light.is_some() {
                self.lights[i] = light;
                self.bright.push(i);
            }
        }
        if self.bright.is_empty() {
            return;
        }
        let far = self.lights.iter().flatten().map(|l| l.0).max().unwrap_or(0);
        let [xs, ys, zs] = d.map(reach);
        for y in ys {
            for z in zs.clone() {
                // 照不到区块这一带的行不用找。
                if gap(y + d[1] * CHUNK_SIZE) + gap(z + d[2] * CHUNK_SIZE) >= far {
                    continue;
                }
                let r = (y * CHUNK_SIZE + z) as usize;
                if self.bright.len() <= FEW && !c.row_has(r, &self.bright) {
                    continue;
                }
                let row = c.palette_row(r);
                for x in xs.clone() {
                    if let Some(light) = self.lights[row[x as usize] as usize] {
                        let at = [x, y, z];
                        self.push([0, 1, 2].map(|a| at[a] + d[a] * CHUNK_SIZE), light);
                    }
                }
            }
        }
    }

    /// 视图不给区块引用时逐格问。
    fn scan_cells(&mut self, world: &dyn BlockAccess, origin: BlockPos, d: [i32; 3]) {
        let [xs, ys, zs] = d.map(reach);
        for y in ys {
            for z in zs.clone() {
                for x in xs.clone() {
                    let at = [x, y, z];
                    let local = [0, 1, 2].map(|a| at[a] + d[a] * CHUNK_SIZE);
                    let id = world.block(origin.offset(local));
                    if let Some(light) = id.and_then(|id| self.light(id)) {
                        self.push(local, light);
                    }
                }
            }
        }
    }
}

/// 偏移为 `d` 的邻区在一个轴上落入收集范围的区块内坐标。
fn reach(d: i32) -> std::ops::Range<i32> {
    match d {
        -1 => CHUNK_SIZE - REACH..CHUNK_SIZE,
        0 => 0..CHUNK_SIZE,
        _ => 0..REACH,
    }
}

/// 坐标离“区块及外扩一格”这段范围还有几格。
fn gap(v: i32) -> i32 {
    (-1 - v).max(v - CHUNK_SIZE).max(0)
}

impl TintField {
    /// 没有任何光色，所有位置都是白色。
    pub fn none() -> TintField {
        TintField::default()
    }

    /// 收集 `chunk` 及其外 14 格（44³）内的发光方块。注册表没有彩色光时直接返回空；
    /// 区块调色板里没有发光方块或整块为空气时直接跳过扫描。
    pub fn collect(
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> TintField {
        if !registry.has_coloured_light() {
            return TintField::none();
        }
        let origin = chunk.origin();
        let mut found = Collector {
            registry,
            runs: Vec::new(),
            lights: Vec::with_capacity(32),
            bright: Vec::new(),
        };
        for i in 0..27 {
            let d = [i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1];
            let cp = chunk.offset(d);
            if world.is_uniform_air(cp) {
                continue;
            }
            match world.chunk_ref(cp) {
                Some(c) => found.scan_chunk(c, d),
                None => found.scan_cells(world, origin, d),
            }
        }
        let rows = if found.runs.is_empty() { 0 } else { BUF * BUF };
        TintField {
            origin: Some(origin),
            runs: found.runs,
            rows: vec![OnceCell::new(); rows],
        }
    }

    /// 附近没有发光方块，处处都是白色。
    pub(crate) fn is_plain(&self) -> bool {
        self.runs.is_empty()
    }

    /// `pos` 处的光色：各发光方块的颜色按“剩余亮度”加权平均，再拉满到最亮通道 255。
    /// 附近没有发光方块时为白色。`pos` 应在区块内或紧贴区块，更远处不保证有意义，一律给白色。
    pub fn at(&self, pos: BlockPos) -> [u8; 3] {
        let Some(from) = self.origin.filter(|_| !self.is_plain()) else {
            return WHITE;
        };
        let local = |a: Coord, from: Coord| a.wrapping_sub(from).wrapping_add(1) as usize;
        let [x, y, z] = [
            local(pos.x, from.x),
            local(pos.y, from.y),
            local(pos.z, from.z),
        ];
        if x >= BUF || y >= BUF || z >= BUF {
            return WHITE;
        }
        self.rows[y * BUF + z].get_or_init(|| self.row(y as i32 - 1, z as i32 - 1))[x]
    }

    /// 算出一行的光色。
    ///
    /// 距光源 t 格处的权重是三角形 `max(h - |t|, 0)`，`h` 为光源到这一行时剩余的亮度。
    /// 三角形是三个冲激（1、-2、1）的两次前缀和；一段连续光源再多一次前缀和，
    /// 所以每段不论多长都只写六处，最后整行做三次前缀和。
    fn row(&self, y: i32, z: i32) -> Row {
        let mut acc = [[0i32; 4]; SPAN];
        for r in &self.runs {
            let h = r.level - (r.y - y).abs() - (r.z - z).abs();
            if h <= 0 {
                continue;
            }
            let [red, green, blue] = r.color.map(i32::from);
            let weights = [1, red, green, blue];
            for (centre, times) in [(1 - h, 1), (1, -2), (1 + h, 1)] {
                for (at, sign) in [(r.from + centre, times), (r.to + centre + 1, -times)] {
                    if let Some(slot) = acc.get_mut((at - FIRST) as usize) {
                        for (s, w) in slot.iter_mut().zip(weights) {
                            *s += sign * w;
                        }
                    }
                }
            }
        }
        let mut sums = [[0i32; 4]; 3];
        let mut out = [WHITE; BUF];
        for (i, cell) in acc.iter().enumerate() {
            let mut carry = *cell;
            for level in &mut sums {
                for (s, c) in level.iter_mut().zip(&mut carry) {
                    *s += *c;
                    *c = *s;
                }
            }
            // 末尾 18 格就是要的那一行。
            if let Some(x) = (i + BUF).checked_sub(SPAN) {
                out[x] = brightest(carry);
            }
        }
        out
    }
}

/// 权重和与加权颜色和换成光色：平均后拉满到最亮通道 255。
fn brightest([total, sums @ ..]: [i32; 4]) -> [u8; 3] {
    if total == 0 {
        return WHITE;
    }
    let avg = sums.map(|v| v / total);
    let max = avg.into_iter().max().unwrap_or(0).max(1);
    avg.map(|v| (v * 255 / max) as u8)
}
