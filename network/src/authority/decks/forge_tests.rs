//! 环跟着熔星炉来去，发出去的方块对得上。
use super::*;
use crate::save_read::block_registry;
use mw_forge_ring::{decode_owner, wrap, Facing, Upkeep};
use mw_space_walk::decode_ring;
use mw_world::BlockRegistry;

pub(super) const NAMES: [&str; 11] = [
    "base:air",
    "base:deco_star_ceramic_brick",
    "base:line_casing_t5",
    "base:deco_stellar_alloy_block",
    "base:deco_vault_pillar",
    "base:deco_stellar_alloy_grate",
    "base:deco_star_lamp",
    "base:deco_void_glass_block",
    "base:deco_star_forge_graviton_panel",
    "base:deco_star_ceramic_pillar",
    "base:fence_steel",
];

#[test]
fn a_ring_comes_and_goes_with_its_controller() {
    let blocks = block_registry(NAMES).unwrap();
    let forge = Forge {
        controller: BlockPos::new(8, 70, 58),
        facing: Facing::North,
    };
    let mut decks = Decks::default();
    let key = decks.raise(forge, &blocks).unwrap();

    let (sent, _, _, note) = decks.rings().next().unwrap();
    assert_eq!(sent, key.0);
    assert_eq!(decode_ring(&note).unwrap().0, forge.ring());
    assert_eq!(
        decode_owner(&note).map(|o| o.controller),
        Some(forge.controller)
    );

    let names = NAMES.map(String::from);
    let bytes = decks.packed(sent, &names).unwrap();
    assert!(bytes.len() < 1 << 20, "{}", bytes.len());
    let (back, missing) = Space::unpack(&bytes, &blocks).unwrap();
    assert_eq!(back.wrap(), wrap());
    assert!(missing.is_empty());
    let mut want = decks.spaces.get(key).unwrap().cells();
    let mut got = back.cells();
    want.sort_unstable();
    got.sort_unstable();
    assert!(want.len() > 100_000 && want == got);
    assert!(decks.packed(sent + 1, &names).is_err());

    // 存盘重开：认得出是谁的环，不会再建一座。
    let dir = tempfile::tempdir().unwrap();
    let mut store = mw_save::DirStore::create(dir.path(), &blocks, Default::default()).unwrap();
    decks.save(&mut store, &blocks).unwrap();
    let mut again = Decks::open(&mut store, &blocks).unwrap();
    again.forges = vec![forge];
    assert_eq!(
        again.owners.get(&key).map(|o| o.controller),
        Some(forge.controller)
    );
    assert!(again.ringless().is_empty());
    assert!(again.take_deltas().is_empty(), "没改过的环不进日志");

    // 还在、只是暂时不成形，或者区块没载入：都留着。
    decks.find_orphans(&[(forge.controller, forge.facing, false)], |_| true);
    assert!(decks.orphans.is_empty());
    decks.find_orphans(&[], |_| false);
    assert!(decks.orphans.is_empty());
    decks.lose_forge(&blocks);
    assert_eq!(decks.rings().count(), 0);
    assert!(decks.packed(sent, &names).is_err());
    assert!(decks.at(sent, 0).is_none());
}

impl Decks {
    /// 控制器拆掉了，环上没有人。
    pub(super) fn lose_forge(&mut self, blocks: &dyn BlockRegistry) {
        self.find_orphans(&[], |_| true);
        self.sweep(blocks);
    }

    fn sweep(&mut self, blocks: &dyn BlockRegistry) {
        let due = self.orphans.take_due(&self.spaces, blocks, |_| false);
        due.into_iter().for_each(|key| self.forget_ring(key));
    }
}

#[test]
fn a_ring_with_buildings_outlives_its_controller() {
    let blocks = block_registry(NAMES).unwrap();
    let forge = |facing| Forge {
        controller: BlockPos::new(8, 70, 58),
        facing,
    };
    let mut decks = Decks::default();
    let key = decks.raise(forge(Facing::North), &blocks).unwrap();
    let lamp = blocks.lookup("base:deco_star_lamp").unwrap();
    let at = BlockPos::new(20, 0, 10);
    decks.set_on_ring(key, at, lamp, &blocks).unwrap();
    decks.lose_forge(&blocks);
    assert_eq!(decks.rings().count(), 1);
    // 只剩环这件事存盘，也发给客户端：走远了不会又画出炉体。
    let upkeep = |note: &[u8]| decode_owner(note).unwrap().upkeep;
    assert_eq!(upkeep(decks.spaces.get(key).unwrap().note()), Upkeep::Gone);
    assert!(decks
        .rings()
        .all(|(.., note)| upkeep(&note) == Upkeep::Gone));

    // 换个朝向在原地重搭：还是这座环，跟着转过去，不再等着收走。
    let turned = forge(Facing::East);
    decks.find_orphans(&[(turned.controller, turned.facing, true)], |_| true);
    decks.forges = vec![turned];
    decks.reseat();
    assert!(decks.orphans.is_empty() && decks.ringless().is_empty());
    let note = decks.spaces.get(key).unwrap().note();
    assert_eq!(decode_ring(note).unwrap().0, turned.ring());

    // 盖的拆光了，有人站着时先留着，人走了才收。只挖过的地方不算盖过。
    decks.lose_forge(&blocks);
    let hole = BlockPos::new(20, -1, 10);
    for p in [at, hole] {
        decks.set_on_ring(key, p, mw_world::AIR, &blocks).unwrap();
    }
    let stays = decks.orphans.take_due(&decks.spaces, &blocks, |_| true);
    assert!(stays.is_empty());
    decks.sweep(&blocks);
    assert_eq!(decks.rings().count(), 0);
}

#[test]
fn drops_see_the_ring_as_it_is_now() {
    use crate::authority::{block_table::BlockTable, drop_space::ServerSpaceDrops};
    use mw_mod_drops::{DropLocation, SpaceResolver};
    let blocks = block_registry(NAMES).unwrap();
    let forge = Forge {
        controller: BlockPos::new(8, 70, 58),
        facing: Facing::North,
    };
    let mut decks = Decks::default();
    let key = decks.raise(forge, &blocks).unwrap();
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(&NAMES.map(String::from), &items).unwrap());
    let drops = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key.0);
    let solid = |decks: &Decks| {
        drops.sync("base:overworld", decks, &table, 1000, [loc.clone()]);
        drops.resolve(&loc, 1000).unwrap().0.solid([3, -1, 5])
    };
    assert!(solid(&decks));
    let hole = BlockPos::new(3, -1, 5);
    decks
        .set_on_ring(key, hole, mw_world::AIR, &blocks)
        .unwrap();
    assert!(!solid(&decks), "刚挖开的坑下一步就看得到");
}
