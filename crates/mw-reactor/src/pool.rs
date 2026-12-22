//! 池式大堆芯：泡在水池里的一整盘燃料组件，只出蒸汽，不直接发电。
//!
//! 玩法上和小堆芯（[`crate::fission`]）分工不同：小堆芯靠摆格子，这里靠运行。组件成批装进去，
//! 功率由控制棒设定，升降都要时间；蒸汽没人要时热量攒在池水里，攒满就自动插棒停堆，
//! 池水凉下来再自己升回去，不爆炸、不损坏。
//!
//! 账目只用一种单位“份”：满功率时一件组件每毫秒放 [`FULL`] 份热，1 毫热 = [`PER_MHEAT`] 份。
//! 每一毫秒依次是：控制棒走一格、组件放热、热进池水、蒸汽取热。推进时把这些毫秒合并计算，
//! 所以一次推进多久都得到同样的结果。
#![warn(missing_docs)]

use crate::codec::{Dec, DecodeError, Enc};

/// 控制棒的满行程，也就是满功率时一件组件每毫秒放出的份数。每毫秒走一格，全程 100 秒。
pub const FULL: u64 = 100_000;
/// 一盘最多装的组件数。待平衡。
pub const SLOTS: u64 = 64;
/// 满功率时一件组件每秒放出的热。64 件共 16,000 热/秒，即 32,000 毫升/秒蒸汽。待平衡。
pub const HEAT_PER_S: u64 = 250;
/// 一件组件满功率能烧多少秒。待平衡。
pub const LIFE_S: u64 = 16_000;
/// 1 毫热等于多少份。
pub const PER_MHEAT: u64 = FULL / HEAT_PER_S;
/// 一件新组件总共能放的份数。
pub const ASSEMBLY: u64 = FULL * LIFE_S * 1000;
/// 池水攒到这么多就停堆：满功率、蒸汽全堵住时 60 秒。待平衡。
pub const TRIP: u64 = SLOTS * FULL * 60_000;
/// 停堆后池水降到这么多才重新升功率。
pub const RESET: u64 = TRIP / 4;

/// 跟着用汽量走时，池水攒的热不到这么多就不压功率：满功率堵 2 秒。待平衡。
pub const FOLLOW_LOW: u64 = TRIP / 30;
/// 攒到这么多就一路降到零：满功率堵 12 秒。待平衡。
pub const FOLLOW_HIGH: u64 = TRIP / 5;

/// 一座池式堆芯的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    fuel: u64,
    level: u64,
    target: u64,
    limit: u64,
    demand: u64,
    heat: u64,
    tripped: bool,
}

/// 一次推进的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// 蒸汽取走的热（份）。
    pub taken: u64,
    /// 这段时间里烧完的组件数，等着送进水池冷却。
    pub spent: u64,
    /// 这段时间里自动停堆过。
    pub tripped: bool,
}

impl Default for Pool {
    fn default() -> Self {
        Self::new()
    }
}

impl Pool {
    /// 空堆芯，控制棒全插，功率不受限。
    pub fn new() -> Self {
        Self {
            fuel: 0,
            level: 0,
            target: 0,
            limit: FULL,
            demand: FULL,
            heat: 0,
            tripped: false,
        }
    }

    /// 堆芯里还有几件组件，没烧完的那件也算。
    pub fn assemblies(&self) -> u64 {
        self.fuel.div_ceil(ASSEMBLY)
    }

    /// 装入至多 `n` 件新组件，返回实装数。
    pub fn load(&mut self, n: u64) -> u64 {
        let put = n.min(SLOTS - self.assemblies());
        self.fuel += put * ASSEMBLY;
        put
    }

    /// 设定功率（千分比），超过 1000 按 1000。
    pub fn set_power(&mut self, permille: u64) {
        self.target = permille.min(1000) * (FULL / 1000);
    }

    /// 设定的功率（千分比）。
    pub fn power_setting(&self) -> u64 {
        self.target / (FULL / 1000)
    }

    /// 限定功率（千分比），厂房条件不够时用。设定功率不变，限制放开后自己升回去。
    pub fn set_limit(&mut self, permille: u64) {
        self.limit = permille.min(1000) * (FULL / 1000);
    }

    /// 功率的上限（千分比），不受限时为 1000。
    pub fn power_limit(&self) -> u64 {
        self.limit / (FULL / 1000)
    }

    /// 按池水攒的热定下这一段最多开多少：没人用汽时热攒起来，功率跟着降；用汽多了热被取走，
    /// 功率跟着升，最高到设定值。宿主按固定节拍调用，两次之间不变。
    ///
    /// 满功率时忽然一点汽都不要，控制棒降到零要 100 秒，这期间放出 50 秒的热，加上开始压功率前的
    /// 两三秒，不到停堆线的 60 秒，所以用电起落不会引起停堆。
    pub fn follow(&mut self) {
        let left = FOLLOW_HIGH.saturating_sub(self.heat);
        let permille = (left * 1000 / (FOLLOW_HIGH - FOLLOW_LOW)).min(1000);
        self.demand = permille * (FULL / 1000);
    }

    /// 是不是因为没人用汽，功率已经压到零。
    pub fn is_idle(&self) -> bool {
        self.demand == 0 && self.level == 0
    }

    /// 控制棒现在的位置，0 到 [`FULL`]。水池的亮度读它。
    pub fn level(&self) -> u64 {
        self.level
    }

    /// 现在每秒放多少热。
    pub fn heat_per_s(&self) -> u64 {
        self.assemblies() * self.level * HEAT_PER_S / FULL
    }

    /// 池水里攒着的热（份）。
    pub fn stored(&self) -> u64 {
        self.heat
    }

    /// 是不是因为蒸汽送不出去而停着。
    pub fn is_tripped(&self) -> bool {
        self.tripped
    }

    fn goal(&self) -> u64 {
        if self.tripped {
            0
        } else {
            self.target.min(self.limit).min(self.demand)
        }
    }

    /// 从现在起 `t` 毫秒里一件组件放出的份数。
    fn burn(&self, t: u64) -> u64 {
        let goal = self.goal();
        let move_ms = t.min(self.level.abs_diff(goal));
        let steps = move_ms * (move_ms + 1) / 2;
        let ramp = if goal > self.level {
            self.level * move_ms + steps
        } else {
            self.level * move_ms - steps
        };
        ramp + (t - move_ms) * goal
    }

    /// 推进 `dt_ms`，蒸汽至多取走 `budget` 份热（由水量和蒸汽罐空位折算）。
    pub fn advance(&mut self, mut dt_ms: u64, mut budget: u64) -> Step {
        let mut out = Step::default();
        while dt_ms > 0 {
            let count = self.assemblies();
            // 这一段到哪一毫秒为止：组件数变了，或该停堆了。放热只增不减，可以二分。
            let last = self.fuel - count.saturating_sub(1) * ASSEMBLY;
            let limit = TRIP.saturating_add(budget).saturating_sub(self.heat);
            // 停堆中能取热时，头一毫秒就会把能取的都取走，单走这一步再看降没降到恢复线。
            let end = if self.tripped && budget > 0 {
                1
            } else {
                dt_ms.min(MAX_MS)
            };
            let hit = |t: u64| {
                let made = count * self.burn(t);
                made >= last || (!self.tripped && made >= limit)
            };
            let t = if hit(end) { first(end, hit) } else { end };
            let made = (count * self.burn(t)).min(self.fuel);
            let goal = self.goal();
            self.level = if goal > self.level {
                goal.min(self.level + t)
            } else {
                goal.max(self.level.saturating_sub(t))
            };
            self.fuel -= made;
            out.spent += count - self.assemblies();
            self.heat += made;
            let taken = self.heat.min(budget);
            self.heat -= taken;
            budget -= taken;
            out.taken += taken;
            dt_ms -= t;
            if !self.tripped && self.heat >= TRIP {
                self.tripped = true;
                out.tripped = true;
            } else if self.tripped && self.heat <= RESET {
                self.tripped = false;
            }
        }
        out
    }

    /// 存档字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(TAG);
        let Self {
            fuel,
            level,
            target,
            limit,
            demand,
            heat,
            tripped,
        } = *self;
        for v in [fuel, level, target, limit, demand, heat] {
            e.word(v);
        }
        e.byte(tripped.into());
        e.finish()
    }

    /// 读回 [`Pool::encode`] 的字节，超出范围的当坏档。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, TAG)?;
        let p = Self {
            fuel: d.word()?,
            level: d.word()?,
            target: d.word()?,
            limit: d.word()?,
            demand: d.word()?,
            heat: d.word()?,
            tripped: d.flag()?,
        };
        d.finish()?;
        let heat_ok = if p.tripped {
            (RESET + 1..=TRIP * 2).contains(&p.heat)
        } else {
            p.heat < TRIP
        };
        let ok = p.fuel <= SLOTS * ASSEMBLY
            && p.level <= FULL
            && p.target <= FULL
            && p.limit <= FULL
            && p.demand <= FULL
            && p.target % (FULL / 1000) == 0
            && p.demand % (FULL / 1000) == 0
            && p.limit % (FULL / 1000) == 0
            && heat_ok;
        ok.then_some(p).ok_or(DecodeError::Invalid)
    }
}

const TAG: u8 = 9;
/// 一段最多合并这么多毫秒，中间量都放得进 `u64`；更长的推进分几段走。
const MAX_MS: u64 = 1_000_000_000;

/// `1..=end` 里头一个满足 `test` 的数，`end` 必须满足。
fn first(mut end: u64, test: impl Fn(u64) -> bool) -> u64 {
    let mut start = 1;
    while start < end {
        let mid = start + (end - start) / 2;
        if test(mid) {
            end = mid;
        } else {
            start = mid + 1;
        }
    }
    end
}
