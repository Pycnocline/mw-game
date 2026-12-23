//! 生存里的生命：把体征域接到世界上。
//!
//! 每帧按玩家周围的方块判断环境（熔岩、水、窒息、虚空），把落地的下落距离作为伤害、
//! 把时间推进交给 `run_life`，死亡时经 `run_life` 的 `Die` 把背包收进遗物箱。
//! 体征与饮食只由 [`crate::life_run::LifeDomains`] 里的域状态持有。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use glam::DVec3;
use mw_player::{FrameInput, StepReport};
use mw_vitals::{fall_damage, DamageSource, Hit, Surroundings};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 低于这个高度算掉出世界。基岩在 y≤0，留出余量。
pub(crate) const VOID_Y: f32 = -32.0;

/// 床铺绑定和读档校验共用同一个脚底位置。
pub(crate) fn bed_feet(pos: BlockPos) -> DVec3 {
    DVec3::new(
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 1.0,
        f64::from(pos.z) + 0.5,
    )
}

/// 一次死亡。
#[derive(Clone, Debug, PartialEq)]
pub struct Death {
    pub at: DVec3,
    pub source: DamageSource,
    /// 遗物箱所在格；没放成（比如区块没加载）时为空，物品仍在背包里。
    pub relic: Option<BlockPos>,
}

/// 给界面画血条、氧气条与护甲条用的快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VitalsView {
    pub health: u32,
    pub max_health: u32,
    pub air_ms: u32,
    pub max_air_ms: u32,
    pub burning: bool,
    pub dead: bool,
    /// 当前总护甲值。
    pub armor: u32,
    /// 当前总护甲韧性。
    pub armor_toughness: u32,
    /// 当前总击退抗性（千分比，0..=1000）。
    pub knockback_resistance_permille: u16,
}

pub(crate) struct Life {
    /// 体征与饮食域状态，本机玩家的唯一写者。
    pub dom: crate::life_run::LifeDomains,
    /// 玩家自己设的重生点；没有就回出生点。
    pub respawn: Option<DVec3>,
    /// 绑定的床铺方块坐标；重生时校验是否仍为 `base:bed`。
    pub respawn_bed: Option<BlockPos>,
    /// 个人重生点所在维度；旧存档没有记录，恒为主维度。
    pub respawn_dim: mw_worldgen::dimension::DimensionId,
    /// 重生等帧外操作产生的提示，下一帧并入 `FrameOutput.notices`。
    pub pending_notices: Vec<String>,
    /// 刚复活、还没通知玩法包。
    pub(crate) revived: bool,
    pub hunger: crate::hunger::HungerHost,
    /// 本帧动作（破坏方块、近战攻击）累计、待下次 `tick_life` 一并结算的活动量。
    pub(crate) pending_activity: mw_mod_diet::Activity,
    /// 帧外（命令、战斗）致死，等下一帧处理遗物。
    pub(crate) pending: Option<DamageSource>,
    /// 当前装备/仪式加成后的憋气上限（毫秒）。
    pub(crate) max_air_ms: u32,
    /// 当前穿戴护甲汇总属性。
    pub(crate) armor: mw_items::ArmorStats,
    /// 待结算的护甲耐久损耗（原始命中伤害点数）。
    pub(crate) pending_armor_wear: Vec<u32>,
    /// 戴着谐盾护符时的护盾。
    #[cfg(feature = "factory")]
    pub(crate) shield: Option<mw_packs::ShieldCharm>,
    #[cfg(feature = "factory")]
    pub(crate) nourish: Option<mw_packs::NourishCharm>,
}

impl Life {
    pub fn new() -> Self {
        Self {
            dom: crate::life_run::LifeDomains::new(),
            respawn: None,
            respawn_bed: None,
            respawn_dim: mw_worldgen::dimension::DimensionId::main(),
            pending_notices: Vec::new(),
            revived: false,
            hunger: crate::hunger::HungerHost::new(),
            pending_activity: mw_mod_diet::Activity::default(),
            pending: None,
            max_air_ms: 15_000,
            armor: mw_items::ArmorStats::default(),
            pending_armor_wear: Vec::new(),
            #[cfg(feature = "factory")]
            shield: None,
            #[cfg(feature = "factory")]
            nourish: None,
        }
    }
}

impl VoxelGame {
    /// 生命值快照。
    pub fn vitals_view(&self) -> VitalsView {
        let rec = self.life.dom.rec();
        let cfg = self.life.dom.vitals.config();
        VitalsView {
            health: rec.health(),
            max_health: cfg.max_health,
            air_ms: rec.air_ms(),
            max_air_ms: self.life.max_air_ms.max(cfg.max_air_ms),
            burning: rec.snap.burning_ms > 0,
            dead: rec.is_dead() || self.remote_dead(),
            armor: self.life.armor.defense,
            armor_toughness: self.life.armor.toughness,
            knockback_resistance_permille: self.life.armor.knockback_resistance_permille,
        }
    }

    /// 伤害的统一入口：熔岩、战斗、命令都走这里。创造模式下只有 `Command` 生效。
    /// 本次致死时，死亡处理在下一帧推进时完成。
    pub fn apply_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        let hit = self.life_damage(source, amount)?;
        if hit.died {
            self.life.pending = Some(hit.source);
        }
        Some(hit)
    }

    pub fn heal(&mut self, n: u32) -> u32 {
        self.life_heal(n)
    }

    /// 生命状态存成文本，交给调用方写进存档目录。
    pub fn vitals_text(&self) -> String {
        self.life.dom.vitals_text()
    }

    pub fn restore_vitals(&mut self, text: &str) {
        let now = self.dim.simulation.now_ms();
        self.life.dom.restore_vitals(text, now);
    }

    /// 死着时的输入全部作废，只保留视角转动。
    pub(crate) fn gate_input(&self, input: FrameInput) -> FrameInput {
        if !self.life.dom.rec().is_dead() && !self.remote_dead() {
            return input;
        }
        FrameInput {
            mouse_delta: input.mouse_delta,
            ..FrameInput::default()
        }
    }

    /// 每帧推进生命。返回本帧新发生的死亡。
    pub(crate) fn tick_life(
        &mut self,
        report: &StepReport,
        survival: Option<&mut Survival<'_>>,
        ms: u32,
        mut activity: mw_mod_diet::Activity,
    ) -> Option<Death> {
        self.tick_lift(report);
        let creative = survival.as_ref().is_some_and(|s| s.mode == Mode::Creative);
        let now = self.dim.simulation.now_ms();
        self.life.dom.sync_mode(
            creative,
            survival.as_deref().is_none_or(|s| s.mode == Mode::Creative),
            now,
        );
        let pending = std::mem::take(&mut self.life.pending_activity);
        activity.merge(&pending);
        let mut died = self.life.pending.take();
        if let Some(l) = report.landed.filter(|l| !self.bounce_on_pad(l)) {
            if !self.player.body.can_fly {
                let amount = fall_damage(self.life.dom.vitals.config(), l.fall);
                let amount = crate::trinket_effects::fall_reduced(survival.as_deref(), amount);
                let hit = self.life_damage(DamageSource::Fall, amount);
                died = died.or(hit.filter(|h| h.died).map(|h| h.source));
            }
        }
        if !self.life.dom.rec().is_dead() {
            let env = self.surroundings();
            for hit in self.life_tick(env, ms, activity) {
                died = died.or(hit.died.then_some(hit.source));
            }
        }
        if let Some(source) = died {
            return Some(self.on_death(source, survival));
        }
        // 上一次放箱因脚下区块未加载而推迟：加载好后补办，每个死亡序号仍只办一次。
        let rec = self.life.dom.rec();
        if rec.is_dead() && !rec.relic_done {
            if let Some(s) = survival {
                let at = self.player.body.pos;
                self.life_die(s, at);
            }
        }
        None
    }

    fn surroundings(&self) -> Surroundings {
        let b = &self.player.body;
        let world = self.dim.streamer.world();
        let kind = |p: DVec3| {
            let at = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            let id = world.block(at);
            let class = id.and_then(|id| self.registry.fluid_class(id));
            let def = id.and_then(|id| self.registry.def(id));
            (
                class == Some(mw_world::FluidClass::Lava),
                class == Some(mw_world::FluidClass::Water),
                def.is_some_and(|d| d.solid && d.opaque),
            )
        };
        let (lava, water, _) = kind(b.pos + DVec3::Y * 0.4);
        let (_, head_water, head_solid) = kind(b.pos + DVec3::Y * f64::from(b.eye_height));
        Surroundings {
            in_lava: lava,
            in_water: water,
            head_in_water: head_water,
            head_in_solid: head_solid,
            below_void: b.pos.y < f64::from(VOID_Y),
            // 自然回复是否允许、是否快回与是否饥饿扣血由饮食域决定，`run_life` 会覆盖这里的值。
            regen: true,
            fast_regen: false,
            starving: false,
            max_air_ms: self.life.max_air_ms,
        }
    }

    fn on_death(&mut self, source: DamageSource, survival: Option<&mut Survival<'_>>) -> Death {
        let at = self.player.body.pos;
        let relic = survival.and_then(|s| self.life_die(s, at));
        Death { at, source, relic }
    }
}
