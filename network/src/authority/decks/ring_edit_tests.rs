//! 环上的改动：客户端拿得到差别，日志重放和存盘都留得住。
use super::forge_tests::NAMES;
use super::journal::{decode_deltas, encode_deltas, Delta};
use super::*;
use crate::save_read::block_registry;
use mw_forge_ring::{Facing, Forge};
use mw_world::BlockRegistry;
use mw_world::AIR;

const FORGE: Forge = Forge {
    controller: BlockPos::new(8, 70, 58),
    facing: Facing::North,
};
const HOLE: BlockPos = BlockPos::new(3, -1, 5);

fn replay(into: &mut Decks, deltas: &[Delta]) {
    let blocks = block_registry(NAMES).unwrap();
    let read = decode_deltas(&encode_deltas(deltas)).unwrap();
    into.apply(read, &blocks).unwrap();
}

fn same(a: &Decks, b: &Decks, key: SpaceKey) -> bool {
    let [mut a, mut b] = [a, b].map(|d| d.spaces.get(key).unwrap().cells());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

#[test]
fn edits_reach_clients_and_survive_a_crash() {
    let blocks = block_registry(NAMES).unwrap();
    let names = NAMES.map(String::from);
    let mut decks = Decks::default();
    let key = decks.raise(FORGE, &blocks).unwrap();
    assert!(decks.take_deltas().is_empty(), "铺面不进日志");
    let (rev, first) = decks.ring_patch(key.0, 0, &names).unwrap();
    assert!(matches!(first, Patch::Whole(_)));

    decks.set_on_ring(key, HOLE, AIR, &blocks).unwrap();
    let mut log = decks.take_deltas();
    assert!(matches!(log[..], [Delta::Ring(..), Delta::Set(..)]));
    // 手里有上一版的只收到变了的那格；最新的什么也不缺；没有的收到改过的整份。
    let (now, patch) = decks.ring_patch(key.0, rev, &names).unwrap();
    assert!(matches!(patch, Patch::Cells(c) if c == [(HOLE, AIR)]));
    let (_, patch) = decks.ring_patch(key.0, now, &names).unwrap();
    assert!(matches!(patch, Patch::Cells(c) if c.is_empty()));
    for since in [0, now + 1] {
        let (_, patch) = decks.ring_patch(key.0, since, &names).unwrap();
        let Patch::Whole(bytes) = patch else {
            panic!("该给整份")
        };
        let space = Space::unpack(&bytes, mw_forge_ring::wrap(), &blocks).unwrap();
        assert_eq!(space.0.get(HOLE), AIR);
    }

    // 第二次改不用再记环自己。
    let lamp = blocks.lookup("base:deco_star_lamp").unwrap();
    decks.set_on_ring(key, HOLE, lamp, &blocks).unwrap();
    let more = decks.take_deltas();
    assert!(matches!(more[..], [Delta::Set(..)]));

    // 没存过盘：从空的重放，环和改动都回来，也不会再建一座。
    log.extend(more);
    let mut fresh = Decks::default();
    replay(&mut fresh, &log);
    assert!(same(&decks, &fresh, key));
    fresh.forges = vec![FORGE];
    assert!(fresh.ringless().is_empty());
    assert!(fresh.take_deltas().is_empty(), "重放不再产生日志");

    // 存了盘再改：重放不能把存下的改动铺没。
    let dir = tempfile::tempdir().unwrap();
    let mut store = mw_save::DirStore::create(dir.path(), &blocks, Default::default()).unwrap();
    decks.save(&mut store, &blocks).unwrap();
    let mut saved = Decks::open(&mut store, &blocks).unwrap();
    replay(&mut saved, &log[..1]);
    assert!(same(&decks, &saved, key));
}

#[test]
fn a_rebuilt_forge_does_not_get_its_old_ring_back() {
    let blocks = block_registry(NAMES).unwrap();
    let mut decks = Decks::default();
    let mut log = Vec::new();
    let mut last = None;
    for _ in 0..2 {
        let key = decks.raise(FORGE, &blocks).unwrap();
        decks.set_on_ring(key, HOLE, AIR, &blocks).unwrap();
        log.extend(decks.take_deltas());
        last = Some((key, decks.spaces.get(key).unwrap().cells().len()));
        decks.lose_forge(&blocks);
        assert!(decks.take_deltas().is_empty());
    }
    let mut fresh = Decks::default();
    replay(&mut fresh, &log);
    let (key, count) = last.unwrap();
    assert_eq!(fresh.rings.keys().copied().collect::<Vec<_>>(), [key]);
    assert_eq!(fresh.spaces.get(key).unwrap().cells().len(), count);
}

#[test]
fn the_rim_and_the_frame_stay_as_they_are() {
    let shape = mw_ring::RingShape::standard();
    for s in (0..80).filter(|&s| shape.zone(f64::from(s) + 0.5) == mw_ring::Zone::Rim) {
        assert!(!editable(BlockPos::new(0, -1, s)), "{s}");
    }
    assert!((0..80).any(|s| !editable(BlockPos::new(0, -1, s))));
    assert!(editable(HOLE) && editable(BlockPos::new(3, -3, 5)));
    assert!(!editable(BlockPos::new(3, -4, 5)), "骨架");
}

#[test]
fn height_limit_enforced_across_seam_and_legacy_over_height_stays_removable() {
    let blocks = block_registry(NAMES).unwrap();
    let names = NAMES.map(String::from);
    let mut decks = Decks::default();
    let std_shape = mw_ring::RingShape::standard();
    let h_max = std_shape.inner_build_height_limit();
    let std_wrap = mw_space_store::Wrap::new(std_shape.along(), std_shape.around());
    let key = decks.spaces.create(std_wrap);
    let ring = Ring {
        seat: mw_motion::Seat {
            at: [0.0, 1000.0, 0.0],
            turn: mw_motion::Quat::IDENTITY,
        },
        drive: Ring::rated_drive(
            std_shape,
            0,
            mw_physics::UniformGravity::overworld().magnitude(),
            false,
        ),
    };
    decks.rings.insert(key, ring);
    let space = decks.spaces.get(key).unwrap();
    for u in [
        -1,
        0,
        std_shape.along() as i32 - 1,
        std_shape.along() as i32,
    ] {
        for s in [0, 10, 20] {
            assert_eq!(
                check_place(space, BlockPos::new(u, h_max - 1, s)),
                mw_ring::PlaceCheck::Allowed
            );
            assert_eq!(
                check_place(space, BlockPos::new(u, h_max, s)),
                mw_ring::PlaceCheck::OverHeight { max_height: h_max }
            );
        }
    }
    assert_eq!(
        check_place(space, BlockPos::new(10, h_max + 5, 50)),
        mw_ring::PlaceCheck::Allowed,
        "外甲板不受内甲板限高限制"
    );
    // 旧版 480x80 环：既有超高方块仍可拆除，但不可继续超高加盖。
    let legacy = decks.raise(FORGE, &blocks).unwrap();
    let legacy_shape = mw_ring::RingShape::legacy();
    let legacy_max = legacy_shape.inner_build_height_limit();
    let high = BlockPos::new(5, legacy_max + 4, 10);
    decks
        .set_on_ring(legacy, high, BlockId(1), &blocks)
        .unwrap();
    let legacy_space = decks.spaces.get(legacy).unwrap();
    assert!(editable_in(legacy_space, high), "旧档超高方块仍可拆除");
    assert_eq!(
        check_place(legacy_space, high),
        mw_ring::PlaceCheck::OverHeight {
            max_height: legacy_max
        }
    );
    assert_eq!(ring_shape_of(legacy_space).along(), mw_ring::LEGACY_ALONG);
    // 修订号与补丁按实际尺寸工作。
    let _ = decks.ring_patch(legacy.0, 0, &names).unwrap();
    let log = decks.take_deltas();
    let mut fresh = Decks::default();
    replay(&mut fresh, &log);
    assert_eq!(
        ring_shape_of(fresh.spaces.get(legacy).unwrap()).along(),
        mw_ring::LEGACY_ALONG
    );
    assert_eq!(fresh.spaces.get(legacy).unwrap().get(high), BlockId(1));
}
