//! 伤害来源。

/// 谁造成了这次伤害。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageSource {
    /// 摔落。
    Fall,
    /// 浸在熔岩里。
    Lava,
    /// 着火。
    Fire,
    /// 水下憋气耗尽。
    Drowning,
    /// 头部卡在方块里。
    Suffocation,
    /// 掉出世界底部。
    Void,
    /// 爆炸。
    Explosion,
    /// 生物攻击，参数是 `mw-combat` 里生物种类的编号。
    Mob(u32),
    /// 防御炮台等设备。
    Turret,
    /// `/kill` 一类的命令，无视创造模式和无敌时间。
    Command,
    /// 饱食归零引发的饥饿扣血，受 `starve_floor` 保护。
    Starvation,
    /// 其他。
    Other,
}

impl DamageSource {
    /// 环境造成的伤害。
    pub fn is_environmental(self) -> bool {
        matches!(
            self,
            Self::Fall | Self::Lava | Self::Fire | Self::Drowning | Self::Suffocation | Self::Void
        )
    }

    /// 能无视创造模式的免伤和受伤后的无敌时间。
    pub fn bypasses_protection(self) -> bool {
        self == Self::Command
    }

    /// 穿透护甲（不减伤，也不损耗护甲耐久）。
    pub fn bypasses_armor(self) -> bool {
        matches!(
            self,
            Self::Fall
                | Self::Drowning
                | Self::Suffocation
                | Self::Void
                | Self::Command
                | Self::Starvation
        )
    }

    /// 网络与存档用的编号。生物攻击不带种类。
    pub fn code(self) -> u8 {
        match self {
            Self::Other => 0,
            Self::Fall => 1,
            Self::Lava => 2,
            Self::Fire => 3,
            Self::Drowning => 4,
            Self::Suffocation => 5,
            Self::Void => 6,
            Self::Explosion => 7,
            Self::Mob(_) => 8,
            Self::Turret => 9,
            Self::Command => 10,
            Self::Starvation => 11,
        }
    }

    /// [`Self::code`] 的逆；未知编号为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Other,
            1 => Self::Fall,
            2 => Self::Lava,
            3 => Self::Fire,
            4 => Self::Drowning,
            5 => Self::Suffocation,
            6 => Self::Void,
            7 => Self::Explosion,
            8 => Self::Mob(0),
            9 => Self::Turret,
            10 => Self::Command,
            11 => Self::Starvation,
            _ => return None,
        })
    }

    /// 死亡提示里的说法。
    pub fn cause(self) -> &'static str {
        match self {
            Self::Fall => "摔死了",
            Self::Lava => "被熔岩烧死了",
            Self::Fire => "被烧死了",
            Self::Drowning => "淹死了",
            Self::Suffocation => "窒息而死",
            Self::Void => "掉出了世界",
            Self::Explosion => "被炸死了",
            Self::Mob(_) => "被生物杀死了",
            Self::Turret => "被炮台击倒了",
            Self::Command => "被命令终结了",
            Self::Starvation => "饿死了",
            Self::Other => "死了",
        }
    }
}
