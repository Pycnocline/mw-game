//! QUIC 发送端的拥塞控制：按实际送达速率定发送量，不因零星丢包降速。
//!
//! 跨境线路常年有几个百分点的随机丢包。按丢包减半的算法会把它当成拥堵，往返 250 毫秒时
//! 只剩不到 1 Mbps。这里每个往返量一次送达速率，窗口取“速率 × 最短往返”再留少量余量；
//! 只有丢包明显多于这条线路平时的水平、或排队时延明显变长时，才认为拥堵并让出带宽。
//!
//! 一个周期：试探（多发四分之一，一个往返）→ 看结果 → 排空 → 平稳几个往返。试探有收获就
//! 接着试探。
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

mod glue;
#[cfg(test)]
mod tests;

pub(crate) use glue::apply;

/// 起步窗口，字节。
const INITIAL_WINDOW: u64 = 32 * 1200;
/// 窗口上限，字节：往返 250 毫秒时约 250 Mbps，再快也不占更多。
const MAX_WINDOW: u64 = 8 << 20;
/// 速率取最近几个往返里的最大值。
const RATE_ROUNDS: usize = 10;
/// 最短往返时延的有效期。
const MIN_RTT_LIFE: Duration = Duration::from_secs(10);
/// 发送记录留多久。
const MARK_LIFE: Duration = Duration::from_secs(3);
/// 平稳阶段持续几个往返。
const CRUISE_ROUNDS: u32 = 4;
/// 比平时多丢这么多才算拥堵。
const EXCESS_LOSS: f64 = 0.06;
/// 平时丢包率最多按这么高算，再高一律当拥堵。
const MAX_BASE_LOSS: f64 = 0.10;
/// 一个往返里至少发了这么多包，才用它更新平时的丢包率。
const LOSS_SAMPLE: u64 = 30;
/// 认定拥堵后，速率降到实测送达速率的这个比例。
const BACKOFF: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// 起步：每个往返翻倍，直到速率不再涨。
    Startup,
    /// 多发一些，看线路还有没有余量。
    Probe,
    /// 试探的结果这个往返才回来。
    Judge,
    /// 少发一些，把试探时排起的队放掉，顺便重量最短往返。
    Drain,
    Cruise(u32),
}

/// 一批同时发出的包在发出那一刻的记录，确认时用来算送达速率。
#[derive(Clone, Copy, Debug)]
struct Mark {
    at: Instant,
    delivered: u64,
    delivered_at: Instant,
    first_sent: Instant,
}

/// 一个往返内的合计。
#[derive(Clone, Copy, Debug, Default)]
struct Round {
    acked: u64,
    lost: u64,
    rate: f64,
    /// 这个往返里有没有把窗口用满过；没用满就说明不了线路能跑多快。
    full: bool,
    rtt: Option<Duration>,
    ecn: bool,
}

/// 见模块说明。
#[derive(Clone, Debug)]
pub(crate) struct Paced {
    mtu: u64,
    window: u64,
    phase: Phase,
    marks: VecDeque<Mark>,
    newest: Option<Mark>,
    delivered: u64,
    delivered_at: Option<Instant>,
    first_sent: Option<Instant>,
    in_flight: u64,
    round: Round,
    round_end: u64,
    /// 最近几个往返的速率，字节每秒。
    rates: VecDeque<f64>,
    losses: VecDeque<f64>,
    min_rtt: Option<(Duration, Instant)>,
    /// 起步或试探开始前的速率，用来判断有没有收获。
    before: f64,
    stalled: u32,
    /// 上一次让出带宽的时刻。在它之前发出的包再丢，算同一次拥堵，不重复降速。
    yielded: Option<Instant>,
    /// 自己排空之后仍有排队：同一条线上还有别人。这时按现有时延维持速率，免得被挤光。
    shared: bool,
    /// 最近一个往返的时延。
    last_rtt: Duration,
}

impl Paced {
    fn new(mtu: u16) -> Self {
        Self {
            mtu: u64::from(mtu),
            window: INITIAL_WINDOW,
            phase: Phase::Startup,
            marks: VecDeque::new(),
            newest: None,
            delivered: 0,
            delivered_at: None,
            first_sent: None,
            in_flight: 0,
            round: Round::default(),
            round_end: 0,
            rates: VecDeque::new(),
            losses: VecDeque::new(),
            min_rtt: None,
            before: 0.0,
            stalled: 0,
            yielded: None,
            shared: false,
            last_rtt: Duration::ZERO,
        }
    }

    fn rate(&self) -> f64 {
        self.rates.iter().copied().fold(0.0, f64::max)
    }

    /// 这条线路平时的丢包率：最近几个往返的中位数，个别往返多丢或少丢都不影响它。
    fn base_loss(&self) -> f64 {
        let mut sorted: Vec<f64> = self.losses.iter().copied().collect();
        sorted.sort_unstable_by(f64::total_cmp);
        sorted
            .get(sorted.len() / 2)
            .map_or(0.0, |mid| mid.min(MAX_BASE_LOSS))
    }

    fn gain(&self) -> f64 {
        // 丢掉的包也占窗口，平时的丢包率要补回来，否则速率会越量越低。
        let hold = 1.0 / (1.0 - self.base_loss());
        match self.phase {
            Phase::Startup => 2.0 * hold,
            Phase::Probe => 1.25 * hold,
            Phase::Judge | Phase::Cruise(_) => 1.05 * hold,
            Phase::Drain => 0.8,
        }
    }

    fn sample(&mut self, now: Instant) {
        let Some(mark) = self.newest.take() else {
            return;
        };
        let span = (now - mark.delivered_at).max(mark.at - mark.first_sent);
        let enough = self.min_rtt.is_none_or(|(rtt, _)| span >= rtt.mul_f64(0.9));
        if enough && !span.is_zero() {
            let rate = (self.delivered - mark.delivered) as f64 / span.as_secs_f64();
            self.round.rate = self.round.rate.max(rate);
        }
        if mark.delivered >= self.round_end {
            let round = std::mem::take(&mut self.round);
            self.round_end = self.delivered;
            self.finish_round(now, round);
        }
    }

    fn congested(&self, round: &Round) -> bool {
        let packets = (round.acked + round.lost) as f64 / self.mtu as f64;
        let usual = self.base_loss() * packets;
        // 随机丢包本来就有起伏，包越少起伏占比越大，留出两倍标准差。
        let limit = usual + EXCESS_LOSS * packets + 2.0 * usual.sqrt() + 3.0;
        round.ecn || round.lost as f64 / self.mtu as f64 > limit
    }

    /// 排队时延明显高于最短往返。
    fn queued(&self, round: &Round) -> bool {
        let (Some(rtt), Some((min, _))) = (round.rtt, self.min_rtt) else {
            return false;
        };
        rtt > min.mul_f64(1.25) + Duration::from_millis(10)
    }

    fn finish_round(&mut self, now: Instant, round: Round) {
        let congested = self.congested(&round);
        // 没用满窗口时本来就没多发，零星几个小包的丢失说明不了拥堵。
        let congested = congested && round.full;
        self.last_rtt = round.rtt.unwrap_or(self.last_rtt);
        if self.phase == Phase::Cruise(0) {
            self.shared = self.queued(&round);
        }
        let total = round.acked + round.lost;
        if total >= LOSS_SAMPLE * self.mtu {
            self.losses.push_back(round.lost as f64 / total as f64);
            if self.losses.len() > RATE_ROUNDS {
                self.losses.pop_front();
            }
        }
        if congested {
            let rate = self.rate().min(round.rate.max(1.0)) * BACKOFF;
            self.rates.clear();
            self.rates.push_back(rate);
            self.phase = Phase::Drain;
            self.yielded = Some(now);
            return;
        }
        // 没用满窗口的往返只能证明线路至少有这么快，不能让旧的速率过期。
        if round.full {
            self.rates.push_back(round.rate);
            if self.rates.len() > RATE_ROUNDS {
                self.rates.pop_front();
            }
        } else if round.rate > self.rate() {
            self.rates.push_back(round.rate);
        }
        if !round.full {
            return;
        }
        let rate = self.rate();
        self.phase = match self.phase {
            Phase::Startup => {
                if rate >= self.before * 1.25 {
                    self.before = rate;
                    self.stalled = 0;
                } else {
                    self.stalled += 1;
                }
                if self.stalled >= 3 || self.queued(&round) {
                    Phase::Drain
                } else {
                    Phase::Startup
                }
            }
            Phase::Probe => Phase::Judge,
            Phase::Judge if rate > self.before * 1.1 && !self.queued(&round) => self.probe(),
            Phase::Judge => Phase::Drain,
            Phase::Drain => Phase::Cruise(0),
            Phase::Cruise(n) if n + 1 < CRUISE_ROUNDS => Phase::Cruise(n + 1),
            Phase::Cruise(_) => self.probe(),
        };
    }

    fn probe(&mut self) -> Phase {
        self.before = self.rate();
        Phase::Probe
    }

    fn acked(&mut self, now: Instant, sent: Instant, bytes: u64) {
        self.delivered += bytes;
        self.delivered_at = Some(now);
        self.round.acked += bytes;
        let i = self.marks.partition_point(|m| m.at <= sent);
        let Some(mark) = i.checked_sub(1).map(|i| self.marks[i]) else {
            return;
        };
        if self.newest.is_none_or(|m| m.at < mark.at) {
            self.newest = Some(mark);
            self.first_sent = Some(sent);
        }
    }

    fn resize(&mut self) {
        let (rate, Some((rtt, _))) = (self.rate(), self.min_rtt) else {
            return;
        };
        if rate <= 0.0 {
            return;
        }
        // 排空时总按最短往返算，这样才看得出队是不是自己排的。
        let rtt = if self.shared && self.phase != Phase::Drain {
            self.last_rtt.clamp(rtt, rtt * 2)
        } else {
            rtt
        };
        let want = (rate * rtt.as_secs_f64() * self.gain()) as u64 + 3 * self.mtu;
        let floor = if self.phase == Phase::Startup {
            self.window
        } else {
            4 * self.mtu
        };
        self.window = want.clamp(floor.min(MAX_WINDOW), MAX_WINDOW);
    }
}
