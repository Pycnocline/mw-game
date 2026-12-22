//! 单机存下的大环，服务端读得出来。
use super::*;
use mw_motion::{Drive, Quat, Seat};
use mw_space_store::SaveLedger;
use mw_space_walk::encode_ring;
use mw_world::AIR;

#[test]
fn a_ring_saved_by_the_single_player_game_opens_here() {
    let names = ["base:air", "base:stone"];
    let blocks = crate::save_read::block_registry(names).unwrap();
    let dir = std::env::temp_dir().join(format!("mw-decks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = mw_save::DirStore::create(&dir, &blocks, Default::default()).unwrap();
    assert!(Decks::open(&mut store, &blocks).unwrap().rings.is_empty());

    let ring = Ring {
        seat: Seat {
            at: [10.0, 200.0, -4.0],
            turn: Quat::about([0.0, 1.0, 0.0], 0.5),
        },
        drive: Drive::steady(500, 0.25, 1.0 / 120.0),
    };
    let at = BlockPos::new(479, 2, 0);
    let mut made = Decks::default();
    let key = made.add_ring(ring, &[(at, BlockId(1))]);
    let space = made.spaces.get_mut(SpaceKey(key)).unwrap();
    space.set_note(encode_ring(&ring, None));
    let cart = made.spaces.create(None);
    made.spaces
        .get_mut(cart)
        .unwrap()
        .set_note(b"cart".to_vec());
    let mut ledger = SaveLedger::default();
    made.spaces.save(&mut store, &mut ledger, &blocks).unwrap();

    let read = Decks::open(&mut store, &blocks).unwrap();
    let deck = read.at(key, 9_000).unwrap();
    assert!(read.at(cart.0, 9_000).is_none(), "载具不挡开服，也还上不去");
    assert_eq!(deck.placed, made.at(key, 9_000).unwrap().placed);
    let is = |x, want| matches!(deck.cell(BlockPos::new(x, 2, 0)), DeckCell::Block(b) if b == want);
    assert!(is(-1, BlockId(1)) && is(479, BlockId(1)) && is(0, AIR));
    assert!(matches!(
        deck.cell(BlockPos::new(0, -4, 0)),
        DeckCell::Frame
    ));

    let space = made.spaces.get_mut(SpaceKey(key)).unwrap();
    space.set_note(b"broken".to_vec());
    made.spaces.save(&mut store, &mut ledger, &blocks).unwrap();
    assert!(
        Decks::open(&mut store, &blocks).is_err(),
        "坏掉的不能悄悄丢掉"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

impl Decks {
    pub(in crate::authority) fn add_ring(
        &mut self,
        ring: Ring,
        blocks: &[(BlockPos, BlockId)],
    ) -> u32 {
        use mw_ring::RingShape;
        let shape = RingShape::standard();
        let wrap = mw_space_store::Wrap::new(shape.along(), shape.around());
        let key = self.spaces.create(wrap);
        let space = self.spaces.get_mut(key).unwrap();
        for &(at, block) in blocks {
            space.set(at, block);
        }
        self.rings.insert(key, ring);
        key.0
    }
}
