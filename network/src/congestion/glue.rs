//! 把 [`Paced`] 接到 QUIC 库的拥塞控制接口上。
use super::{Mark, Phase};
use super::{Paced, Round, INITIAL_WINDOW, MARK_LIFE, MIN_RTT_LIFE};
use quinn::congestion::{Controller, ControllerFactory};
use quinn_proto::RttEstimator;
use std::{any::Any, collections::VecDeque, sync::Arc, time::Instant};

/// 给一条连接的传输参数换上这套拥塞控制。两端各管自己发送的方向。
pub(crate) fn apply(transport: &mut quinn::TransportConfig) {
    transport.congestion_controller_factory(Arc::new(PacedConfig));
}

impl Controller for Paced {
    fn on_sent(&mut self, now: Instant, bytes: u64, _last: u64) {
        if self.in_flight == 0 || self.delivered_at.is_none() {
            self.delivered_at = Some(now);
            self.first_sent = Some(now);
        }
        self.in_flight += bytes;
        self.round.full |= self.in_flight * 10 >= self.window * 8;
        if self.marks.back().is_none_or(|m| m.at < now) {
            self.marks.push_back(Mark {
                at: now,
                delivered: self.delivered,
                delivered_at: self.delivered_at.unwrap_or(now),
                first_sent: self.first_sent.unwrap_or(now),
            });
        }
    }

    fn on_ack(
        &mut self,
        now: Instant,
        sent: Instant,
        bytes: u64,
        _app_limited: bool,
        _rtt: &RttEstimator,
    ) {
        self.acked(now, sent, bytes);
    }

    fn on_end_acks(&mut self, now: Instant, in_flight: u64, _limited: bool, _pn: Option<u64>) {
        self.in_flight = in_flight;
        let Some(mark) = self.newest else { return };
        // 往返取自这批里最后发出的包，含对端最多 25 毫秒的确认延迟。
        let rtt = now - mark.at;
        self.round.rtt = Some(self.round.rtt.map_or(rtt, |r| r.min(rtt)));
        if self
            .min_rtt
            .is_none_or(|(min, at)| rtt <= min || now - at > MIN_RTT_LIFE)
        {
            self.min_rtt = Some((rtt, now));
        }
        while self
            .marks
            .front()
            .is_some_and(|m| m.at + MARK_LIFE < mark.at)
        {
            self.marks.pop_front();
        }
        self.sample(now);
        self.resize();
    }

    fn on_congestion_event(&mut self, now: Instant, sent: Instant, persistent: bool, lost: u64) {
        self.in_flight = self.in_flight.saturating_sub(lost);
        if self.yielded.is_none_or(|at| sent > at) {
            self.round.lost += lost;
            self.round.ecn |= lost == 0;
        }
        if persistent {
            // 线路断了一阵：从半速重新起步，几个往返就能回到原来的速率。
            let rate = self.rate() / 2.0;
            self.rates = VecDeque::from([rate]);
            self.before = 0.0;
            self.stalled = 0;
            self.phase = Phase::Startup;
            self.window = (self.window / 2).max(4 * self.mtu);
            self.round = Round::default();
            self.yielded = Some(now);
        }
    }

    fn on_mtu_update(&mut self, new_mtu: u16) {
        self.mtu = u64::from(new_mtu);
    }

    fn window(&self) -> u64 {
        self.window
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(self.clone())
    }

    fn initial_window(&self) -> u64 {
        INITIAL_WINDOW
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[derive(Debug)]
struct PacedConfig;

impl ControllerFactory for PacedConfig {
    fn build(self: Arc<Self>, _now: Instant, mtu: u16) -> Box<dyn Controller> {
        Box::new(Paced::new(mtu))
    }
}
