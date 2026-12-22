//! 联机收发的曲线：每类消息每秒收发多少字节、最久的一次等了多少毫秒。

use mw_net::{Tally, Traffic};
use mw_telemetry::trace::{plot, Site};
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::Instant;

/// 一类消息的几条曲线。
struct Kind {
    received: &'static Site,
    sent: &'static Site,
    wait: &'static Site,
    failed: &'static Site,
}

impl Kind {
    fn new(name: &str) -> Self {
        // 消息种类是固定的二十来个，名字留到进程结束。
        let site = |what: &str| Site::named(Box::leak(format!("net.{what}.{name}").into()));
        Self {
            received: site("recv"),
            sent: site("sent"),
            wait: site("wait"),
            failed: site("fail"),
        }
    }

    fn plot(&self, t: &Tally, seconds: f64) {
        plot(self.received, t.received as f64 / seconds);
        plot(self.sent, t.sent as f64 / seconds);
        plot(self.wait, t.slowest.as_secs_f64() * 1e3);
        plot(self.failed, t.failed as f64);
    }
}

#[derive(Default)]
pub struct Curves {
    kinds: BTreeMap<&'static str, Kind>,
    /// 上次取的是哪个会话、什么时候。
    last: Option<(Weak<Traffic>, Instant)>,
}

impl Curves {
    /// 取走上次以来的合计，折成每秒。见过的种类这次没动静就画成零。
    pub fn sample(&mut self, traffic: &Arc<Traffic>) {
        let now = Instant::now();
        let seen = traffic.take();
        let before = self.last.replace((Arc::downgrade(traffic), now));
        // 换了会话或刚开始录，不知道这些是多久攒下的，丢掉。
        let Some((old, at)) = before else { return };
        if !std::ptr::eq(old.as_ptr(), Arc::as_ptr(traffic)) {
            return;
        }
        for name in seen.keys() {
            self.kinds.entry(name).or_insert_with(|| Kind::new(name));
        }
        let seconds = now.duration_since(at).as_secs_f64().max(1e-3);
        for (name, kind) in &self.kinds {
            kind.plot(&seen.get(name).copied().unwrap_or_default(), seconds);
        }
    }
}
