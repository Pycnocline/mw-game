//! 数独房间与游戏板：9×9，预填值由种子决定，需要唯一解；右键加一、潜行右键减一，提交后验证。

/// 边长。
pub const SIZE: usize = 9;
/// 格数。
pub const CELLS: usize = SIZE * SIZE;

/// 9×9 盘面，0 表示空格，1 到 9 为数字。
pub type Grid = [u8; CELLS];

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn shuffle<T>(v: &mut [T], s: &mut u64) {
    for i in (1..v.len()).rev() {
        v.swap(i, (splitmix(s) % (i as u64 + 1)) as usize);
    }
}

fn fits(g: &Grid, i: usize, d: u8) -> bool {
    let (r, c) = (i / SIZE, i % SIZE);
    (0..SIZE).all(|k| g[r * SIZE + k] != d && g[k * SIZE + c] != d)
        && (0..SIZE).all(|k| g[(r / 3 * 3 + k / 3) * SIZE + c / 3 * 3 + k % 3] != d)
}

/// 数出解的个数，数到 `limit` 就停（判唯一解时传 2）。
pub fn count_solutions(g: &Grid, limit: u32) -> u32 {
    let Some(i) = g.iter().position(|&v| v == 0) else {
        return 1;
    };
    let mut work = *g;
    let mut n = 0;
    for d in 1..=9u8 {
        if fits(&work, i, d) {
            work[i] = d;
            n += count_solutions(&work, limit - n);
            work[i] = 0;
            if n >= limit {
                break;
            }
        }
    }
    n
}

/// 盘面是否恰有唯一解。
pub fn has_unique_solution(g: &Grid) -> bool {
    count_solutions(g, 2) == 1
}

/// 盘面是否是填满且合规的解（每行、每列、每宫 1 到 9 各一次）。
pub fn is_solved(g: &Grid) -> bool {
    g.iter().all(|&v| (1..=9).contains(&v))
        && (0..CELLS).all(|i| {
            let mut h = *g;
            h[i] = 0;
            fits(&h, i, g[i])
        })
}

/// 由种子生成的谜题：保证唯一解；预填至少 `clues` 格（挖不动时可能更多）。
/// 预填格数说明列没给，由调用方传入。
pub fn puzzle_from_seed(seed: u64, clues: usize) -> Grid {
    let mut s = seed;
    let mut digits: Vec<u8> = (1..=9).collect();
    shuffle(&mut digits, &mut s);
    // 基础解经数字重标、带内行换位、带间换位得到。
    let mut bands = [0usize, 1, 2];
    shuffle(&mut bands, &mut s);
    let mut order = Vec::new();
    for b in bands {
        let mut rows = [0usize, 1, 2];
        shuffle(&mut rows, &mut s);
        order.extend(rows.map(|r| b * 3 + r));
    }
    let mut stacks = [0usize, 1, 2];
    shuffle(&mut stacks, &mut s);
    let mut cols = Vec::new();
    for t in stacks {
        let mut cs = [0usize, 1, 2];
        shuffle(&mut cs, &mut s);
        cols.extend(cs.map(|c| t * 3 + c));
    }
    let mut g = [0u8; CELLS];
    for (r, &rr) in order.iter().enumerate() {
        for (c, &cc) in cols.iter().enumerate() {
            let base = (rr % 3 * 3 + rr / 3 + cc) % 9;
            g[r * SIZE + c] = digits[base];
        }
    }
    let mut cells: Vec<usize> = (0..CELLS).collect();
    shuffle(&mut cells, &mut s);
    let mut left = CELLS;
    for i in cells {
        if left <= clues {
            break;
        }
        let keep = g[i];
        g[i] = 0;
        if has_unique_solution(&g) {
            left -= 1;
        } else {
            g[i] = keep;
        }
    }
    g
}

/// 游戏板：预填格锁定，其余格右键加一、潜行右键减一（0 为空，9 加一回到 0，0 减一到 9）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    given: Grid,
    cells: Grid,
}

impl Board {
    /// 以谜题开板。
    pub fn new(puzzle: Grid) -> Self {
        Board {
            given: puzzle,
            cells: puzzle,
        }
    }

    /// 当前盘面。
    pub fn cells(&self) -> &Grid {
        &self.cells
    }

    /// 右键一格：`sneak` 为真减一，否则加一；预填格或越界不动，返回是否改动。
    pub fn press(&mut self, i: usize, sneak: bool) -> bool {
        if i >= CELLS || self.given[i] != 0 {
            return false;
        }
        let v = self.cells[i];
        self.cells[i] = if sneak { (v + 9) % 10 } else { (v + 1) % 10 };
        true
    }

    /// 提交验证：填满且合规返回 `true`；失败则板面重置回谜题。
    pub fn submit(&mut self) -> bool {
        let ok = is_solved(&self.cells);
        if !ok {
            self.cells = self.given;
        }
        ok
    }
}
