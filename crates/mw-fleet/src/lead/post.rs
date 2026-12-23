//! 按键怎么报给服务端，回答怎么收。
use super::Lead;
use crate::helm::{HelmAsk, HelmTell, MOST_TURNS};
use mw_vehicle::Controls;

impl Lead {
    /// 报给服务端的按键。已经下车就没有。
    pub fn ask(&self) -> Option<HelmAsk> {
        let last = self.past.back().filter(|_| self.left.is_none())?;
        let mut turns: Vec<(u64, Controls)> = Vec::new();
        // 第一条总带着：服务端太久没收到会当成松手，要靠它接上。
        for m in self.past.iter().filter(|m| m.step > self.heard) {
            if turns.last().is_none_or(|(_, c)| *c != m.controls) {
                turns.push((m.step, m.controls));
            }
        }
        let extra = turns.len().saturating_sub(MOST_TURNS);
        turns.drain(..extra);
        Some(HelmAsk {
            key: self.key.0,
            upto: last.step,
            turns,
        })
    }

    pub fn hear(&mut self, tell: &HelmTell) {
        self.heard = self.heard.max(tell.heard);
        let i = self.past.binary_search_by_key(&tell.upto, |m| m.step);
        if let Ok(i) = i {
            self.clock.learn(self.past[i].offset, tell.early);
        }
        if let Some(share) = tell.share {
            self.share = share;
        }
        self.trust(tell.step, tell.pose);
    }
}
