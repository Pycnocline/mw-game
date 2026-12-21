//! 动力服的动作：挖掘、推进、护盾、急救、状态面板。

use super::{
    PowerCell, DRILL_T2_COST_PER_DIG, HOVER_LOCK_PER_S, MEDKIT_COOLDOWN_MS, SHIELD_COST_PER_DAMAGE,
    THRUSTER_ASCEND_PER_S, THRUSTER_GLIDE_PER_S, VIAL_CAP,
};

/// 动作失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuitError {
    /// 护盾胸甲没有连接护盾中继，需要明确提示而不是静默失效。
    NoShieldRelay,
}

/// 二级电钻挖一次：电量够则扣 50 并返回 `true`，不够不动。
pub fn dig(drill: &mut PowerCell) -> bool {
    drill.draw(DRILL_T2_COST_PER_DIG)
}

/// 电钻采集模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrillMode {
    /// 连挖范围内的方块都采。
    Area,
    /// 精准：只采一格，方块原样掉落。仅四级电钻可用。
    Precise,
}

impl DrillMode {
    /// 该级电钻能否用这个模式：精准只给四级。
    pub fn available(self, drill_tier: u8) -> bool {
        self != DrillMode::Precise || drill_tier >= 4
    }

    /// 一次实际采的格数：精准恒为 1，否则为连挖范围内的格数。
    pub fn blocks_taken(self, area_blocks: u32) -> u32 {
        match self {
            DrillMode::Precise => 1,
            DrillMode::Area => area_blocks,
        }
    }

    /// 是否保留方块原样掉落（精准模式）。
    pub fn drops_block_as_is(self) -> bool {
        self == DrillMode::Precise
    }
}

/// 推进背带的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrusterMode {
    /// 上升，每秒 100。
    Ascend,
    /// 悬停，每秒 100。
    Hover,
    /// 悬停开关开启后的定高，每秒为上升的一半。
    HoverLock,
    /// 滑翔，每秒 20。
    Glide,
}

impl ThrusterMode {
    /// 每秒耗电。
    pub fn cost_per_s(self) -> u32 {
        match self {
            ThrusterMode::Ascend | ThrusterMode::Hover => THRUSTER_ASCEND_PER_S,
            ThrusterMode::HoverLock => HOVER_LOCK_PER_S,
            ThrusterMode::Glide => THRUSTER_GLIDE_PER_S,
        }
    }
}

/// 推进若干秒的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrust {
    /// 实际有电推进的秒数。
    pub powered_secs: u32,
    /// 实际耗电。
    pub used: u32,
    /// 中途电量耗尽：之后走电量耗尽缓降规则，规则不变。
    pub depleted: bool,
}

/// 推进 `secs` 秒，逐秒扣电，不够整秒的电量不扣。
pub fn thrust(cell: &mut PowerCell, mode: ThrusterMode, secs: u32) -> Thrust {
    let rate = mode.cost_per_s();
    let powered = secs.min(cell.charge / rate);
    cell.charge -= powered * rate;
    Thrust {
        powered_secs: powered,
        used: powered * rate,
        depleted: powered < secs,
    }
}

/// 护盾吸收的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Absorb {
    /// 挡下的伤害。
    pub blocked: u32,
    /// 没挡住、仍落到身上的伤害。
    pub passed: u32,
}

/// 护盾挡伤害：每挡 1 点耗 200，电量不够的部分落到身上；没连中继返回明确的错误。
pub fn shield_absorb(
    cell: &mut PowerCell,
    relay_connected: bool,
    damage: u32,
) -> Result<Absorb, SuitError> {
    if !relay_connected {
        return Err(SuitError::NoShieldRelay);
    }
    let blocked = damage.min(cell.charge / SHIELD_COST_PER_DAMAGE);
    cell.charge -= blocked * SHIELD_COST_PER_DAMAGE;
    Ok(Absorb {
        blocked,
        passed: damage - blocked,
    })
}

/// 急救注射器失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MedkitError {
    /// 冷却中，还差多少毫秒。
    Cooldown(u64),
    /// 没有急救药剂。
    NoVial,
    /// 电量不够。
    NoPower,
}

/// 急救注射器的冷却记账。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Medkit {
    ready_at_ms: u64,
}

impl Medkit {
    /// 冷却结束的游戏毫秒（存档用）。
    pub fn ready_at_ms(&self) -> u64 {
        self.ready_at_ms
    }

    /// 由存档里的冷却结束毫秒恢复。
    pub fn from_ready_at_ms(ready_at_ms: u64) -> Self {
        Self { ready_at_ms }
    }

    /// 使用一次：耗 `power_cost` 电与 1 支药剂，冷却 5 分钟；任一条件不满足则什么都不扣。
    /// 回血量与耗电登记册没有给出，回血由调用方处理，耗电以参数传入。
    pub fn use_once(
        &mut self,
        now_ms: u64,
        cell: &mut PowerCell,
        vials: &mut u32,
        power_cost: u32,
    ) -> Result<(), MedkitError> {
        if now_ms < self.ready_at_ms {
            return Err(MedkitError::Cooldown(self.ready_at_ms - now_ms));
        }
        if *vials == 0 {
            return Err(MedkitError::NoVial);
        }
        if !cell.draw(power_cost) {
            return Err(MedkitError::NoPower);
        }
        *vials -= 1;
        self.ready_at_ms = now_ms + MEDKIT_COOLDOWN_MS;
        Ok(())
    }
}

/// 背包里放入药剂：最多带 3 支，返回 `(放入后的数量, 放不下的数量)`。
pub fn add_vials(have: u32, add: u32) -> (u32, u32) {
    let total = (have + add).min(VIAL_CAP);
    (total, have + add - total)
}

/// 状态面板里一个部件的一行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartStatus {
    /// 部件名。
    pub name: String,
    /// 开关。
    pub enabled: bool,
    /// 电量。
    pub cell: PowerCell,
    /// 是否是护盾胸甲。
    pub is_shield: bool,
}

/// 状态面板文本：每个部件一行（开关、剩余电量）；护盾胸甲没连中继时多一行明确提示。
pub fn status_lines(parts: &[PartStatus], relay_connected: bool) -> Vec<String> {
    let mut out = Vec::new();
    for p in parts {
        let sw = if p.enabled { "开" } else { "关" };
        out.push(format!(
            "{}：{}，电量 {}/{}",
            p.name, sw, p.cell.charge, p.cell.capacity
        ));
        if p.is_shield {
            out.push(if relay_connected {
                "护盾中继：已连接".to_owned()
            } else {
                "护盾中继：未连接，护盾不会生效".to_owned()
            });
        }
    }
    out
}
