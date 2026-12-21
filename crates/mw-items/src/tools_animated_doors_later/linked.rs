//! 感应器、无线拉杆、隐现框、栅栏门、摆门与联锁气密门。

/// 玩家感应器：半径内有玩家（可限定队伍成员）时输出信号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerSensor {
    /// 感应半径（格）；说明列未给数值，由接线侧设定。
    pub radius: u32,
    /// 只认队伍成员。
    pub team_only: bool,
}

impl PlayerSensor {
    /// `players` 为各玩家与感应器的距离平方与是否队伍成员，距离平方不超过半径平方即在范围内。
    pub fn powered(&self, players: &[(u64, bool)]) -> bool {
        let r2 = u64::from(self.radius) * u64::from(self.radius);
        players
            .iter()
            .any(|&(d2, member)| d2 <= r2 && (!self.team_only || member))
    }
}

/// 无线拉杆：同一领地内配对的两根拉杆状态同步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WirelessPair {
    /// 领地编号，配对双方必须相同。
    pub claim: u32,
    state: bool,
}

impl WirelessPair {
    /// 同一领地内配对；领地不同返回 `None`。
    pub fn pair(claim_a: u32, claim_b: u32) -> Option<WirelessPair> {
        (claim_a == claim_b).then_some(WirelessPair {
            claim: claim_a,
            state: false,
        })
    }

    /// 任一端拨动，双方同步翻转。
    pub fn flip(&mut self) {
        self.state = !self.state;
    }

    /// 双方当前状态。
    pub fn state(&self) -> bool {
        self.state
    }
}

/// 隐现框：有信号时可穿过（透明态），信号撤去恢复实体。
pub fn phase_frame_passable(signal: bool) -> bool {
    signal
}

/// 钢制栅栏门：隔开但不挡视线，可上锁。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BarsDoor {
    /// 是否开着。
    pub open: bool,
    /// 是否上锁。
    pub locked: bool,
}

impl BarsDoor {
    /// 开合；上锁时无效，返回是否生效。
    pub fn toggle(&mut self) -> bool {
        if self.locked {
            return false;
        }
        self.open = !self.open;
        true
    }

    /// 栅栏始终不挡视线。
    pub fn blocks_sight(&self) -> bool {
        false
    }

    /// 关着时挡移动。
    pub fn blocks_movement(&self) -> bool {
        !self.open
    }
}

/// 摆门：推过即开，不接信号；这里只给出被推时的开合状态。
pub fn saloon_open(pushed: bool) -> bool {
    pushed
}

/// 一对联锁的气密门：一扇开着时另一扇锁住。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Airlock {
    open: [bool; 2],
}

impl Airlock {
    /// 尝试开第 `i` 扇（0 或 1）；另一扇开着则失败返回 false。
    pub fn open(&mut self, i: usize) -> bool {
        if i > 1 || self.open[1 - i] {
            return false;
        }
        self.open[i] = true;
        true
    }

    /// 关第 `i` 扇。
    pub fn close(&mut self, i: usize) {
        if i <= 1 {
            self.open[i] = false;
        }
    }

    /// 第 `i` 扇是否开着。
    pub fn is_open(&self, i: usize) -> bool {
        i <= 1 && self.open[i]
    }

    /// 第 `i` 扇是否被另一扇锁住。
    pub fn locked(&self, i: usize) -> bool {
        i <= 1 && self.open[1 - i]
    }
}
