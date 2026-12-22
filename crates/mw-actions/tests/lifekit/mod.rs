//! 生命与世界类接线测试的共用夹具：真实的七个域加内存假地形。
#![allow(dead_code, missing_docs)]

pub mod terrain;

use mw_actions::base::{BaseHosts, BaseViews};
use mw_actions::life::{commit_life, run_life, LifeAction, LifeHosts, LifeRequest, LifeViews};
use mw_actions::Outcome;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_diet::{DietRead, Diets, FoodInfo, Intensity, PlayerDiet};
use mw_mod_drops::DropsSystem;
use mw_mod_environment::EnvironmentState;
use mw_mod_player::{Mode, PlayerCore, PlayersState, Pose};
use mw_mod_vitals::{VitalsRec, VitalsState};
use mw_runtime::action::Reject;
use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry};
use std::sync::Arc;
use terrain::Terrain;

const ITEMS: &str = r#"{"items":[
 {"key":"stone","name":"石头","category":"block","max_stack":64},
 {"key":"bread","name":"面包","category":"other","max_stack":16},
 {"key":"axe","name":"斧","category":"tool","max_stack":1,
  "tool":{"kind":"axe","tier":1,"speed_pct":150,"max_durability":3}}
]}"#;

pub const ME: u64 = 1;
pub const OTHER: u64 = 2;
pub const FEET: [f64; 3] = [0.5, 64.0, 0.5];
/// 正前方两格、与眼同高的格子，门、床都放这里。
pub const AHEAD: [i32; 3] = [0, 65, 2];
pub const DAY_MS: u64 = 1_200_000;

pub struct World {
    pub reg: Arc<ItemRegistry>,
    pub players: PlayersState,
    pub terrain: Terrain,
    pub chests: mw_mod_containers::Containers,
    pub drops: DropsSystem,
    pub vitals: VitalsState,
    pub diet: Diets,
    pub env: EnvironmentState,
    seq: u64,
}

impl World {
    pub fn new() -> Self {
        let reg = Arc::new(ItemRegistry::from_json(ITEMS).unwrap());
        let mut env = Environment::new(DAY_MS).unwrap();
        env.set_time_of_day(TimeOfDay::Day.phase_ms(DAY_MS));
        let mut diet = Diets::new();
        diet.set_food(
            "bread",
            FoodInfo {
                satiety: 4,
                groups: Vec::new(),
            },
        );
        let mut w = Self {
            players: PlayersState::new(reg.clone()),
            terrain: Terrain::default(),
            chests: mw_mod_containers::Containers::new(reg.clone()),
            drops: DropsSystem::empty().with_items(reg.clone()),
            vitals: VitalsState::new(Default::default()),
            diet,
            env: EnvironmentState::new(env, WeatherRegistry::new(), 7),
            reg,
            seq: 0,
        };
        w.join(ME, &[]);
        w
    }

    pub fn stack(&self, item: &str, n: u32) -> ItemStack {
        ItemStack::new(self.reg.id(item).unwrap(), n)
    }

    /// 玩家入场，快捷栏从第 0 格起依次放入给定物品；饮食已饿过，能进食。
    pub fn join(&mut self, id: u64, held: &[(&str, u32)]) {
        let mut core = PlayerCore::new(Pose {
            pos: FEET,
            yaw: 0.0,
            pitch: 0.0,
        });
        for (i, (item, n)) in held.iter().enumerate() {
            core.survival.inv.set(i, Some(self.stack(item, *n)));
        }
        self.players.insert(id, core, 0);
        self.vitals
            .insert(id, VitalsRec::fresh(&Default::default()), 0);
        let mut diet = PlayerDiet::new(Intensity::Standard);
        diet.advance(10 * 60_000);
        self.diet.insert(id, diet);
    }

    pub fn set_mode(&mut self, id: u64, mode: Mode) {
        let mut core = self.players.core(id).unwrap().clone();
        core.mode = mode;
        self.players.insert(id, core, 0);
    }

    /// 把主背包从第 `from` 格起全部放同一种物品，每格 `n` 件。
    pub fn fill(&mut self, id: u64, from: usize, item: &str, n: u32) {
        let mut core = self.players.core(id).unwrap().clone();
        for i in from..core.survival.inv.len() {
            core.survival.inv.set(i, Some(self.stack(item, n)));
        }
        self.players.insert(id, core, 0);
    }

    pub fn put_block(&mut self, pos: [i32; 3], block: mw_world::BlockId) {
        self.terrain.blocks.insert(pos, block);
    }

    pub fn views(&self) -> LifeViews<'_> {
        LifeViews {
            base: BaseViews {
                player: &self.players,
                terrain: &self.terrain,
                containers: &self.chests,
                drops: &self.drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &self.vitals,
            diet: &self.diet,
            env: &self.env,
        }
    }

    pub fn request(&mut self, player: u64, action: LifeAction) -> LifeRequest {
        self.seq += 1;
        LifeRequest {
            player,
            op: self.seq,
            now_ms: 1000 + self.seq,
            seq: self.seq,
            action,
            expect: Vec::new(),
        }
    }

    pub fn check(
        &self,
        req: &LifeRequest,
    ) -> Result<Outcome<mw_actions::life::LifeStages>, Reject> {
        run_life(&self.views(), req)
    }

    /// 核对通过则按操作表顺序提交。
    pub fn exec(
        &mut self,
        req: &LifeRequest,
    ) -> Result<Outcome<mw_actions::life::LifeStages>, Reject> {
        let out = self.check(req)?;
        let mut state = std::mem::take(&mut self.terrain.state);
        let mut hosts = LifeHosts {
            base: BaseHosts {
                players: &mut self.players,
                terrain_store: &mut self.terrain,
                terrain: &mut state,
                containers: &mut self.chests,
                drops: &mut self.drops,
            },
            vitals: &mut self.vitals,
            diet: &mut self.diet,
            env: &mut self.env,
        };
        commit_life(
            out.stages.clone(),
            req.action.kind(),
            &mut hosts,
            req.now_ms,
        );
        self.terrain.state = state;
        Ok(out)
    }

    /// 某物品在全体玩家背包与全部容器里的总数。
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

    /// 全部可观察状态的摘要，拒绝或空操作后必须不变。
    pub fn digest(&self) -> String {
        format!(
            "{:?}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}",
            self.terrain.blocks,
            self.total("stone") + self.total("axe") + self.total("bread"),
            self.players.rev(ME),
            self.vitals.rev(ME),
            self.diet.rev(ME),
            self.env.env().to_bytes(),
            self.env.rev(),
            self.players.core(ME).map(|c| c.respawn),
            self.chests.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
        )
    }

    /// 让玩家死一次，返回死亡序号。
    pub fn kill(&mut self, id: u64) -> u64 {
        let act = LifeAction::Damage {
            amount: 1000,
            cause: mw_mod_vitals::DamageSource::Command,
        };
        let req = self.request(id, act);
        let out = self.exec(&req).unwrap();
        assert_eq!(out.output[1], 1, "应当死亡");
        u64::from_le_bytes(out.output[2..10].try_into().unwrap())
    }
}
