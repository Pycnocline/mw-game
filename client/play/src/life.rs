//! 生存里的生命：把 `mw-vitals` 接到世界上。
//!
//! 每帧按玩家周围的方块判断环境（熔岩、水、窒息、虚空），把落地的下落距离交给
//! 生命状态，死亡时把背包收进遗物箱。纯规则在 `mw-vitals`，这里只管“世界里发生了什么”。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use glam::Vec3;
use mw_items::{Inventory, ItemStack};
use mw_logistics::Stack;
use mw_player::{FrameInput, StepReport};
use mw_vitals::{DamageSource, Hit, Surroundings, Vitals, VitalsConfig};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 低于这个高度算掉出世界。基岩在 y≤0，留出余量。
const VOID_Y: f32 = -32.0;
/// 遗物箱用的箱子方块。
const RELIC_CHEST: &str = "base:chest_iron";

/// 一次死亡。
#[derive(Clone, Debug, PartialEq)]
pub struct Death {
    pub at: Vec3,
    pub source: DamageSource,
    /// 遗物箱所在格；没放成（比如区块没加载）时为空，物品仍在背包里。
    pub relic: Option<BlockPos>,
}

/// 给界面画血条、氧气条用的快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VitalsView {
    pub health: u32,
    pub max_health: u32,
    pub air_ms: u32,
    pub max_air_ms: u32,
    pub burning: bool,
    pub dead: bool,
}

pub(crate) struct Life {
    pub vitals: Vitals,
    /// 玩家自己设的重生点；没有就回出生点。
    pub respawn: Option<Vec3>,
    carry_ms: f32,
    pub hunger: crate::hunger::HungerHost,
    /// 帧外（命令、战斗）致死，等下一帧处理遗物。
    pending: Option<DamageSource>,
}

impl Life {
    pub fn new() -> Self {
        Self {
            vitals: Vitals::new(VitalsConfig::default()),
            respawn: None,
            carry_ms: 0.0,
            hunger: crate::hunger::HungerHost::new(),
            pending: None,
        }
    }
}

impl VoxelGame {
    /// 生命值快照。
    pub fn vitals_view(&self) -> VitalsView {
        let v = &self.life.vitals;
        VitalsView {
            health: v.health(),
            max_health: v.max_health(),
            air_ms: v.air_ms(),
            max_air_ms: v.config().max_air_ms,
            burning: v.burning(),
            dead: v.is_dead(),
        }
    }

    /// 伤害的统一入口：熔岩、战斗、命令都走这里。创造模式下只有 `Command` 生效。
    /// 本次致死时，死亡处理在下一帧推进时完成。
    pub fn apply_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        let hit = self.life.vitals.apply_damage(source, amount)?;
        if hit.died {
            self.life.pending = Some(hit.source);
        }
        Some(hit)
    }

    pub fn heal(&mut self, n: u32) -> u32 {
        self.life.vitals.heal(n)
    }

    /// 设重生点（脚底位置）。`None` 恢复为出生点。
    pub fn set_respawn(&mut self, at: Option<Vec3>) {
        self.life.respawn = at;
    }

    /// 玩家自己设的重生点，没设为 `None`（存档用）。
    pub fn respawn_override(&self) -> Option<Vec3> {
        self.life.respawn
    }

    pub fn respawn_point(&self) -> Vec3 {
        self.life.respawn.unwrap_or(self.admin.spawn)
    }

    /// 玩家点“重生”：满血回到重生点。没死时什么也不做，返回 `false`。
    pub fn respawn(&mut self) -> bool {
        if !self.life.vitals.is_dead() {
            return false;
        }
        self.life.vitals.respawn();
        self.life.pending = None;
        let at = self.respawn_point();
        self.teleport(at);
        true
    }

    /// 生命状态存成文本，交给调用方写进存档目录。
    pub fn vitals_text(&self) -> String {
        self.life.vitals.to_text()
    }

    pub fn restore_vitals(&mut self, text: &str) {
        self.life.vitals.restore(text);
    }

    /// 死着时的输入全部作废，只保留视角转动。
    pub(crate) fn gate_input(&self, input: FrameInput) -> FrameInput {
        if !self.life.vitals.is_dead() {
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
        dt: f32,
    ) -> Option<Death> {
        let creative = survival.as_ref().is_some_and(|s| s.mode == Mode::Creative);
        self.life.vitals.set_invulnerable(creative);
        let mut died = self.life.pending.take();
        if let Some(l) = report.landed {
            died = died.or(self
                .life
                .vitals
                .land(l.fall)
                .filter(|h| h.died)
                .map(|h| h.source));
        }
        self.life.carry_ms += dt * 1000.0;
        let ms = self.life.carry_ms as u32;
        self.life.carry_ms -= ms as f32;
        let env = self.surroundings();
        for hit in self.life.vitals.tick(&env, ms) {
            died = died.or(hit.died.then_some(hit.source));
        }
        died.map(|source| self.on_death(source, survival))
    }

    fn surroundings(&self) -> Surroundings {
        let b = &self.player.body;
        let world = self.streamer.world();
        let kind = |p: Vec3| {
            let at = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
            let def = world.block(at).and_then(|id| self.registry.def(id));
            (
                def.is_some_and(|d| d.liquid && d.name.contains("lava")),
                def.is_some_and(|d| d.liquid && !d.name.contains("lava")),
                def.is_some_and(|d| d.solid && d.opaque),
            )
        };
        let (lava, water, _) = kind(b.pos + Vec3::Y * 0.4);
        let (_, head_water, head_solid) = kind(b.pos + Vec3::Y * b.eye_height);
        Surroundings {
            in_lava: lava,
            in_water: water,
            head_in_water: head_water,
            head_in_solid: head_solid,
            below_void: b.pos.y < VOID_Y,
            regen: self.life.hunger.regen_ok(),
        }
    }

    fn on_death(&mut self, source: DamageSource, survival: Option<&mut Survival<'_>>) -> Death {
        let at = self.player.body.pos;
        let relic = survival
            .filter(|s| s.mode == Mode::Survival)
            .and_then(|s| self.make_relic(s, at));
        Death { at, source, relic }
    }

    /// 在死亡处放遗物箱并把背包收进去。放不下的留在背包里，一件不丢。
    fn make_relic(&mut self, s: &mut Survival<'_>, at: Vec3) -> Option<BlockPos> {
        self.simulation.revision(mw_mod_logistics::LOGISTICS_ID)?;
        let id = self.registry.lookup(RELIC_CHEST)?;
        let base = if at.y < 1.0 { self.admin.spawn } else { at };
        let home = BlockPos::new(
            base.x.floor() as i32,
            base.y.floor() as i32,
            base.z.floor() as i32,
        );
        let mut first = None;
        // 不放在玩家自己占的两格里：邻格优先，免得把身体顶出去。
        let mut spots = (0..27)
            .map(|i| [i % 3 - 1, i / 9, (i / 3) % 3 - 1])
            .filter(|d| !(d[0] == 0 && d[2] == 0 && d[1] < 2))
            .map(|d| home.offset(d));
        while has_loot(s) {
            let Some(spot) = spots.find(|&p| self.block(p) == Some(mw_world::AIR)) else {
                break;
            };
            self.set_block(spot, id);
            let Some(chest) = self
                .simulation
                .edit(mw_mod_logistics::LOGISTICS_ID)
                .and_then(|p| p.containers.chest_at(self.streamer.world(), spot))
            else {
                break;
            };
            let mut chest = chest.write().unwrap_or_else(|e| e.into_inner());
            let mut slot = 0;
            for inv in [
                &mut s.inv.inv,
                &mut s.inv.upgrades,
                &mut s.inv.back,
                &mut s.inv.pack,
            ] {
                slot = fill(&mut chest, slot, inv);
            }
            first = first.or(Some(spot));
        }
        first
    }
}

fn has_loot(s: &Survival<'_>) -> bool {
    [&s.inv.inv, &s.inv.upgrades, &s.inv.back, &s.inv.pack]
        .iter()
        .any(|i| i.slots().iter().flatten().any(|st| st.data.is_none()))
}

/// 把 `inv` 里没有附加数据的堆依次搬进箱子，从 `slot` 起；返回下一个空位。
fn fill(chest: &mut mw_logistics::store::Chest, mut slot: usize, inv: &mut Inventory) -> usize {
    for i in 0..inv.len() {
        let Some(st) = inv.get(i).filter(|st: &ItemStack| st.data.is_none()) else {
            continue;
        };
        while slot < chest.slots().len() && chest.slots()[slot].is_some() {
            slot += 1;
        }
        if slot >= chest.slots().len() {
            return slot;
        }
        let rest = chest.set_slot(
            slot,
            Some(Stack {
                item: st.item.0,
                count: st.count,
            }),
        );
        inv.set(i, rest.map(|r| ItemStack::new(st.item, r.count)));
    }
    slot
}
