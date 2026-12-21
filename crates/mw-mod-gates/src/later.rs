//! 后期内容组接线：门信号口、解封奖杯与纪念事件、试炼纪录、入口激活件。
//! 规则取自 `mw_gates` 的后期子模块，本文件只保存状态并发出事件。
use super::*;
use mw_gates::world_gate_network_later::signal_on_change;
use mw_gates::world_gated_realm_later::{all_unsealed_trophy, first_unseal_trophy};

impl Gates {
    /// 相位相对上次登记有变化时发出信号口事件；本端恒为主叫。
    pub(super) fn emit_signal(&mut self, ctx: &mut Context<'_>) {
        let now = self.link.as_ref().map(Link::phase);
        let prev = self.last_phase.unwrap_or(LinkPhase::Closed);
        if let Some(cur) = now {
            if let Some(sig) = signal_on_change(prev, cur, true) {
                ctx.emit(GateEvent::Signal(sig));
            }
            self.last_phase = Some(cur);
        }
    }

    /// 解封通知：逐区事件之后补发首个解封与六区全部解封奖杯事件。
    pub(super) fn announce_unlocks(&mut self, ctx: &mut Context<'_>) {
        let fresh = std::mem::take(&mut self.unlocked);
        for &zone in &fresh {
            ctx.emit(GateEvent::Unlocked(zone));
        }
        let states: Vec<TrialState> = (1..=6)
            .map(|z| self.trials.get(&z).cloned().unwrap_or_default())
            .collect();
        let total = states.iter().filter(|s| s.unlocked_at().is_some()).count();
        if first_unseal_trophy(&states) && total == fresh.len() {
            ctx.emit(GateEvent::FirstUnseal);
        }
        if let Some(times) = all_unsealed_trophy(&states).filter(|_| !fresh.is_empty()) {
            ctx.emit(GateEvent::AllUnsealed(times));
        }
    }

    /// 入口激活：宿主已扣一件激活件才提交；已开启返回 `0`，不应再扣料。
    pub(super) fn activate_entrance(&mut self) -> Vec<u8> {
        vec![u8::from(self.entrance.activate())]
    }
}
