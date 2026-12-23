//! 地面掉落扩展测试共用夹具。
#![allow(missing_docs)]

use mw_actions::base::{commit, run_base, BaseHosts, BaseStages, BaseViews};
use mw_actions::{Action, Outcome, Request};
use mw_items::ItemRegistry;
use mw_mod_containers::Containers;
use mw_mod_drops::{DropsRead, DropsSystem};
use mw_mod_player::{PlayerCore, PlayersState, Pose};
use mw_mod_terrain::{BlockPos, BreakSpec, TerrainRead, TerrainState, TerrainWrite};
use mw_runtime::action::Reject;
use mw_world::{BlockId, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const ME: u64 = 1;
pub const TARGET: [i32; 3] = [0, 65, 2];

pub const ITEMS: &str = r#"{"items":[
 {"key":"dirt","name":"泥土","category":"block","max_stack":64},
 {"key":"cobble","name":"圆石","category":"block","max_stack":64},
 {"key":"slab","name":"半砖","category":"block","max_stack":64},
 {"key":"fiber","name":"纤维","category":"material","max_stack":64},
 {"key":"seed_wheat","name":"麦种","category":"material","max_stack":64},
 {"key":"relic","name":"遗物","category":"material","max_stack":1},
 {"key":"pick","name":"镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":4}}
]}"#;

pub struct CustomTerrain {
    pub blocks: BTreeMap<BlockPos, BlockId>,
    specs: BTreeMap<BlockId, BreakSpec>,
    state: TerrainState,
}

impl TerrainRead for CustomTerrain {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.blocks.get(&pos).copied().unwrap_or(AIR))
    }
    fn chunk_rev(&self, chunk: [i32; 3]) -> Option<u64> {
        Some(self.state.rev(chunk))
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.specs.get(&block).cloned()
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.blocks.get(&pos).is_some_and(|b| *b != AIR)
    }
    fn block_id(&self, _name: &str) -> Option<BlockId> {
        None
    }
}

impl TerrainWrite for CustomTerrain {
    fn set(&mut self, pos: BlockPos, block: BlockId) {
        if block == AIR {
            self.blocks.remove(&pos);
        } else {
            self.blocks.insert(pos, block);
        }
    }
}

pub struct Rig {
    reg: Arc<ItemRegistry>,
    pub players: PlayersState,
    pub terrain: CustomTerrain,
    chests: Containers,
    pub drops: DropsSystem,
    seq: u64,
}

impl Rig {
    pub fn new(spec: BreakSpec, target: [i32; 3], held: Option<&str>) -> Self {
        let reg = Arc::new(ItemRegistry::from_json(ITEMS).unwrap());
        let mut players = PlayersState::new(reg.clone());
        let pos = [
            target[0] as f64 + 0.5,
            target[1] as f64 - 1.0,
            target[2] as f64 - 1.5,
        ];
        let mut core = PlayerCore::new(Pose {
            pos,
            yaw: 0.0,
            pitch: 0.0,
        });
        if let Some(key) = held {
            core.survival
                .inv
                .set(0, Some(mw_items::ItemStack::new(reg.id(key).unwrap(), 1)));
        }
        players.insert(ME, core, 0);
        let blocks = BTreeMap::from([(target, BlockId(1))]);
        let specs = BTreeMap::from([(BlockId(1), spec)]);
        Self {
            drops: DropsSystem::empty().with_items(reg.clone()),
            chests: Containers::new(reg.clone()),
            reg,
            players,
            terrain: CustomTerrain {
                blocks,
                specs,
                state: TerrainState::default(),
            },
            seq: 0,
        }
    }

    pub fn break_at(&mut self, target: [i32; 3]) -> Result<Outcome<BaseStages>, Reject> {
        self.seq += 1;
        let req = Request {
            player: ME,
            op: self.seq,
            now_ms: 1000,
            seq: self.seq,
            action: Action::Break {
                pos: target,
                face: 2,
            },
            expect: Vec::new(),
        };
        let views = BaseViews {
            player: &self.players,
            terrain: &self.terrain,
            containers: &self.chests,
            drops: &self.drops,
            gate: &mw_runtime::action::OpenGate,
        };
        let out = run_base(&views, &req)?;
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

    pub fn piles(&self) -> Vec<(String, u32, [f32; 3], u32)> {
        let mut out: Vec<_> = self
            .drops
            .near([0.0; 3], 1.0e6)
            .into_iter()
            .map(|d| (d.key.item, d.count, d.pos, d.delay_ms))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }

    pub fn inv_count(&self, key: &str) -> u32 {
        self.players
            .core(ME)
            .unwrap()
            .active()
            .inv
            .slots()
            .iter()
            .flatten()
            .filter(|s| self.reg.get(s.item).key == key)
            .map(|s| s.count)
            .sum()
    }
}
