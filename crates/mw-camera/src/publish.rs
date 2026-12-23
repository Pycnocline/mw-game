//! 一台探头的发布状态：记住上一帧的方块，产出首帧与差量帧。
//!
//! 同一探头的所有观众共用一个 [`Publisher`]：每个节拍调用一次 [`Publisher::update`]，
//! 得到的差量发给已经在看的人，新来的人发 [`Publisher::key_frame`]。

use crate::frame::{View, MAX_MARKS};
use crate::{Blocks, Frame, Scene, Volume, MAX_FRAME_BYTES};
use mw_coord::Coord;

/// 标记帧的节拍（游戏毫秒）。
pub const FRAME_INTERVAL_MS: u64 = 500;
/// 方块部分最多占的字节，给头部与标记留出余量。
const BLOCK_BUDGET: usize = MAX_FRAME_BYTES / 2;
const MARK_BUDGET: usize = MAX_FRAME_BYTES - BLOCK_BUDGET - 128;

struct Last {
    volume: Volume,
    cells: Vec<u16>,
    scene: Scene,
    truncated: bool,
}

/// 一台探头的发布器。
#[derive(Default)]
pub struct Publisher {
    rev: u32,
    game_ms: u64,
    last: Option<Last>,
}

impl Publisher {
    /// 距上一帧是否已过一个节拍。
    pub fn due(&self, game_ms: u64) -> bool {
        self.last.is_none() || game_ms >= self.game_ms.saturating_add(FRAME_INTERVAL_MS)
    }

    /// 采样一次并返回给在看的人的帧（第一次或视野变了是首帧，否则是差量）。
    ///
    /// `block` 按世界坐标读方块号，0 是空；`visible` 判断一格是否在探头所属领地内，
    /// 看不到的格子与标记一律不进帧，也不会调用 `block` 读它。
    pub fn update(
        &mut self,
        game_ms: u64,
        volume: Volume,
        block: impl Fn([Coord; 3]) -> u16,
        visible: impl Fn([Coord; 3]) -> bool,
        scene: Scene,
    ) -> Frame {
        let cells: Vec<u16> = (0..volume.cells())
            .map(|i| {
                let pos = volume.position(i);
                if visible(pos) {
                    block(pos)
                } else {
                    0
                }
            })
            .collect();
        let (scene, cut) = trim(volume, scene, visible);
        let changes = self.last.as_ref().filter(|l| l.volume == volume).map(|l| {
            cells
                .iter()
                .zip(&l.cells)
                .enumerate()
                .filter(|(_, (new, old))| new != old)
                .map(|(i, (&new, _))| (i as u16, new))
                .collect::<Vec<_>>()
        });
        self.rev = self.rev.wrapping_add(1);
        self.game_ms = game_ms;
        self.last = Some(Last {
            volume,
            cells,
            scene,
            truncated: cut,
        });
        match changes {
            Some(c) if c.len() * 4 <= BLOCK_BUDGET => self.frame(Blocks::Changes(c), false),
            _ => self.key_frame().expect("刚记下一帧"),
        }
    }

    /// 当前画面的首帧，给新来的观众；还没采样过或已黑屏返回 `None`。
    pub fn key_frame(&self) -> Option<Frame> {
        let last = self.last.as_ref()?;
        let mut runs: Vec<(u16, u16)> = Vec::new();
        for &cell in &last.cells {
            match runs.last_mut() {
                Some((n, b)) if *b == cell && *n < u16::MAX => *n += 1,
                _ => runs.push((1, cell)),
            }
        }
        let keep = BLOCK_BUDGET / 4;
        let cut = runs.len() > keep;
        runs.truncate(keep);
        // 末尾的空段不用发。
        while runs.last().is_some_and(|r| r.1 == 0) {
            runs.pop();
        }
        Some(self.frame(Blocks::Runs(runs), cut))
    }

    /// 断电或探头没了：清掉画面，返回黑屏帧，时间是最后一次有画面的游戏时刻 `last_on_ms`。
    pub fn dark(&mut self, last_on_ms: u64) -> Frame {
        self.last = None;
        self.rev = self.rev.wrapping_add(1);
        Frame {
            rev: self.rev,
            game_ms: last_on_ms,
            truncated: false,
            view: None,
        }
    }

    fn frame(&self, blocks: Blocks, cut: bool) -> Frame {
        let last = self.last.as_ref().expect("只在有画面时调用");
        Frame {
            rev: self.rev,
            game_ms: self.game_ms,
            truncated: cut || last.truncated,
            view: Some(View {
                volume: last.volume,
                blocks,
                machines: last.scene.machines.clone(),
                cargo: last.scene.cargo.clone(),
                actors: last.scene.actors.clone(),
            }),
        }
    }
}

/// 丢掉看不到的标记，再按从近到远保留到上限以内。
fn trim(volume: Volume, mut scene: Scene, visible: impl Fn([Coord; 3]) -> bool) -> (Scene, bool) {
    let seen = |pos: [Coord; 3]| volume.index(pos).filter(|_| visible(pos));
    scene.machines.retain(|m| seen(m.pos).is_some());
    scene.cargo.retain(|c| seen(c.pos).is_some());
    let cell = |p: [Coord; 3]| p.map(|v| v.div_euclid(32));
    scene.actors.retain(|a| seen(cell(a.pos)).is_some());
    scene.machines.sort_by_key(|m| volume.index(m.pos));
    scene.cargo.sort_by_key(|c| volume.index(c.pos));
    scene.actors.sort_by_key(|a| volume.index(cell(a.pos)));
    let mut left = MARK_BUDGET;
    let mut cut = false;
    let mut cap = |len: usize, size: usize| {
        let keep = len.min(MAX_MARKS).min(left / size);
        left -= keep * size;
        cut |= keep < len;
        keep
    };
    // 条目的编码字节数见 `frame` 模块文档。
    let machines = cap(scene.machines.len(), 9);
    let cargo = cap(scene.cargo.len(), 8);
    let actors = cap(scene.actors.len(), 3 * mw_coord::LEN + 3);
    scene.machines.truncate(machines);
    scene.cargo.truncate(cargo);
    scene.actors.truncate(actors);
    (scene, cut)
}
