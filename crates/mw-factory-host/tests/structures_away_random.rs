//! 随机装卸、编辑、补料与重启下，跨区块设备一件东西都不丢也不重复（#1888）。
//!
//! 对照的标准是同一座工厂的孪生体：它的区块从不流出，其余编辑、补料与推进完全相同。
//! 每一步两边的全部状态域都要逐字节相同，不需要另外手算预期。
mod away_kit;

use away_kit::*;
use mw_world::{BlockPos, ChunkPos, AIR};

/// 固定种子的线性同余序列，不引入外部随机库。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

struct Twins {
    still: Site,
    moving: Site,
    rng: Rng,
    broken: Option<(BlockPos, mw_world::BlockId)>,
}

impl Twins {
    fn each(&mut self, act: impl Fn(&mut Site)) {
        act(&mut self.still);
        act(&mut self.moving);
    }

    fn any_chunk(&mut self) -> ChunkPos {
        chunks().nth(self.rng.below(chunks().count())).unwrap()
    }

    /// 拆掉一格在场的设备方块，或把上次拆的放回去。
    fn edit(&mut self) {
        let (pos, block) = match self.broken.take() {
            Some(back) if self.moving.world.chunk(back.0.chunk()).is_some() => back,
            Some(wait) => {
                self.broken = Some(wait);
                return;
            }
            None => {
                let o = ALL[self.rng.below(ALL.len())];
                // 堆芯散架就丢掉设备（原有规则），重建时要看得见整个堆芯井，有一半不在场就先不拆。
                let halves = [CORE.chunk(), CORE.offset([0, 0, 6]).chunk()];
                if o == CORE && halves.iter().any(|c| self.moving.away.contains_key(c)) {
                    return;
                }
                let d = [7, 6, 8].map(|n| self.rng.below(n) as i32);
                let pos = o.offset([d[0] - 3, d[1] - 1, d[2] - 1]);
                match mw_world::BlockAccess::block(&self.moving.world, pos) {
                    Some(b) if b != AIR => {
                        self.broken = Some((pos, b));
                        (pos, AIR)
                    }
                    _ => return,
                }
            }
        };
        self.each(|s| {
            s.world.set_block(pos, block);
        });
    }

    fn step(&mut self) {
        let mut whole = self.broken.is_none();
        for _ in 0..self.rng.below(4) {
            let c = self.any_chunk();
            match self.rng.below(5) {
                // 设备散着、还没重新认出来的时候不流出：没人知道另一半长什么样，只能等它回来。
                0 | 1 if whole => self.moving.unload(c),
                0..=2 => self.moving.load(c),
                3 => {
                    self.edit();
                    whole = false;
                }
                _ => self.each(Site::supply),
            }
            if self.rng.below(12) == 0 {
                self.each(|s| s.order(2));
            }
        }
        let (a, b) = (self.still.flush(), self.moving.flush());
        assert_eq!(a, b, "退出的货物");
        let ms = [50, 100, 250, 1000][self.rng.below(4)];
        self.each(|s| s.state.advance(ms).unwrap());
    }

    fn assert_same(&mut self, note: &str) {
        let (a, b) = (self.still.saved().0, self.moving.saved().0);
        assert!(a.keys().eq(b.keys()));
        for (k, v) in &a {
            assert!(v == &b[k], "{note}：状态域 {k} 不同");
        }
    }
}

fn twins(seed: u64) -> Twins {
    let open = || {
        let mut s = Site::open(seed % 2 == 0, None);
        s.build();
        s
    };
    Twins {
        still: open(),
        moving: open(),
        rng: Rng(seed),
        broken: None,
    }
}

#[test]
fn a_factory_whose_chunks_come_and_go_matches_one_that_never_unloads() {
    let mut absent = 0;
    for seed in 0..8 {
        let mut t = twins(seed);
        for n in 0..80 {
            t.step();
            t.assert_same(&format!("种子 {seed} 第 {n} 步"));
            absent += t.moving.away.len();
        }
    }
    assert!(absent > 1_500, "随机序列要真的把区块流出去：{absent}");
}

/// 走远、存档、重启、再回来。对照体同样重启，但读档后区块立刻全部在场。
#[test]
fn a_restart_with_chunks_away_matches_one_that_reloads_everything_at_once() {
    for seed in 100..104 {
        let mut t = twins(seed);
        for round in 0..4 {
            for _ in 0..15 {
                t.step();
            }
            if t.broken.is_some() {
                let c = t.broken.unwrap().0.chunk();
                t.moving.load(c);
                t.edit();
                assert_eq!(t.still.flush(), t.moving.flush());
            }
            let Twins { still, moving, .. } = t;
            t = Twins {
                still: still.restart(),
                moving: moving.restart(),
                rng: Rng(seed * 1000 + round),
                broken: None,
            };
            chunks().for_each(|c| t.still.load(c));
            for n in 0..15 {
                t.step();
                t.assert_same(&format!("种子 {seed} 第 {round} 轮第 {n} 步"));
            }
        }
    }
}
