//! 排查谜题：5×5 地砖，翻开显示邻格危险数，标出全部危险格即通过；
//! 踩中危险格只重置，无伤害。危险格数量 4、6、8 随区域阶段增加，布局由世界种子与坐标派生。

/// 边长。
pub const SIZE: usize = 5;
/// 按区域阶段（从 0 起）递增的危险格数量。
pub const DANGER_BY_STAGE: [usize; 3] = [4, 6, 8];

/// 某区域阶段的危险格数量；阶段超出时取最后一档。
pub fn danger_count(stage: usize) -> usize {
    DANGER_BY_STAGE[stage.min(DANGER_BY_STAGE.len() - 1)]
}

/// 由世界种子与板面坐标派生危险格布局（`true` 为危险格），恰有 `danger_count(stage)` 个。
pub fn layout(world_seed: u64, x: i32, y: i32, z: i32, stage: usize) -> [bool; SIZE * SIZE] {
    let mut s = world_seed;
    for v in [x, y, z] {
        s = (s ^ (v as i64 as u64))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(29);
    }
    let mut cells: Vec<usize> = (0..SIZE * SIZE).collect();
    for i in (1..cells.len()).rev() {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        cells.swap(i, ((z ^ (z >> 31)) % (i as u64 + 1)) as usize);
    }
    let mut out = [false; SIZE * SIZE];
    for &c in &cells[..danger_count(stage)] {
        out[c] = true;
    }
    out
}

/// 翻开的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// 安全，显示八邻格内的危险数。
    Safe(u8),
    /// 踩中危险格：板面重置，无伤害。
    Reset,
    /// 已翻开或越界，无变化。
    Ignored,
}

/// 排查板面状态。
#[derive(Clone, Debug)]
pub struct Board {
    danger: [bool; SIZE * SIZE],
    revealed: [bool; SIZE * SIZE],
    flagged: [bool; SIZE * SIZE],
}

impl Board {
    /// 以危险格布局开板。
    pub fn new(danger: [bool; SIZE * SIZE]) -> Self {
        Board {
            danger,
            revealed: [false; SIZE * SIZE],
            flagged: [false; SIZE * SIZE],
        }
    }

    /// 八邻格内的危险数。
    pub fn neighbors(&self, i: usize) -> u8 {
        let (r, c) = ((i / SIZE) as i32, (i % SIZE) as i32);
        let mut n = 0;
        for dr in -1..=1 {
            for dc in -1..=1 {
                let (nr, nc) = (r + dr, c + dc);
                if (dr, dc) != (0, 0)
                    && (0..SIZE as i32).contains(&nr)
                    && (0..SIZE as i32).contains(&nc)
                    && self.danger[nr as usize * SIZE + nc as usize]
                {
                    n += 1;
                }
            }
        }
        n
    }

    /// 翻开一格；踩中危险格时整板重置（翻开与标记全清）。已标记的格不翻。
    pub fn reveal(&mut self, i: usize) -> Reveal {
        if i >= SIZE * SIZE || self.revealed[i] || self.flagged[i] {
            return Reveal::Ignored;
        }
        if self.danger[i] {
            self.revealed = [false; SIZE * SIZE];
            self.flagged = [false; SIZE * SIZE];
            return Reveal::Reset;
        }
        self.revealed[i] = true;
        Reveal::Safe(self.neighbors(i))
    }

    /// 切换一格的危险标记；已翻开的格不能标。返回是否改动。
    pub fn toggle_flag(&mut self, i: usize) -> bool {
        if i >= SIZE * SIZE || self.revealed[i] {
            return false;
        }
        self.flagged[i] = !self.flagged[i];
        true
    }

    /// 标出的格恰好是全部危险格即通过。
    pub fn solved(&self) -> bool {
        self.flagged == self.danger
    }
}
