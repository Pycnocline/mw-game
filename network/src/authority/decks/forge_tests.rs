//! 环跟着熔星炉来去，发出去的方块对得上。
use super::*;
use crate::save_read::block_registry;
use mw_forge_ring::{decode_owner, wrap, Facing};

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
    assert_eq!(decode_owner(&note), Some(forge.controller));

    let names = NAMES.map(String::from);
    let bytes = decks.packed(sent, &names).unwrap();
    assert!(bytes.len() < 1 << 20, "{}", bytes.len());
    let (back, missing) = Space::unpack(&bytes, wrap(), &blocks).unwrap();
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
    assert_eq!(again.owners.get(&key), Some(&forge.controller));
    assert!(again.ringless().is_empty());
    assert!(again.take_deltas().is_empty(), "没改过的环不进日志");

    // 还在、只是暂时不成形，或者区块没载入：都留着。
    decks.drop_ownerless(&[(forge.controller, forge.facing, false)], |_| true);
    decks.drop_ownerless(&[], |_| false);
    assert_eq!(decks.rings().count(), 1);
    decks.drop_ownerless(&[], |_| true);
    assert_eq!(decks.rings().count(), 0);
    assert!(decks.packed(sent, &names).is_err());
    assert!(decks.at(sent, 0).is_none());
}
