//! 用假时钟推一条模拟线路，不碰网络也不等真实时间。
use super::*;
use quinn::congestion::Controller;

const MTU: u64 = 1200;
const RTT: Duration = Duration::from_millis(250);

struct Line {
    /// 瓶颈速率，字节每秒；0 表示不限。
    rate: f64,
    /// 瓶颈前最多排多久。
    queue: Duration,
    loss: f64,
    seed: u64,
}

impl Line {
    fn lost(&mut self) -> bool {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        ((self.seed >> 11) as f64 / (1u64 << 53) as f64) < self.loss
    }
}

/// 发送端一直有数据可发，跑 `secs` 秒，返回后一半时间的送达速率（字节每秒）和队列丢包数。
fn run(line: &mut Line, secs: u64) -> (f64, u32) {
    let start = Instant::now();
    let mut cc = Paced::new(MTU as u16);
    // 在途的包：回音时刻、发出时刻、是否送达。
    let mut flying: VecDeque<(Instant, Instant, bool)> = VecDeque::new();
    let (mut in_flight, mut free, mut credit) = (0, start, 0.0);
    let (mut late, mut dropped) = (0, 0);
    for ms in 0..secs * 1000 {
        let now = start + Duration::from_millis(ms);
        let (mut acked, mut lost, mut newest) = (false, 0, start);
        while flying.front().is_some_and(|f| f.0 <= now) {
            let (_, sent, ok) = flying.pop_front().unwrap();
            in_flight -= MTU;
            if ok {
                cc.acked(now, sent, MTU);
                acked = true;
                late += if ms >= secs * 500 { MTU } else { 0 };
            } else {
                lost += MTU;
                newest = sent;
            }
        }
        if acked {
            cc.on_end_acks(now, in_flight, false, None);
        }
        if lost > 0 {
            cc.on_congestion_event(now, newest, false, lost);
        }
        // 与 QUIC 库一样按窗口的 1.25 倍匀速发。
        credit = (credit + cc.window() as f64 * 1.25 / 250.0).min(cc.window() as f64 / 10.0);
        while in_flight + MTU <= cc.window() && credit >= MTU as f64 {
            credit -= MTU as f64;
            in_flight += MTU;
            cc.on_sent(now, MTU, 0);
            free = free.max(now);
            let full = line.rate > 0.0 && free - now > line.queue;
            dropped += u32::from(full);
            let ok = !full && !line.lost();
            if line.rate > 0.0 && !full {
                free += Duration::from_secs_f64(MTU as f64 / line.rate);
            }
            flying.push_back((free + RTT, now, ok));
        }
    }
    (late as f64 / (secs as f64 / 2.0), dropped)
}

const MBPS: f64 = 1e6 / 8.0;

#[test]
fn random_loss_does_not_slow_an_open_line() {
    for loss in [0.0, 0.01, 0.03, 0.05] {
        let mut line = Line {
            rate: 0.0,
            queue: RTT,
            loss,
            seed: 7,
        };
        let (rate, _) = run(&mut line, 20);
        assert!(rate > 50.0 * MBPS, "丢包 {loss}：{:.1} Mbps", rate / MBPS);
        assert!(rate < 280.0 * MBPS, "窗口上限没起作用：{:.1}", rate / MBPS);
    }
}

#[test]
fn a_narrow_line_is_filled_without_flooding_it() {
    for loss in [0.0, 0.03, 0.05] {
        let mut line = Line {
            rate: 10.0 * MBPS,
            queue: Duration::from_millis(100),
            loss,
            seed: 11,
        };
        let (rate, dropped) = run(&mut line, 40);
        let sent = 40.0 * 10.0 * MBPS / MTU as f64;
        assert!(rate > 7.5 * MBPS, "丢包 {loss}：{:.1} Mbps", rate / MBPS);
        assert!(
            f64::from(dropped) < sent * 0.03,
            "丢包 {loss}：队列丢了 {dropped}"
        );
    }
}

#[test]
fn heavy_loss_yields_once_per_round_trip() {
    let start = Instant::now();
    let mut cc = Paced::new(MTU as u16);
    cc.min_rtt = Some((RTT, start));
    cc.rates.push_back(10.0 * MBPS);
    cc.phase = Phase::Cruise(1);
    let bad = Round {
        acked: 70 * MTU,
        lost: 30 * MTU,
        rate: 8.0 * MBPS,
        full: true,
        rtt: Some(RTT),
        ecn: false,
    };
    cc.finish_round(start + RTT, bad);
    assert_eq!(cc.rate(), 8.0 * MBPS * BACKOFF);
    // 让出之前发出的包再丢，不重复降速。
    cc.on_congestion_event(start + RTT, start, false, 30 * MTU);
    assert_eq!(cc.round.lost, 0);
    cc.on_congestion_event(start + RTT * 2, start + RTT * 2, false, MTU);
    assert_eq!(cc.round.lost, MTU);
}

#[test]
fn sparse_small_messages_keep_the_window_through_loss() {
    let start = Instant::now();
    let mut cc = Paced::new(MTU as u16);
    for i in 0..400u32 {
        let now = start + Duration::from_millis(70) * i;
        cc.on_sent(now, 100, 0);
        if i % 3 == 0 {
            cc.on_congestion_event(now + RTT, now, false, 100);
        } else {
            cc.acked(now + RTT, now, 100);
            cc.on_end_acks(now + RTT, 0, true, None);
        }
        assert!(cc.window() >= INITIAL_WINDOW, "第 {i} 条后 {}", cc.window());
    }
}

#[test]
fn an_outage_restarts_from_half_speed() {
    let start = Instant::now();
    let mut cc = Paced::new(MTU as u16);
    cc.rates.push_back(10.0 * MBPS);
    cc.window = 400_000;
    cc.phase = Phase::Cruise(1);
    cc.on_congestion_event(start, start, true, 100 * MTU);
    assert_eq!((cc.phase, cc.window()), (Phase::Startup, 200_000));
    assert_eq!(cc.rate(), 5.0 * MBPS);
}
