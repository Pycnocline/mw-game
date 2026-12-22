//! 附着空间在服务端的样子：读存档里的大环，按模拟时间给出它们此刻的姿态和方块。
//!
//! 在上面挖放、新建空间、把方块和转动发给客户端都还没有接。开服期间内容不变，所以不写回存档。
use anyhow::{anyhow, Result};
use mw_motion::Time;
use mw_ring::Cell;
use mw_save::StateStore;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_space_walk::{decode_ring, Ring};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 一个维度里的全部附着空间。
#[derive(Default)]
pub(super) struct Decks {
    spaces: Spaces,
    rings: BTreeMap<SpaceKey, Ring>,
}

/// 某一刻的一个附着空间。
#[derive(Clone, Copy)]
pub(super) struct Deck<'a> {
    space: &'a Space,
    pub(super) placed: Placed,
    pub(super) hold: Hold,
}

/// 附着空间里的一格。
pub(super) enum DeckCell {
    Block(BlockId),
    /// 不在方块数据里的骨架，一直实心。
    Frame,
}

impl Decks {
    /// 读当前作用域的附着空间，没存过就是空的；损坏则拒绝开服，与其他状态域一致。
    pub(super) fn open(store: &mut dyn StateStore, blocks: &dyn BlockRegistry) -> Result<Self> {
        let (spaces, _, missing) =
            Spaces::load(store, blocks).map_err(|e| anyhow!("attached spaces: {e}"))?;
        if !missing.is_empty() {
            eprintln!("mw-network: attached spaces skip unknown blocks {missing:?}");
        }
        let mut rings = BTreeMap::new();
        // 首尾相接的才是大环；载具也存在这里，服务端还不认识，原样留在存档里。
        for (key, space) in spaces.iter().filter(|(_, s)| s.wrap().is_some()) {
            let (ring, _) = decode_ring(space.note())
                .ok_or_else(|| anyhow!("attached space {}: bad pose", key.0))?;
            rings.insert(key, ring);
        }
        Ok(Self { spaces, rings })
    }

    /// 编号对应的空间在 `now_ms` 时的样子。
    pub(super) fn at(&self, key: u32, now_ms: u64) -> Option<Deck<'_>> {
        let key = SpaceKey(key);
        let now = Time::from_ms(i64::try_from(now_ms).ok()?);
        Some(Deck {
            space: self.spaces.get(key)?,
            placed: self.rings.get(&key)?.placed(now)?,
            hold: Ring::HOLD,
        })
    }

    /// 全部空间在 `now_ms` 时的样子，按编号升序。
    pub(super) fn all(&self, now_ms: u64) -> impl Iterator<Item = (u32, Deck<'_>)> {
        let keys = self.rings.keys();
        keys.filter_map(move |key| Some((key.0, self.at(key.0, now_ms)?)))
    }

    #[cfg(test)]
    pub(super) fn add_ring(&mut self, ring: Ring, blocks: &[(BlockPos, BlockId)]) -> u32 {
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

impl Deck<'_> {
    /// 一格里有什么，坐标可以绕过整圈。
    pub(super) fn cell(&self, p: BlockPos) -> DeckCell {
        let c = Cell {
            u: p.x,
            h: p.y,
            s: p.z,
        };
        match &self.placed.grid {
            Grid::Ring(ring) if ring.is_frame(c) => DeckCell::Frame,
            _ => DeckCell::Block(self.space.get(p)),
        }
    }
}

#[cfg(test)]
mod tests {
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
        let is =
            |x, want| matches!(deck.cell(BlockPos::new(x, 2, 0)), DeckCell::Block(b) if b == want);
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
}
