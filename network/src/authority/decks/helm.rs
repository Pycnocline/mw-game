//! 谁坐在驾驶位上、他的按键排到第几步，以及掉线和走远时替他松手。
use super::yard::Yard;
use crate::authority::state::AuthorityState;
use mw_fleet::{Controls, HelmAsk, HelmTell, SpaceKey};
use mw_session::PlayerId;

/// 这么久没收到驾驶输入就当松手，毫秒。
const HANDS_OFF_MS: u64 = 1000;
/// 驾驶员离座位这么远就不算在开了，格。
const AWAY: f64 = 6.0;

/// 按键最多提前这么多步算收到，与车队肯排的一样远。
const FAR_AHEAD: u64 = 180;

/// 谁在开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct Driver {
    pub(in crate::authority) player: PlayerId,
    heard_ms: u64,
    /// 到第几步为止的按键都收到了。
    heard: u64,
    /// 太久没动静，已经替他松了手。
    idle: bool,
}

impl Yard {
    /// `player` 正在开的那辆。
    pub(in crate::authority) fn driven_by(&self, player: PlayerId) -> Option<SpaceKey> {
        let mut all = self.drivers.iter();
        all.find_map(|(k, d)| (d.player == player).then_some(*k))
    }

    /// 坐上去，原来开的那辆松手。
    pub(in crate::authority) fn seat(&mut self, key: SpaceKey, player: PlayerId, now_ms: u64) {
        self.leave(player);
        let driver = Driver {
            player,
            heard_ms: now_ms,
            heard: 0,
            idle: false,
        };
        self.drivers.insert(key, driver);
    }

    /// 离开驾驶位，车拉手刹。
    pub(in crate::authority) fn leave(&mut self, player: PlayerId) {
        while let Some(key) = self.driven_by(player) {
            self.drivers.remove(&key);
            self.fleet.control(key, Controls::default());
        }
    }

    /// 驾驶员的按键，按步号排好。没在开这辆就没有回答。
    pub(in crate::authority) fn steer(
        &mut self,
        player: PlayerId,
        ask: &HelmAsk,
        now_ms: u64,
    ) -> Option<HelmTell> {
        let key = SpaceKey(ask.key);
        let d = self.drivers.get_mut(&key).filter(|d| d.player == player)?;
        let (step, heard) = (self.fleet.steps(), d.heard);
        // 替他松过手的，要把没变过的那条也接回来；平时重复的不理。
        let known = ask.turns.iter().rposition(|(s, _)| *s <= heard);
        let from = if d.idle {
            known.unwrap_or(0)
        } else {
            known.map_or(0, |i| i + 1)
        };
        d.heard_ms = now_ms;
        d.idle = false;
        d.heard = heard.max(ask.upto.min(step + FAR_AHEAD));
        let heard_now = d.heard;
        self.fleet.plan(key, ask.turns[from..].iter().copied());
        // 第一份没有上一份可比，按它自己算。
        let since = if heard == 0 { ask.upto } else { heard };
        Some(HelmTell {
            key: ask.key,
            upto: ask.upto,
            heard: heard_now,
            early: since as i64 - step as i64,
            step,
            pose: self.fleet.pose(key)?,
            share: self.fleet.motor_share(key),
        })
    }
}

impl AuthorityState {
    /// 掉线、走远的人不再算在开，太久没动静的当松手。
    pub(super) fn check_drivers(&mut self, now: u64) {
        let Some(yard) = self.decks.yard.as_ref() else {
            return;
        };
        let (mut gone, mut idle) = (Vec::new(), Vec::new());
        for (&key, d) in &yard.drivers {
            let near = self.player_position(d.player).is_some_and(|feet| {
                self.decks.seat(key).is_some_and(|seat| {
                    let far = |i: usize| (f64::from(feet[i]) - seat[i]).powi(2);
                    (0..3).map(far).sum::<f64>() < AWAY * AWAY
                })
            });
            if !near {
                gone.push(d.player);
            } else if now.saturating_sub(d.heard_ms) > HANDS_OFF_MS {
                idle.push(key);
            }
        }
        if let Some(yard) = self.decks.yard.as_mut() {
            gone.into_iter().for_each(|p| yard.leave(p));
            for key in idle {
                if let Some(d) = yard.drivers.get_mut(&key) {
                    d.idle = true;
                }
                yard.fleet.control(key, Controls::default());
            }
        }
    }
}
