//! “自动”模式下的选路：不只看谁先连上，还看连上以后谁传得快。只有判断，不碰网络。
//!
//! - 先连上的是 TCP 时照常进服，同时隔一阵再试 QUIC，连上就切过去。握手包丢一个就要等
//!   一秒，丢包线路上 QUIC 常常只是起步慢，之后快得多。
//! - QUIC 连得上但大回复很慢时（有的线路会给 UDP 限速），分一个大回复给 TCP 试；TCP 明显
//!   更快，大回复就改走 TCP 一阵子，过后再回到 QUIC 重新量。
use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// 大回复平均要等这么久才算慢，才值得拿 TCP 比。
const SLOW: Duration = Duration::from_millis(1500);
/// 至少量过几个大回复才下结论。
const SAMPLES: u32 = 4;
/// 两次试 TCP 至少隔多久。
const TRIAL_EVERY: Duration = Duration::from_secs(15);
/// TCP 的耗时不到 QUIC 的这个比例才换。
const BETTER: f64 = 0.5;
/// 换到 TCP 后多久回去重新量。
const STAY: Duration = Duration::from_secs(60);
/// 走着 TCP 时，第一次再试 QUIC 前等多久；每次没连上就加倍，最多一分钟。
const SEEK_FIRST: Duration = Duration::from_secs(2);
const SEEK_MOST: Duration = Duration::from_secs(60);
/// 比较耗时时给每个回复加上的固定字节，免得很小的回复显得特别慢。
const PAD: u64 = 16 * 1024;

#[derive(Debug, Default)]
struct State {
    /// QUIC 上大回复的平均耗时（秒）、每字节耗时和个数。
    took: f64,
    cost: f64,
    count: u32,
    /// 有一个试探在 TCP 上还没回来。
    trying: bool,
    next_trial: Option<Instant>,
    /// 在此之前大回复走 TCP。
    tcp_until: Option<Instant>,
    next_seek: Option<Instant>,
    seek_gap: Duration,
}

/// 一个会话的选路记录。克隆后共用同一份。
#[derive(Clone, Debug, Default)]
pub(crate) struct Chooser(Arc<Mutex<State>>);

fn cost(bytes: u64, took: Duration) -> f64 {
    took.as_secs_f64() / (bytes + PAD) as f64
}

impl Chooser {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// QUIC 可用时，这个大回复要不要走 TCP。返回真之后必须报 [`Self::tcp_done`]。
    fn bulk_over_tcp(&self, now: Instant) -> bool {
        let mut s = self.state();
        if let Some(until) = s.tcp_until {
            if now < until {
                return true;
            }
            // 到期：回到 QUIC，从头量。
            *s = State::default();
        }
        let due = s.next_trial.is_none_or(|at| at <= now);
        let slow = s.count >= SAMPLES && s.took > SLOW.as_secs_f64();
        if s.trying || !due || !slow {
            return false;
        }
        s.trying = true;
        true
    }

    /// [`Self::bulk_over_tcp`] 为真时给一个凭据，结果经它上报。
    pub(crate) fn divert(&self) -> Option<Diverted> {
        self.bulk_over_tcp(Instant::now()).then(|| Diverted {
            chooser: self.clone(),
            told: false,
        })
    }

    /// QUIC 上读完一个大回复。
    fn quic_done(&self, bytes: u64, took: Duration) {
        let mut s = self.state();
        let weight = if s.count == 0 { 1.0 } else { 0.3 };
        s.took += (took.as_secs_f64() - s.took) * weight;
        s.cost += (cost(bytes, took) - s.cost) * weight;
        s.count = s.count.saturating_add(1);
    }

    /// TCP 上的一个大回复有了结果。`sample` 是字节数和耗时：失败为 `None`；`warm` 为假表示
    /// 耗时里含建连，不能用来比，但连接已经留好，下一个就能比。
    fn tcp_done(&self, now: Instant, sample: Option<(u64, Duration)>, warm: bool) {
        let mut s = self.state();
        let trial = std::mem::take(&mut s.trying);
        match sample {
            None => {
                s.tcp_until = None;
                s.next_trial = Some(now + TRIAL_EVERY);
            }
            Some((bytes, took)) if trial && warm => {
                s.next_trial = Some(now + TRIAL_EVERY);
                if cost(bytes, took) < s.cost * BETTER {
                    s.tcp_until = Some(now + STAY);
                }
            }
            Some(_) => {}
        }
    }

    /// 正走着 TCP：现在该不该再试一次 QUIC。返回真就记下一次。
    pub(crate) fn seek_quic(&self, now: Instant) -> bool {
        let mut s = self.state();
        let Some(at) = s.next_seek else {
            s.seek_gap = SEEK_FIRST;
            s.next_seek = Some(now + SEEK_FIRST);
            return false;
        };
        if now < at {
            return false;
        }
        s.seek_gap = (s.seek_gap * 2).min(SEEK_MOST);
        s.next_seek = Some(now + s.seek_gap);
        true
    }
}

/// 一个改走 TCP 的大回复。没报结果就丢弃（超时、被取消）按失败算。
#[derive(Debug)]
pub(crate) struct Diverted {
    chooser: Chooser,
    told: bool,
}

impl Diverted {
    /// `warm` 见 [`Chooser::tcp_done`]。
    pub(crate) fn done(mut self, bytes: u64, took: Duration, warm: bool) {
        self.told = true;
        self.chooser
            .tcp_done(Instant::now(), Some((bytes, took)), warm);
    }
}

impl Drop for Diverted {
    fn drop(&mut self) {
        if !self.told {
            self.chooser.tcp_done(Instant::now(), None, false);
        }
    }
}

/// 量一个 QUIC 大回复：从发出请求到最后一次读到数据。丢弃时记账。
#[derive(Debug)]
pub(crate) struct Meter {
    chooser: Chooser,
    since: Instant,
    last: Instant,
    bytes: u64,
}

impl Meter {
    pub(crate) fn new(chooser: Chooser, since: Instant) -> Self {
        Self {
            chooser,
            since,
            last: since,
            bytes: 0,
        }
    }

    pub(crate) fn read(&mut self, bytes: usize) {
        if bytes > 0 {
            self.bytes += bytes as u64;
            self.last = Instant::now();
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        if self.bytes > 0 {
            self.chooser
                .quic_done(self.bytes, self.last.duration_since(self.since));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KB: u64 = 1024;

    fn slow_quic(c: &Chooser) {
        for _ in 0..SAMPLES {
            c.quic_done(30 * KB, Duration::from_secs(4));
        }
    }

    #[test]
    fn a_healthy_quic_line_is_never_second_guessed() {
        let (c, now) = (Chooser::default(), Instant::now());
        for _ in 0..50 {
            c.quic_done(30 * KB, Duration::from_millis(600));
            assert!(!c.bulk_over_tcp(now));
        }
    }

    #[test]
    fn a_throttled_quic_line_moves_bulk_to_tcp_and_comes_back() {
        let (c, now) = (Chooser::default(), Instant::now());
        slow_quic(&c);
        assert!(c.bulk_over_tcp(now), "慢了就分一个去试");
        assert!(!c.bulk_over_tcp(now), "同时只试一个");
        c.tcp_done(now, Some((30 * KB, Duration::from_secs(2))), false);
        assert!(c.bulk_over_tcp(now), "第一个含建连，接着试第二个");
        c.tcp_done(now, Some((30 * KB, Duration::from_millis(700))), true);
        assert!(c.bulk_over_tcp(now) && c.bulk_over_tcp(now), "全部改走 TCP");
        let later = now + STAY;
        assert!(!c.bulk_over_tcp(later), "到期回 QUIC 重新量");
    }

    #[test]
    fn tcp_must_be_clearly_faster_and_working() {
        let now = Instant::now();
        for sample in [None, Some((30 * KB, Duration::from_secs(3)))] {
            let c = Chooser::default();
            slow_quic(&c);
            assert!(c.bulk_over_tcp(now));
            c.tcp_done(now, sample, true);
            assert!(!c.bulk_over_tcp(now), "{sample:?}");
            assert!(c.bulk_over_tcp(now + TRIAL_EVERY), "过一阵再试");
        }
        // 试探中途被取消，不会卡住以后的试探。
        let c = Chooser::default();
        slow_quic(&c);
        drop(c.divert().expect("该试了"));
        assert!(c.divert().is_none());
        assert!(c.bulk_over_tcp(Instant::now() + TRIAL_EVERY));
        // 已经换过去之后 TCP 断了，马上回 QUIC。
        let c = Chooser::default();
        slow_quic(&c);
        assert!(c.bulk_over_tcp(now));
        c.tcp_done(now, Some((30 * KB, Duration::from_millis(500))), true);
        c.tcp_done(now, None, true);
        assert!(!c.bulk_over_tcp(now));
    }

    #[test]
    fn quic_is_sought_again_with_growing_gaps() {
        let (c, start) = (Chooser::default(), Instant::now());
        let tries: Vec<u64> = (0..200)
            .filter(|&s| c.seek_quic(start + Duration::from_secs(s)))
            .collect();
        assert_eq!(tries, [2, 6, 14, 30, 62, 122, 182]);
    }
}
