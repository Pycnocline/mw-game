//! 离原点很远时，牲畜群、喂食繁殖和存读档要和原点处一样（Issue #2474）。

use mw_mod_husbandry::herd_species;
use mw_mod_husbandry::host::{Cell, HusbandryHost, PastureHost, PenPos, Stray};
use mw_runtime::local::Interval;
use mw_runtime::{coord, Coord};
use mw_world::{ChunkPos, WorldEvent};

#[derive(Default)]
struct Meadow {
    strays: Vec<Stray>,
    spawned: Vec<(String, [Coord; 3])>,
}

impl PastureHost for Meadow {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        7
    }
    fn cell(&self, pos: PenPos) -> Option<Cell> {
        Some(if pos[1] == 4 { Cell::Grass } else { Cell::Open })
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays.clone()
    }
    fn spawn(&mut self, species: &str, pos_mm: [Coord; 3]) -> Option<u64> {
        self.spawned.push((species.to_owned(), pos_mm));
        Some(self.spawned.len() as u64)
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

/// 区块列偏移；毫米位置与格子坐标同宽，32 位时只到约 ±13 万个区块。
fn far() -> Vec<Coord> {
    let chunks: &[i64] = if std::mem::size_of::<Coord>() > 4 {
        &[134_217_984, -134_217_984, 6_243_750_000, -6_243_750_000]
    } else {
        &[125_000, -125_000]
    };
    chunks
        .iter()
        .filter_map(|&c| Coord::try_from(c).ok())
        .collect()
}

/// 在 `column` 装载一群，读回存档后再装载一次不得再放；返回相对位置。
fn herd(column: (Coord, Coord)) -> Vec<[Coord; 3]> {
    let (x, z) = column;
    let time = Interval { from: 0, to: 0 };
    let loaded = [WorldEvent::ChunkLoaded(ChunkPos::new(x, 0, z))];
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    host.step(0, &loaded, time, &mut world);
    let count = world.spawned.len();
    let mut again = HusbandryHost::new();
    again.load(Some(&host.save()), None).unwrap();
    again.step(0, &loaded, time, &mut world);
    assert_eq!(world.spawned.len(), count, "存读后不重复放");
    world
        .spawned
        .iter()
        .map(|(_, p)| [p[0] - x * 16_000, p[1], p[2] - z * 16_000])
        .collect()
}

/// 偏移附近第一个有牲畜群的区块列。
fn chosen(off: Coord) -> (Coord, Coord) {
    (0..400)
        .flat_map(|x| (0..40).map(move |z| (off + coord(x), off + coord(z))))
        .find(|&(x, z)| herd_species(7, x, z).is_some())
        .unwrap()
}

#[test]
fn herds_spawn_and_persist_far_away() {
    let near = herd(chosen(0));
    assert_eq!(near.len(), 2);
    for off in far() {
        // 哪些区块列有牲畜群由坐标散列决定；群内的相对摆放与原点一致。
        assert_eq!(herd(chosen(off)), near, "偏移 {off}");
    }
}
