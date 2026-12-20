//! 基础接线测试的共用夹具：真实的玩家、容器、掉落状态加内存假地形。
#![allow(dead_code, missing_docs)]

mod cursor_kit;
pub mod terrain;

use mw_actions::base::{commit, run_base, BaseHosts, BaseStages, BaseViews};
use mw_actions::{Action, Outcome, Request};
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_mod_containers::{Containers, ContainersDomain, ContainersStage, Intent as BoxIntent, Kind};
use mw_mod_drops::{DropsDomain, DropsRead, DropsStage, DropsSystem, Intent as DropIntent};
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_runtime::action::{Domain, Ledger, Place, Reject, ResKey};
use std::sync::Arc;
use terrain::Terrain;

const ITEMS: &str = r#"{"items":[
 {"key":"cobble","name":"圆石","category":"block","max_stack":64},
 {"key":"dirt","name":"泥土","category":"block","max_stack":64},
 {"key":"stone","name":"石头","category":"block","max_stack":64},
 {"key":"chest","name":"箱子","category":"block","max_stack":64},
 {"key":"slab","name":"半砖","category":"block","max_stack":64},
 {"key":"pick_stone","name":"石镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":3}},
 {"key":"pick_wood","name":"木镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":0,"speed_pct":120,"max_durability":3}},
 {"key":"pick_frail","name":"脆镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":1}},
 {"key":"strap","name":"背带","category":"tool","max_stack":4,"expand":{"kind":"strap","slots":9}},
 {"key":"core","name":"增容核","category":"tool","max_stack":1,"expand":{"kind":"core","factor":2}},
 {"key":"satchel","name":"收纳包","category":"tool","max_stack":1,"expand":{"kind":"pack","slots":6}},
 {"key":"axe","name":"斧","category":"tool","max_stack":1,
  "tool":{"kind":"axe","tier":1,"speed_pct":150,"max_durability":3}}
]}"#;

/// 合成格测试用：两块圆石摆成一竖排出一块石头，泥土加圆石无序出两块半砖。
const RECIPES: &str = r#"{"recipes":[
 {"id":"stone_pair","output":{"item":"stone"},"shape":["c","c"],"key":{"c":"cobble"}},
 {"id":"slabs","output":{"item":"slab","count":2},"shapeless":["dirt","cobble"]}
]}"#;

pub const ME: u64 = 1;
pub const OTHER: u64 = 2;
/// 玩家一的脚底；眼位约 `[0.5, 65.62, 0.5]`。
pub const FEET: [f64; 3] = [0.5, 64.0, 0.5];
/// 正前方两格、与眼同高的格子，最常用的目标。
pub const AHEAD: [i32; 3] = [0, 65, 2];

pub struct World {
    pub reg: Arc<ItemRegistry>,
    pub players: PlayersState,
    pub terrain: Terrain,
    pub chests: Containers,
    pub drops: DropsSystem,
    seq: u64,
}

pub fn pose() -> Pose {
    Pose {
        pos: FEET,
        yaw: 0.0,
        pitch: 0.0,
    }
}

impl World {
    pub fn new() -> Self {
        let reg = Arc::new(ItemRegistry::from_json(ITEMS).unwrap());
        let mut players = PlayersState::new(reg.clone());
        let recipes = RecipeRegistry::from_json(&reg, RECIPES).unwrap();
        players.set_recipes(Arc::new(recipes));
        let mut w = Self {
            players,
            terrain: Terrain::default(),
            chests: Containers::new(reg.clone()),
            drops: DropsSystem::empty().with_items(reg.clone()),
            reg,
            seq: 0,
        };
        w.join(ME, &[]);
        w
    }

    pub fn stack(&self, item: &str, n: u32) -> ItemStack {
        ItemStack::new(self.reg.id(item).unwrap(), n)
    }

    /// 玩家入场，快捷栏从第 0 格起依次放入给定物品。
    pub fn join(&mut self, id: u64, held: &[(&str, u32)]) {
        let mut core = PlayerCore::new(pose());
        for (i, (item, n)) in held.iter().enumerate() {
            core.survival.inv.set(i, Some(self.stack(item, *n)));
        }
        self.players.insert(id, core, 0);
    }

    /// 副手放入物品。
    pub fn set_off(&mut self, id: u64, item: &str, n: u32) {
        let mut core = self.players.core(id).unwrap().clone();
        core.survival.off.set(0, Some(self.stack(item, n)));
        self.players.insert(id, core, 0);
    }

    /// 玩家改为创造模式，创造背包第 0 格放入物品（可空）。
    pub fn go_creative(&mut self, id: u64, held: &[(&str, u32)]) {
        let mut core = self.players.core(id).unwrap().clone();
        core.mode = mw_mod_player::Mode::Creative;
        for (i, (item, n)) in held.iter().enumerate() {
            core.creative.inv.set(i, Some(self.stack(item, *n)));
        }
        self.players.insert(id, core, 0);
    }

    /// 玩家在指定模式背包里的副手物品件数。
    pub fn off_count(&self, id: u64) -> u32 {
        self.players
            .core(id)
            .unwrap()
            .active()
            .off_held()
            .map_or(0, |s| s.count)
    }

    /// 把主背包的第 `from` 格起全部塞满石头，只留 `free` 个空格。
    pub fn fill_inventory(&mut self, id: u64, from: usize, free: usize) {
        let stone = self.stack("stone", 64);
        let mut core = self.players.core(id).unwrap().clone();
        let end = core.survival.inv.len() - free;
        for i in from..end {
            core.survival.inv.set(i, Some(stone));
        }
        self.players.insert(id, core, 0);
    }

    pub fn put_block(&mut self, pos: [i32; 3], block: mw_world::BlockId) {
        self.terrain.blocks.insert(pos, block);
    }

    /// 在 `pos` 建一个箱子并放入物品。
    pub fn put_chest(&mut self, pos: [i32; 3], stacks: &[(&str, u32)]) {
        let create = BoxIntent::Create {
            pos,
            kind: Kind::Chest,
            slots: 27,
        };
        self.apply_box(create);
        let stacks = stacks
            .iter()
            .map(|(k, n)| (ResKey::plain(*k), *n))
            .collect();
        self.apply_box(BoxIntent::Put {
            pos,
            stacks,
            expect: None,
        });
    }

    fn apply_box(&mut self, intent: BoxIntent) {
        let checked = ContainersDomain::check(&self.chests, &intent).unwrap();
        let mut stage = ContainersStage::default();
        ContainersDomain::apply(&self.chests, &mut stage, &checked.plan).unwrap();
        mw_mod_containers::commit(&mut self.chests, stage, 0);
    }

    /// 在地面放一堆，返回掉落编号。
    pub fn put_drop(&mut self, pos: [f32; 3], item: &str, count: u32) -> u64 {
        let intent = DropIntent::Spawn {
            pos,
            vel: [0.0; 3],
            key: ResKey::plain(item),
            count,
            delay_ms: 0,
        };
        let checked = DropsDomain::check(&self.drops, &intent).unwrap();
        let mut stage = DropsStage::default();
        DropsDomain::apply(&self.drops, &mut stage, &checked.plan).unwrap();
        mw_mod_drops::commit(&mut self.drops, stage, 0);
        self.drops.near(pos, 0.5).last().unwrap().id
    }

    pub fn views(&self) -> BaseViews<'_> {
        BaseViews {
            player: &self.players,
            terrain: &self.terrain,
            containers: &self.chests,
            drops: &self.drops,
        }
    }

    pub fn request(&mut self, player: u64, action: Action) -> Request {
        self.seq += 1;
        Request {
            player,
            op: self.seq,
            now_ms: 1000 + self.seq,
            seq: self.seq,
            action,
            expect: Vec::new(),
        }
    }

    /// 只核对不提交，状态不变。
    pub fn check(&self, req: &Request) -> Result<Outcome<BaseStages>, Reject> {
        run_base(&self.views(), req)
    }

    /// 核对通过则按操作表顺序提交。
    pub fn exec(&mut self, req: &Request) -> Result<Outcome<BaseStages>, Reject> {
        let out = self.check(req)?;
        let mut state = std::mem::take(&mut self.terrain.state);
        let mut hosts = BaseHosts {
            players: &mut self.players,
            terrain_store: &mut self.terrain,
            terrain: &mut state,
            containers: &mut self.chests,
            drops: &mut self.drops,
        };
        commit(
            out.stages.clone(),
            req.action.kind(),
            &mut hosts,
            req.now_ms,
        );
        self.terrain.state = state;
        Ok(out)
    }

    /// 某物品在全体玩家背包、全部容器与地面的总数。
    pub fn total(&self, item: &str) -> i64 {
        let key = |s: &ItemStack| self.reg.get(s.item).key.clone();
        let mut sum = 0i64;
        for id in self.players.ids() {
            let inv = self.players.core(id).unwrap().active();
            for s in inv.inv.slots().iter().chain(inv.pack.slots()).flatten() {
                if key(s) == item {
                    sum += i64::from(s.count);
                }
            }
        }
        for (_, chest) in self.chests.iter() {
            for s in chest.slots().iter().flatten() {
                if key(s) == item {
                    sum += i64::from(s.count);
                }
            }
        }
        for pile in self.drops.near([0.0; 3], 1.0e6) {
            if pile.key.item == item {
                sum += i64::from(pile.count);
            }
        }
        sum
    }

    pub fn count_in_inv(&self, id: u64, item: &str) -> i64 {
        let inv = self.players.core(id).unwrap().active();
        inv.inv
            .slots()
            .iter()
            .chain(inv.pack.slots())
            .flatten()
            .filter(|s| self.reg.get(s.item).key == item)
            .map(|s| i64::from(s.count))
            .sum()
    }

    /// 全部可观察状态的摘要，拒绝后必须不变。
    pub fn digest(&self) -> String {
        let items = ["cobble", "dirt", "stone", "chest", "pick_stone", "axe"];
        let totals: Vec<i64> = items.iter().map(|i| self.total(i)).collect();
        format!(
            "{:?}|{:?}|{}|{}|{}|{}|{:?}|{:?}",
            self.terrain.blocks,
            totals,
            self.players.rev(ME),
            self.players.rev(OTHER),
            self.drops.rev(),
            self.terrain.state.placements,
            self.chests
                .iter()
                .map(|(p, _)| (*p, self.chests.revision(*p)))
                .collect::<Vec<_>>(),
            self.players.core(ME).map(|c| c.active().selected),
        )
    }
}

/// 本次操作的某物品净产出：铸造减销毁，按物品名汇总。
pub fn net_minted(ledger: &Ledger, item: &str) -> i64 {
    ledger
        .0
        .iter()
        .filter(|(k, _, _)| k.item == item)
        .map(|(_, place, delta)| match place {
            Place::Mint(_) | Place::Burn(_) => -delta,
            _ => 0,
        })
        .sum()
}
