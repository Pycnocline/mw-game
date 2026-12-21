//! 电路连线谜题：6×6 板面，可旋转的导线块把电源接到全部谜题灯；步数（旋转次数）越少奖励越多。

/// 边长。
pub const SIZE: usize = 6;

/// 方位位：北、东、南、西。
pub const N: u8 = 1;
/// 东。
pub const E: u8 = 2;
/// 南。
pub const S: u8 = 4;
/// 西。
pub const W: u8 = 8;

/// 板面上一格的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 空格。
    Empty,
    /// 谜题电源：四面都出线（说明列没写出线方向，暂按四面）。
    Source,
    /// 谜题灯：任一面接到电都亮。
    Lamp,
    /// 直线导线。
    Straight,
    /// 转角导线。
    Corner,
    /// 三通导线。
    Tee,
    /// 十字导线。
    Cross,
}

impl Piece {
    /// 导线块的方块 id；非导线返回 `None`。
    pub fn wire_id(self) -> Option<String> {
        let shape = match self {
            Piece::Straight => "straight",
            Piece::Corner => "corner",
            Piece::Tee => "tee",
            Piece::Cross => "cross",
            _ => return None,
        };
        Some(format!("{}_wire_{shape}", super::ID_PREFIX))
    }

    /// 旋转 `rot` 次（每次顺时针 90 度）后各出线方向的位集合。
    pub fn openings(self, rot: u8) -> u8 {
        let base = match self {
            Piece::Empty => 0,
            Piece::Source | Piece::Lamp | Piece::Cross => N | E | S | W,
            Piece::Straight => N | S,
            Piece::Corner => N | E,
            Piece::Tee => N | E | W,
        };
        (0..rot % 4).fold(base, |m, _| ((m << 1) | (m >> 3)) & 15)
    }
}

/// 谜题板面；`rot` 为各格旋转次数。
#[derive(Clone, Debug)]
pub struct Board {
    pieces: [[Piece; SIZE]; SIZE],
    rot: [[u8; SIZE]; SIZE],
    steps: u32,
}

impl Board {
    /// 以行优先的 36 格布局和初始旋转开板；步数从 0 记。
    pub fn new(pieces: [[Piece; SIZE]; SIZE], rot: [[u8; SIZE]; SIZE]) -> Self {
        Board {
            pieces,
            rot,
            steps: 0,
        }
    }

    /// 已用步数。
    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// 旋转 (行, 列) 的导线块一次；电源、灯、空格和十字不可转（十字转了也一样，不计步），返回是否计了一步。
    pub fn rotate(&mut self, r: usize, c: usize) -> bool {
        if r >= SIZE || c >= SIZE {
            return false;
        }
        if !matches!(
            self.pieces[r][c],
            Piece::Straight | Piece::Corner | Piece::Tee
        ) {
            return false;
        }
        self.rot[r][c] = (self.rot[r][c] + 1) % 4;
        self.steps += 1;
        true
    }

    /// 从电源出发能通电的格（与相邻格两侧都开口才连通）。
    pub fn powered(&self) -> [[bool; SIZE]; SIZE] {
        let mut on = [[false; SIZE]; SIZE];
        let mut stack = Vec::new();
        for (r, row) in self.pieces.iter().enumerate() {
            for (c, &p) in row.iter().enumerate() {
                if p == Piece::Source {
                    on[r][c] = true;
                    stack.push((r, c));
                }
            }
        }
        while let Some((r, c)) = stack.pop() {
            let here = self.pieces[r][c].openings(self.rot[r][c]);
            for (bit, back, dr, dc) in [
                (N, S, -1i32, 0i32),
                (E, W, 0, 1),
                (S, N, 1, 0),
                (W, E, 0, -1),
            ] {
                let (nr, nc) = (r as i32 + dr, c as i32 + dc);
                if here & bit == 0
                    || !(0..SIZE as i32).contains(&nr)
                    || !(0..SIZE as i32).contains(&nc)
                {
                    continue;
                }
                let (nr, nc) = (nr as usize, nc as usize);
                if !on[nr][nc] && self.pieces[nr][nc].openings(self.rot[nr][nc]) & back != 0 {
                    on[nr][nc] = true;
                    stack.push((nr, nc));
                }
            }
        }
        on
    }

    /// 全部谜题灯都通电（至少有一盏灯）。
    pub fn solved(&self) -> bool {
        let on = self.powered();
        let mut lamps = 0;
        for (r, row) in self.pieces.iter().enumerate() {
            for (c, &p) in row.iter().enumerate() {
                if p == Piece::Lamp {
                    lamps += 1;
                    if !on[r][c] {
                        return false;
                    }
                }
            }
        }
        lamps > 0
    }
}

/// 奖励档：`thresholds` 是各档允许的最大步数（调用方给，说明列只写“步数越少奖励越多”），
/// 返回步数不超过的档数，步数越少档数越多。
pub fn reward_grade(steps: u32, thresholds: &[u32]) -> usize {
    thresholds.iter().filter(|&&t| steps <= t).count()
}
