//! 本机玩家的体征与饮食域状态，以及宿主对它们的直接域操作（重生、回复、创造标记）。

use crate::actions::LOCAL_PLAYER;
use mw_diet::Intensity;
use mw_items::ItemRegistry;
use mw_mod_diet::{
    DietDomain, DietRead, DietStage, Diets, FoodInfo, Intent as DietIntent, Op as DietOp,
    PlayerDiet,
};
use mw_mod_drops::DropsSystem;
use mw_mod_environment::EnvironmentState;
use mw_mod_vitals::{
    Intent as VitalsIntent, Op as VitalsOp, Outcome as VitalsOutcome, VitalsDomain, VitalsRec,
    VitalsStage, VitalsState,
};
use mw_runtime::action::{Domain, Reject};
use mw_vitals::{Vitals, VitalsConfig};
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS};

/// 体征与饮食的唯一写者。`vitals` 与 `diet` 只经 `run_life`、各域 `commit` 或下面的
/// 读档入口改写。
pub(crate) struct LifeDomains {
    pub vitals: VitalsState,
    pub diet: Diets,
    /// 不碰掉落与环境的操作用的空占位。
    pub(super) drops: DropsSystem,
    pub(super) env_stub: EnvironmentState,
    /// 本机生命类操作的序号，回放对照用。
    pub(super) op: u64,
}

impl LifeDomains {
    pub fn new() -> Self {
        let cfg = VitalsConfig::default();
        let mut vitals = VitalsState::new(cfg.clone());
        vitals.insert(LOCAL_PLAYER, VitalsRec::fresh(&cfg), 0);
        let mut diet = Diets::new();
        diet.insert(LOCAL_PLAYER, PlayerDiet::fresh());
        let day = Environment::new(DEFAULT_DAY_MS).expect("默认昼夜长度有效");
        Self {
            vitals,
            diet,
            drops: DropsSystem::default(),
            env_stub: EnvironmentState::new(day, WeatherRegistry::new(), 0),
            op: 0,
        }
    }

    /// 本机玩家的体征记录。
    pub fn rec(&self) -> VitalsRec {
        self.vitals.rec(LOCAL_PLAYER).copied().unwrap_or_default()
    }

    /// 本机玩家的饮食状态。
    pub fn player_diet(&self) -> &PlayerDiet {
        self.diet.get(LOCAL_PLAYER).expect("本机玩家饮食常在")
    }

    /// 登记物品表里所有食物，供饮食域认出能吃的东西。
    pub fn register_foods(&mut self, items: &ItemRegistry) {
        for id in items.ids() {
            let def = items.get(id);
            if let Some(food) = &def.food {
                let info = FoodInfo {
                    satiety: food.satiety,
                    saturation: food.saturation,
                    eat_ms: food.eat_ms,
                    always_edible: food.always_edible,
                    groups: food.groups.clone(),
                };
                self.diet.set_food(def.key.clone(), info);
            }
        }
    }

    /// 创造模式免伤，以及不消耗饮食（没有背包的帧也算）。只在变化时提交。
    pub fn sync_mode(&mut self, invulnerable: bool, diet_exempt: bool, now_ms: u64) {
        if self.rec().creative() != invulnerable {
            let _ = self.vitals_op(VitalsOp::SetCreative(invulnerable), now_ms);
        }
        self.diet.set_creative(LOCAL_PLAYER, diet_exempt);
    }

    /// 在体征域上走一遍“核对、叠加、提交”，供 `run_life` 没有覆盖的操作使用。
    pub fn vitals_op(&mut self, op: VitalsOp, now_ms: u64) -> Result<VitalsOutcome, Reject> {
        let intent = VitalsIntent {
            player: LOCAL_PLAYER,
            expect_rev: None,
            op,
        };
        let checked = VitalsDomain::check(&self.vitals, &intent)?;
        let mut stage = VitalsStage::default();
        VitalsDomain::apply(&self.vitals, &mut stage, &checked.plan)?;
        mw_mod_vitals::commit(&mut self.vitals, stage, now_ms);
        Ok(checked.plan.outcome)
    }

    /// 同上，饮食域。
    pub fn diet_op(&mut self, op: DietOp, now_ms: u64) -> Result<(), Reject> {
        let intent = DietIntent {
            player: LOCAL_PLAYER,
            expect_rev: None,
            op,
        };
        let checked = DietDomain::check(&self.diet, &intent)?;
        let mut stage = DietStage::default();
        DietDomain::apply(&self.diet, &mut stage, &checked.plan)?;
        mw_mod_diet::commit(&mut self.diet, stage, now_ms);
        Ok(())
    }

    /// 提交前预演同一操作，取伤害明细与死亡来源。纯函数，结果与随后的提交一致。
    pub fn preview(&self, op: VitalsOp) -> VitalsOutcome {
        let intent = VitalsIntent {
            player: LOCAL_PLAYER,
            expect_rev: None,
            op,
        };
        VitalsDomain::check(&self.vitals, &intent)
            .map(|c| c.plan.outcome)
            .unwrap_or_default()
    }

    /// 体征存档文本，与旧 `vitals.txt` 正文一致：`生命 氧气毫秒`。
    pub fn vitals_text(&self) -> String {
        let rec = self.rec();
        format!("{} {}", rec.health(), rec.air_ms())
    }

    /// 读回 [`Self::vitals_text`]。读不懂或生命为 0 时保持原状，免得读档就是一具尸体。
    pub fn restore_vitals(&mut self, text: &str, now_ms: u64) {
        let rec = self.rec();
        let mut v = Vitals::from_snapshot(self.vitals.config().clone(), &rec.snap);
        v.restore(text);
        let mut snap = v.snapshot();
        snap.dead = snap.health == 0;
        if snap != rec.snap {
            self.vitals
                .insert(LOCAL_PLAYER, VitalsRec { snap, ..rec }, now_ms);
        }
    }

    /// 读回饮食文本。损坏的文本不得部分覆盖本局数据，返回是否生效。
    pub fn restore_diet(&mut self, text: &str) -> bool {
        match PlayerDiet::from_text(text) {
            Some(diet) => {
                self.diet.insert(LOCAL_PLAYER, diet);
                true
            }
            None => false,
        }
    }

    /// 改饮食强度。整体替换玩家记录，同读档一样不走操作表。
    pub fn change_level(&mut self, to: Intensity, force: bool) -> bool {
        let mut diet = self.player_diet().clone();
        let ok = diet.change_level(to, force);
        if ok {
            self.diet.insert(LOCAL_PLAYER, diet);
        }
        ok
    }

    /// 玩家当前饮食限制，创造模式或没有背包时无限制。
    pub fn limits(&self) -> mw_mod_diet::Limits {
        self.diet
            .limits(LOCAL_PLAYER)
            .unwrap_or(mw_mod_diet::Limits::NONE)
    }
}
