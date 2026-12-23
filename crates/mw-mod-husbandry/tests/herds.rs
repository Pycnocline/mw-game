//! 野外牲畜群：挑中的区块列首次装载时在草地上放一群，记下后不再放。

use mw_mod_husbandry::herd_species;
use mw_mod_husbandry::host::{Cell, HusbandryHost, PastureHost, PenPos, Stray};
use mw_runtime::local::Interval;
use mw_runtime::{coord, Coord};
use mw_world::{ChunkPos, WorldEvent, CHUNK_SIZE};

/// 高度 4 处是一整层草地，其余为空气。
#[derive(Default)]
struct Meadow {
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
        Vec::new()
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

fn load(host: &mut HusbandryHost, world: &mut Meadow, chunk: ChunkPos) {
    let time = Interval { from: 0, to: 0 };
    host.step(0, &[WorldEvent::ChunkLoaded(chunk)], time, world);
}

fn columns() -> impl Iterator<Item = (Coord, Coord)> {
    (0..40).flat_map(|x| (0..40).map(move |z| (x, z)))
}

#[test]
fn herd_appears_once_per_chosen_column() {
    let (x, z) = columns()
        .find(|&(x, z)| herd_species(7, x, z).is_some())
        .unwrap();
    let (mut host, mut world) = (HusbandryHost::new(), Meadow::default());
    load(&mut host, &mut world, ChunkPos::new(x, 0, z));
    assert_eq!(world.spawned.len(), 2);
    for (species, pos) in &world.spawned {
        assert_eq!(Some(species.as_str()), herd_species(7, x, z));
        assert_eq!(pos[1], 5_000);
        assert_eq!(pos[0].div_euclid(coord(1_000 * CHUNK_SIZE)), x);
    }
    let mut again = HusbandryHost::new();
    again.load(Some(&host.save()), None).unwrap();
    load(&mut again, &mut world, ChunkPos::new(x, 0, z));
    assert_eq!(world.spawned.len(), 2);
}

#[test]
fn herds_are_sparse_and_all_three_species_occur() {
    let found: Vec<_> = columns()
        .filter_map(|(x, z)| herd_species(7, x, z))
        .collect();
    assert!(found.len() > 10 && found.len() < 80, "{}", found.len());
    assert!(found.contains(&"base:animal_dairy"));
    assert!(found.contains(&"base:animal_fowl"));
    assert!(found.contains(&"base:animal_fleece"));
}
