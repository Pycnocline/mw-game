//! 剪刀采集测试的独立夹具（带真实 `mw-sandbox` 物品与可选农耕物品）。

use mw_actions::base::{commit, run_base, BaseHosts, BaseStages, BaseViews};
use mw_actions::{Action, Request};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Containers;
use mw_mod_drops::{DropsRead, DropsSystem};
use mw_mod_player::{Mode, PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{BreakSpec, TerrainRead, TerrainState, TerrainWrite};
use mw_runtime::action::Reject;
use mw_world::state::Aabb;
use mw_world::{BlockId, Body, HarvestReq, ToolKind};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const ME: u64 = 1;
pub const LEAVES: BlockId = BlockId(1);
pub const LEAVES_BIRCH: BlockId = BlockId(2);
pub const GRASS_TUFT: BlockId = BlockId(3);
pub const TALL_GRASS: BlockId = BlockId(4);

pub fn reg(with_farm: bool) -> Arc<ItemRegistry> {
    let mut cat = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    if with_farm {
        let farm = r#"{"items":[
            {"key":"sapling_oak","name":"橡树苗","category":"material","max_stack":64,"color":1},
            {"key":"sapling_birch","name":"白桦树苗","category":"material","max_stack":64,"color":1},
            {"key":"seed_wheat","name":"麦种","category":"material","max_stack":64,"color":1}
        ]}"#;
        cat.append(farm, r#"{"recipes":[]}"#).unwrap();
    }
    Arc::new(cat.build().unwrap().0)
}

#[derive(Default)]
pub struct Flat {
    pub blocks: BTreeMap<[i32; 3], BlockId>,
    pub state: TerrainState,
}

impl TerrainRead for Flat {
    fn block(&self, pos: [i32; 3]) -> Option<BlockId> {
        Some(self.blocks.get(&pos).copied().unwrap_or(mw_world::AIR))
    }
    fn chunk_rev(&self, c: [i32; 3]) -> Option<u64> {
        Some(self.state.rev(c))
    }
    fn replaceable(&self, _: [i32; 3]) -> bool {
        false
    }
    fn liquid(&self, _: [i32; 3]) -> bool {
        false
    }
    fn break_spec(&self, b: BlockId) -> Option<BreakSpec> {
        let name = match b {
            LEAVES => "base:leaves",
            LEAVES_BIRCH => "base:leaves_birch",
            GRASS_TUFT => "base:grass_tuft",
            TALL_GRASS => "base:tall_grass",
            _ => return None,
        };
        let req = HarvestReq {
            kind: ToolKind::Shears,
            min_tier: 1,
        };
        Some(BreakSpec {
            name: name.into(),
            hardness_ms: 0,
            tool: Some(req.kind),
            min_tier: req.min_tier,
            drops: Vec::new(),
            container: None,
        })
    }
    fn solid(&self, pos: [i32; 3]) -> bool {
        self.blocks.contains_key(&pos)
    }
    fn holds(&self, pos: [i32; 3]) -> bool {
        self.blocks.contains_key(&pos)
    }
    fn sight_boxes(&self, pos: [i32; 3]) -> Vec<Aabb> {
        if self.solid(pos) {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    }
    fn submerged_in(&self, _: BlockId) -> Option<BlockId> {
        None
    }
    fn body(&self, _: BlockId) -> Option<Body> {
        None
    }
    fn block_id(&self, n: &str) -> Option<BlockId> {
        match n {
            "base:leaves" => Some(LEAVES),
            "base:leaves_birch" => Some(LEAVES_BIRCH),
            "base:grass_tuft" => Some(GRASS_TUFT),
            "base:tall_grass" => Some(TALL_GRASS),
            _ => None,
        }
    }
    fn stacked(&self, _: [i32; 3], _: u8, _: BlockId) -> Option<BlockId> {
        None
    }
    fn placed_variant(&self, b: BlockId, _: u8, _: u8) -> Option<BlockId> {
        Some(b)
    }
}

impl TerrainWrite for Flat {
    fn set(&mut self, pos: [i32; 3], block: BlockId) {
        if block == mw_world::AIR {
            self.blocks.remove(&pos);
        } else {
            self.blocks.insert(pos, block);
        }
    }
}

pub struct Rig {
    pub items: Arc<ItemRegistry>,
    pub players: PlayersState,
    pub flat: Flat,
    pub boxes: Containers,
    pub drops: DropsSystem,
}

impl Rig {
    pub fn new(with_farm: bool, pos: [i32; 3], block: BlockId) -> Self {
        let items = reg(with_farm);
        let players = PlayersState::new(items.clone());
        let mut flat = Flat::default();
        flat.blocks.insert(pos, block);
        let boxes = Containers::new(items.clone());
        let drops = DropsSystem::empty().with_items(items.clone());
        Self {
            items,
            players,
            flat,
            boxes,
            drops,
        }
    }

    pub fn join(
        &mut self,
        pos: [i32; 3],
        main: Option<ItemStack>,
        off: Option<ItemStack>,
        creative: bool,
    ) {
        let feet = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 - 1.0,
            pos[2] as f64 - 1.5,
        ];
        let mut core = PlayerCore::new(Pose {
            pos: feet,
            yaw: 0.0,
            pitch: 0.0,
        });
        core.mode = if creative {
            Mode::Creative
        } else {
            Mode::Survival
        };
        if let Some(m) = main {
            core.active_mut().inv.set(0, Some(m));
        }
        if let Some(o) = off {
            core.active_mut().off.set(0, Some(o));
        }
        self.players.insert(ME, core, 0);
    }

    pub fn run_break(
        &mut self,
        pos: [i32; 3],
        face: u8,
    ) -> Result<mw_actions::Outcome<BaseStages>, Reject> {
        let req = Request {
            player: ME,
            op: 1,
            now_ms: 1000,
            seq: 1,
            action: Action::Break { pos, face },
            expect: Vec::new(),
        };
        let out = {
            let views = BaseViews {
                player: &self.players,
                terrain: &self.flat,
                containers: &self.boxes,
                drops: &self.drops,
                gate: &mw_runtime::action::OpenGate,
            };
            run_base(&views, &req)?
        };
        let mut state = std::mem::take(&mut self.flat.state);
        let mut hosts = BaseHosts {
            players: &mut self.players,
            terrain_store: &mut self.flat,
            terrain: &mut state,
            containers: &mut self.boxes,
            drops: &mut self.drops,
        };
        commit(
            out.stages.clone(),
            req.action.kind(),
            &mut hosts,
            req.now_ms,
        );
        self.flat.state = state;
        Ok(out)
    }

    pub fn bag_count(&self, key: &str) -> u32 {
        self.players
            .core(ME)
            .unwrap()
            .active()
            .inv
            .slots()
            .iter()
            .flatten()
            .filter(|s| self.items.get(s.item).key == key)
            .map(|s| s.count)
            .sum()
    }

    pub fn ground_count(&self, key: &str) -> u32 {
        self.drops
            .near([0.0; 3], 1.0e6)
            .into_iter()
            .filter(|d| d.key.item == key)
            .map(|d| d.count)
            .sum()
    }
}
