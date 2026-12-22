//! 运行中改线：每刻拆一条管线再接回，或改路由管网里的一格。
use super::tick::SEED;
use super::world_cases::{submit, world};
use mw_logistics::belt::Segment;
use mw_logistics::pipes::Pipes;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Cell, Stack};
use mw_mod_logistics::{LogisticsModule, LOGISTICS_ID};
use mw_runtime::World;

/// `n` 条互不相连的管线，每刻拆掉一条再接回。
pub struct Relink {
    world: World,
    op: u64,
    n: usize,
    next: usize,
    kind: &'static str,
    tail: &'static str,
}

impl Relink {
    fn build(n: usize, kind: &'static str, tail: &'static str, stores: [&str; 2]) -> Self {
        let mut it = Self {
            world: world(LogisticsModule),
            op: 0,
            n,
            next: n / 2,
            kind,
            tail,
        };
        for x in 0..n {
            for z in 0..2 {
                it.run(format!("{} {x} 0 {z} {}", stores[0], stores[1]));
            }
            it.link(x);
        }
        it
    }

    /// 物品管线，箱子都是空的。
    pub fn items(n: usize) -> Self {
        Self::build(n, "item", " 1 1", ["chest_add", "8 64"])
    }

    /// 流体管线，罐子都是空的。
    pub fn fluids(n: usize) -> Self {
        Self::build(n, "fluid", " 1 1", ["tank_add", "1000"])
    }

    fn run(&mut self, text: String) {
        submit(&mut self.world, &mut self.op, LOGISTICS_ID, text);
    }

    fn link(&mut self, x: usize) {
        self.run(format!("link_{} {x} 0 0 {x} 0 1{}", self.kind, self.tail));
    }

    /// 推进一刻，再拆一条、接一条。
    pub fn step(&mut self) {
        self.world.advance(super::tick::TICK_MS).unwrap();
        let x = self.next;
        self.next = (x + 7919) % self.n;
        self.run(format!("unlink_{} {x} 0 0 {x} 0 1", self.kind));
        self.link(x);
    }

    /// 世界摘要。
    pub fn digest(&self) -> u64 {
        self.world.digest()
    }
}

/// 约 `n` 格的路由管网，16 个源箱往一个目标箱送货，每十刻改一格。
pub struct Routed {
    pipes: Pipes,
    side: i32,
    ticks: u64,
    sum: u64,
}

const SOURCES: i32 = 16;

fn mix(v: u64) -> u64 {
    (v ^ SEED)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .rotate_left(23)
}

impl Routed {
    fn segment(at: Cell) -> Segment {
        let kind = mix(mix(at[0] as u64) ^ at[1] as u64) % 5;
        Segment {
            service_ms: 400 + 50 * kind as u32,
            packet: 4,
        }
    }

    /// 方形网格，各格快慢由固定种子决定。
    pub fn build(n: usize) -> Self {
        let side = (n as f64).sqrt() as i32;
        let mut pipes = Pipes::default();
        for x in 0..side {
            for y in 0..side {
                assert!(pipes.install([x, y, 0], Self::segment([x, y, 0])));
            }
        }
        for k in 0..SOURCES {
            let mut chest = Chest::new(64, 1_000);
            chest.give(Stack {
                item: 1,
                count: 60_000,
            });
            pipes
                .attach([0, k * side / SOURCES, 0], chest, None)
                .unwrap();
        }
        let goal = [side - 1, side - 1, 0];
        pipes.attach(goal, Chest::new(64, 1_000), Some(1)).unwrap();
        Self {
            pipes,
            side,
            ticks: 0,
            sum: 0,
        }
    }

    /// 推进一刻并补发；每十刻拆一格再装回原样。
    pub fn step(&mut self) {
        self.ticks += 1;
        for k in 0..SOURCES {
            let _ = self.pipes.send([0, k * self.side / SOURCES, 0], 1, 4);
        }
        if self.ticks % 10 == 0 {
            let pick = mix(self.ticks);
            let side = self.side as u64;
            let at = [(pick % side) as i32, (pick / side % side) as i32, 0];
            if self.pipes.chest(at).is_none() {
                let part = self.pipes.remove(at).unwrap();
                self.pipes.restore(at, part).unwrap();
            }
        }
        self.pipes.advance(super::tick::TICK_MS);
        for (at, p) in self.pipes.packets() {
            let place = mix(at[0] as u64 * 65_536 + at[1] as u64);
            self.sum = mix(self.sum ^ place ^ u64::from(p.elapsed_ms));
        }
    }

    /// 每刻各件货物位置与进度的累积摘要。
    pub fn digest(&self) -> u64 {
        self.sum
    }
}
