//! 站在大环上挖放：谁能改、改哪里、扣不扣东西。
use super::tests_aboard::{rig, Rig};
use super::*;
use crate::authority::block_table::BlockTable;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec::execute_command;
use crate::authority::handoff::HandoffLog;
use crate::dimension::DimScope;
use mw_actions::BREAK_NO_DROP;
use mw_fleet::DeckEdit;
use mw_session::OpId;
use mw_space_store::SpaceKey;
use mw_world::{BlockDef, BlockId, BlockPos, ChunkPos, Registry, AIR};
use std::sync::Arc;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);
const STONE: BlockId = BlockId(1);
const CHEST: BlockId = BlockId(2);
/// 朝上的面。
const TOP: u8 = 2;

struct Site {
    rig: Rig,
    op: u64,
    _log: tempfile::TempDir,
}

impl Site {
    fn new(blocks: &[[i32; 3]]) -> Result<Self> {
        let mut rig = rig(&[], blocks)?;
        let log = tempfile::tempdir()?;
        rig.st.handoff = Some(HandoffLog::open(log.path())?);
        rig.st.admit_player(ME, None, [0.5, 1.0, 0.5], 0);
        let mut all = Registry::new();
        all.register(BlockDef::solid("base:stone", 1)).unwrap();
        let items = mw_sandbox::builtin().unwrap().0;
        let mut table = BlockTable::build(&rig.st.block_names, &items)?;
        table.learn_ring(&all, &items);
        rig.st.block_table = Arc::new(table);
        Ok(Self {
            rig,
            op: 0,
            _log: log,
        })
    }

    fn at(&self, by: [i32; 3]) -> [i32; 3] {
        let base = self.rig.start.map(|v| v.floor() as i32);
        [0, 1, 2].map(|i| base[i] + by[i])
    }

    /// 改离起点这么远的一格，沿环的坐标多写 `laps` 圈。被拒时返回给玩家看的话。
    fn edit(&mut self, by: [i32; 3], laps: i32, put: bool) -> Result<(), String> {
        let [x, y, z] = self.at(by);
        let cmd = AuthorityCommand::Deck(DeckEdit {
            space: self.rig.space,
            pos: [x + 480 * laps, y, z],
            face: if put { TOP } else { BREAK_NO_DROP },
            put: put.then_some((0, mw_world::LOOK_NONE)),
        });
        self.send(&cmd)
    }

    fn send(&mut self, cmd: &AuthorityCommand) -> Result<(), String> {
        let raw = cmd.encode().unwrap();
        self.op += 1;
        let (op, scope) = (OpId(self.op), DimScope::main());
        let chunk = ChunkPos::new(0, 0, 0);
        let st = &mut self.rig.st;
        let done = execute_command(st, &TICKET, op, &scope, &raw, cmd, chunk);
        match done {
            Ok(_) => Ok(()),
            Err(e) => Err(st.decks.untold(ME).unwrap_or(format!("没有留话：{e:#}"))),
        }
    }

    fn dig(&mut self, by: [i32; 3], laps: i32) -> Result<(), String> {
        self.edit(by, laps, false)
    }

    fn block(&self, by: [i32; 3]) -> BlockId {
        let [x, y, z] = self.at(by);
        let ring = self.rig.st.decks.ring(SpaceKey(self.rig.space));
        ring.unwrap().1.get(BlockPos::new(x, y, z))
    }
}

#[test]
fn only_someone_on_the_ring_digs_it_and_the_seam_is_no_wall() -> Result<()> {
    // 起点在第 0 格，往回一格就越过首尾相接的地方。
    let mut site = Site::new(&[[-1, 0, 0], [2, 0, 0], [20, 0, 0]])?;
    assert_eq!(site.dig([2, 0, 0], 0).unwrap_err(), "要站在上面才能改它");
    assert!(site.rig.ride([0.0; 3])?);
    assert_eq!(site.dig([20, 0, 0], 0).unwrap_err(), "太远了");
    assert_eq!(site.block([20, 0, 0]), STONE);

    let key = SpaceKey(site.rig.space);
    let first = site.rig.st.decks.ring_revision(key);
    assert_eq!(site.dig([2, 0, 0], 0), Ok(()));
    assert_eq!(site.block([2, 0, 0]), AIR);
    // 同一格写成另一圈的坐标也认。
    assert_eq!(site.dig([-1, 0, 0], 1), Ok(()));
    assert_eq!(site.block([-1, 0, 0]), AIR);
    assert_eq!(site.rig.st.decks.ring_revision(key), first + 2);
    Ok(())
}

#[test]
fn placing_costs_an_item_and_never_buries_anyone() -> Result<()> {
    let mut site = Site::new(&[[2, 0, 0], [-2, 0, 0], [0, -1, 0], [-1, -1, 0]])?;
    assert!(site.rig.ride([0.0; 3])?);
    assert!(site.edit([2, 0, 0], 0, true).is_err(), "手里没有东西");
    site.rig.st.players.give(ME, "stone", 2, 0)?;
    assert_eq!(site.edit([2, 0, 0], 0, true), Ok(()));
    assert_eq!(site.block([2, 1, 0]), STONE);
    assert!(site.edit([0, -1, 0], 0, true).is_err(), "自己站在那格");
    assert_eq!(site.block([0, 0, 0]), AIR);
    // 第二块还在手里，放得出去；放完就没有了。
    assert_eq!(site.edit([-2, 0, 0], 1, true), Ok(()));
    assert_eq!(site.block([-2, 1, 0]), STONE);
    assert!(site.edit([-1, -1, 0], 0, true).is_err(), "用完了");
    Ok(())
}

#[test]
fn a_chest_on_the_ring_opens_only_for_those_beside_it() -> Result<()> {
    let floor: Vec<_> = (-12..=2).map(|x| [x, -1, 0]).collect();
    let mut site = Site::new(&floor)?;
    assert!(site.rig.ride([0.0; 3])?);
    site.rig.st.players.give(ME, "chest", 1, 0)?;
    // 放在首尾相接处的另一边，坐标写成多一圈的。
    assert_eq!(site.edit([-2, -1, 0], 1, true), Ok(()));
    assert_eq!(site.block([-2, 0, 0]), CHEST);

    // 口袋坐标只有一种写法：一圈以内的那格。
    let [x, y, z] = site.at([-2, 0, 0]);
    let at = mw_fleet::pocket(SpaceKey(site.rig.space), BlockPos::new(x + 480, y, z));
    let at = [at.x, at.y, at.z];
    let bag = |site: &Site| {
        let (players, stone) = (&site.rig.st.players, "stone");
        let id = players.registry().id(stone).unwrap();
        players.core(ME).unwrap().survival.inv.count(id)
    };
    let shift = |kind, slot| AuthorityCommand::Container {
        pos: at,
        kind,
        slot,
        count: 5,
        expect_rev: 0,
    };
    site.rig.st.players.give(ME, "stone", 5, 0)?;
    assert_eq!(site.send(&shift(1, 0)), Ok(()));
    assert_eq!(bag(&site), 0);
    let held = |site: &Site| {
        let boxes = &site.rig.st.chests.containers;
        boxes
            .get(at)
            .map(|c| c.keyed()[0].as_ref().map_or(0, |s| s.1))
    };
    assert_eq!(held(&site), Some(5));

    // 走远了够不着，走回来取得出。
    let walk = |site: &mut Site, to: f32| {
        site.rig.wait(400);
        assert!(site.rig.ride([to, 0.0, 2.0]).unwrap(), "{to}");
    };
    // 从箱子旁边绕过去。
    for to in [0.0, -2.0, -4.0, -6.0, -8.0, -10.0, -12.0] {
        walk(&mut site, to);
    }
    assert!(site.send(&shift(0, 0)).is_err(), "隔着十格");
    assert_eq!(held(&site), Some(5));
    walk(&mut site, -10.0);
    walk(&mut site, -8.0);
    walk(&mut site, -6.0);
    assert_eq!(site.send(&shift(0, 0)), Ok(()));
    assert_eq!((held(&site), bag(&site)), (Some(0), 5));
    Ok(())
}
