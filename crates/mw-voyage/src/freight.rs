//! 货运：外域钻机按游戏时间出矿，货运发射台按固定节拍装舱发回本土。
//!
//! 只依赖游戏时间：一次推进一小时和分很多次推进，结果相同。每一份货只在一处：
//! 发射台存货、在飞或停靠的货舱、或者已经交给本土的箱子。
//! 节拍 600 秒、舱容 400 份、每航段飞 60 秒，见 `docs/design/world/region-access.md`。

use mw_gates::access::flight_fuel;

/// 一座钻机出一块矿要多少游戏毫秒。
pub const ORE_MS: u64 = 2_000;
/// 发射节拍，毫秒。
pub const PERIOD_MS: u64 = 600_000;
/// 一舱最多装多少份。
pub const POD_CAPACITY: u32 = 400;
/// 发射台最多存多少份，满了钻机空转。
pub const HOLD_CAPACITY: u32 = 4_000;
/// 本土收不下时最多积压几舱，再多就不发射，免得白烧燃料。
pub const MAX_PODS: usize = 8;
/// 每个航段飞多少毫秒。
pub const SEGMENT_MS: u64 = 60_000;

/// 一舱在路上或停在接收台的货。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pod {
    /// 到达时刻。
    pub arrive_ms: u64,
    /// 份数。
    pub cargo: u32,
}

/// 一处外域发射台的账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Freight {
    /// 接着几座钻机，0 表示还没有发射台。
    pub drills: u32,
    /// 产量算到了哪一刻。
    at_ms: u64,
    /// 不足一块矿的工时。
    carry_ms: u64,
    /// 发射台存货。
    pub hold: u32,
    /// 下一次发射时刻。
    pub next_ms: u64,
    /// 已发射、还没入库的货舱，按发射顺序。
    pub pods: Vec<Pod>,
}

impl Freight {
    /// 登记或重新清点钻机数。第一次登记时节拍从 `now` 起算；`drills` 为 0 时停产停发。
    pub fn set_drills(&mut self, now: u64, drills: u32) {
        if self.drills == 0 {
            (self.at_ms, self.carry_ms, self.next_ms) = (now, 0, now + PERIOD_MS);
        } else {
            self.produce(now);
        }
        self.drills = drills;
    }

    fn produce(&mut self, to: u64) {
        let work = self.carry_ms + to.saturating_sub(self.at_ms) * u64::from(self.drills);
        self.at_ms = self.at_ms.max(to);
        let ore = u32::try_from(work / ORE_MS).unwrap_or(u32::MAX);
        self.hold = self.hold.saturating_add(ore).min(HOLD_CAPACITY);
        // 仓满时零头一起丢掉，分几次推进结果才一样。
        self.carry_ms = if self.hold == HOLD_CAPACITY {
            0
        } else {
            work % ORE_MS
        };
    }

    /// 推进到 `now`。每到节拍装一舱，`pay` 按份数付燃料，付不出就这一班不发。
    pub fn advance(&mut self, now: u64, segments: u32, mut pay: impl FnMut(u64) -> bool) {
        if self.drills == 0 {
            return;
        }
        while self.next_ms <= now {
            let depart = self.next_ms;
            self.produce(depart);
            let cargo = self.hold.min(POD_CAPACITY);
            if cargo > 0 && self.pods.len() < MAX_PODS && pay(flight_fuel(segments, cargo)) {
                self.hold -= cargo;
                self.pods.push(Pod {
                    arrive_ms: depart + u64::from(segments) * SEGMENT_MS,
                    cargo,
                });
            }
            self.next_ms = depart + PERIOD_MS;
        }
        self.produce(now);
    }

    /// 把到了的货舱按先后交出去。`accept` 要么整舱收下返回真，要么不收；
    /// 收不下的停在接收台，后面的也不越过它。返回这次交出的份数。
    pub fn deliver(&mut self, now: u64, mut accept: impl FnMut(u32) -> bool) -> u32 {
        let mut delivered = 0;
        while let Some(&pod) = self.pods.first() {
            if pod.arrive_ms > now || !accept(pod.cargo) {
                break;
            }
            delivered += pod.cargo;
            self.pods.remove(0);
        }
        delivered
    }

    /// 在路上或停靠的总份数。
    pub fn in_transit(&self) -> u32 {
        self.pods.iter().map(|p| p.cargo).sum()
    }

    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.drills.to_le_bytes());
        for v in [self.at_ms, self.carry_ms, self.next_ms] {
            out.extend(v.to_le_bytes());
        }
        out.extend(self.hold.to_le_bytes());
        out.push(self.pods.len() as u8);
        for p in &self.pods {
            out.extend(p.arrive_ms.to_le_bytes());
            out.extend(p.cargo.to_le_bytes());
        }
    }

    pub(crate) fn decode(r: &mut crate::station::Reader<'_>) -> Result<Self, String> {
        let mut f = Freight {
            drills: r.u32()?,
            at_ms: r.u64()?,
            carry_ms: r.u64()?,
            next_ms: r.u64()?,
            hold: r.u32()?,
            pods: Vec::new(),
        };
        let pods = usize::from(r.u8()?);
        if pods > MAX_PODS {
            return Err("货舱数超出上限".into());
        }
        for _ in 0..pods {
            f.pods.push(Pod {
                arrive_ms: r.u64()?,
                cargo: r.u32()?,
            });
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 设计样例：远外域一座钻机，第 600 秒发 300 份、燃料 140，第 720 秒到。
    #[test]
    fn matches_the_design_table() {
        let mut f = Freight::default();
        f.set_drills(0, 1);
        let mut burnt = Vec::new();
        f.advance(600_000, 2, |n| {
            burnt.push(n);
            true
        });
        assert_eq!(burnt, [140]);
        assert_eq!(
            f.pods,
            [Pod {
                arrive_ms: 720_000,
                cargo: 300
            }]
        );
        assert_eq!(f.deliver(719_999, |_| true), 0);
        assert_eq!(f.deliver(720_000, |_| true), 300);
        f.advance(1_500_000, 2, |_| true);
        assert_eq!(f.deliver(1_500_000, |_| true), 300);
        assert_eq!(f.hold, 150);
    }

    #[test]
    fn step_size_does_not_change_the_result() {
        let run = |step: u64| {
            let mut f = Freight::default();
            f.set_drills(5, 3);
            let mut now = 5;
            while now < 9_000_005 {
                now = (now + step).min(9_000_005);
                f.advance(now, 2, |_| true);
                f.deliver(now, |c| c < 400);
            }
            f
        };
        assert_eq!(run(9_000_000), run(777));
    }

    #[test]
    fn no_fuel_keeps_the_ore_and_a_full_receiver_stops_launches() {
        let mut f = Freight::default();
        f.set_drills(0, 4);
        f.advance(600_000, 2, |_| false);
        assert_eq!((f.hold, f.pods.len()), (1_200, 0));
        f.advance(PERIOD_MS * 20, 2, |_| true);
        assert_eq!(f.pods.len(), MAX_PODS);
        assert_eq!(f.hold, HOLD_CAPACITY);
    }
}
