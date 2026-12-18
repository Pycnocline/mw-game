use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::pump::Power;
use mw_logistics::tag::TagMap;
use mw_logistics::tag_machine::TagMachine;
use mw_logistics::Blocked;
use mw_world::{register_machine_blocks, BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::HashMap;

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

struct Units(u32);
impl Power for Units {
    fn draw(&mut self, u: u32) -> bool {
        let ok = self.0 >= u;
        if ok {
            self.0 -= u;
        }
        ok
    }
}

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 0, 0)
}

/// Machine at x = 0, item pipes from x = 1 to 3 and from x = -1 to -2.
fn world() -> (Grid, ConduitBlocks) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let blocks = ConduitBlocks::from_registry(&reg);
    let pipe = reg.lookup("base:pipe_t0").unwrap();
    let mut g: HashMap<_, _> = [1, 2, 3, -1, -2].iter().map(|&x| (p(x), pipe)).collect();
    g.insert(p(0), reg.lookup("base:generator").unwrap());
    g.insert(p(9), pipe); // a separate, far away network
    (Grid(g), blocks)
}

#[test]
fn tags_both_adjacent_networks_and_nothing_else() {
    let (g, blocks) = world();
    let (mut tags, mut power) = (TagMap::default(), Units(10));
    let m = TagMachine { at: p(0), tag: 6 };
    assert_eq!(m.work(&g, &blocks, &mut tags, &mut power), Ok(5));
    assert_eq!(
        [-2, -1, 1, 2, 3, 9].map(|x| tags.tag_at(p(x))),
        [6, 6, 6, 6, 6, 0]
    );
    assert_eq!(power.0, 8);
    // Nothing left to do: no energy, no change.
    assert_eq!(
        m.work(&g, &blocks, &mut tags, &mut power),
        Err(Blocked::AlreadyTagged)
    );
    assert_eq!(power.0, 8);
}

#[test]
fn an_existing_tag_is_never_overwritten() {
    let (g, blocks) = world();
    let mut tags = TagMap::default();
    tags.set(p(1), 3);
    let m = TagMachine { at: p(0), tag: 6 };
    // The right-hand network is tagged; only the left one changes.
    assert_eq!(m.work(&g, &blocks, &mut tags, &mut Units(10)), Ok(2));
    assert_eq!([-2, -1, 1, 2].map(|x| tags.tag_at(p(x))), [6, 6, 3, 0]);
}

#[test]
fn no_power_means_no_change_and_no_adjacent_conduit_means_no_route() {
    let (g, blocks) = world();
    let mut tags = TagMap::default();
    let m = TagMachine { at: p(0), tag: 6 };
    assert_eq!(
        m.work(&g, &blocks, &mut tags, &mut Units(1)),
        Err(Blocked::NoPower)
    );
    assert_eq!(tags.entries().count(), 0);
    let lonely = TagMachine { at: p(20), tag: 6 };
    assert_eq!(
        lonely.work(&g, &blocks, &mut tags, &mut Units(10)),
        Err(Blocked::NoRoute)
    );
    assert_eq!(
        TagMachine { at: p(0), tag: 0 }.work(&g, &blocks, &mut tags, &mut Units(10)),
        Err(Blocked::NoRoute)
    );
}
