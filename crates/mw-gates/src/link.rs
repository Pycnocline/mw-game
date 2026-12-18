//! 单条门链路。每秒开始锁货和预留维持能量，下一秒边界先交接再决定能否继续。
//! 两次调用之间账面、接收模式和参数不变。外部发生变化时先结算到变化时刻。
use crate::{Address, AddressBook};
mod save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accept {
    pub people: bool,
    pub cargo: bool,
}
impl Default for Accept {
    fn default() -> Self {
        Self {
            people: true,
            cargo: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub dial_ms: u64,
    pub base_cost: u64,
    pub per_segment: u64,
    pub upkeep: u64,
    pub batch: u64,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            dial_ms: 5000,
            base_cost: 2000,
            per_segment: 1000,
            upkeep: 10,
            batch: 20,
        }
    }
}

/// 在途数专属于这条链路；接收空间是本次可放入的剩余数量。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    pub sender_stock: u64,
    pub in_transit: u64,
    pub receiver_stock: u64,
    pub receiver_free: u64,
}

impl Ends {
    fn free(&self) -> u64 {
        self.receiver_free.min(u64::MAX - self.receiver_stock)
    }
    fn receive(&mut self, n: u64) {
        self.receiver_stock += n;
        self.receiver_free -= n;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPhase {
    Dialing,
    Open,
    Closed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialError {
    UnknownAddress,
    NotEnoughEnergy { need: u64, have: u64 },
    Busy,
    Overflow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    target: Address,
    phase: LinkPhase,
    accept: Accept,
    open_ms: u64,
    last_ms: u64,
    reserved: u64,
    locked: u64,
    delivered: u64,
}

/// 空闲端首次拨号。已有链路的端点用 Link::redial 检查占用状态。
pub fn dial(
    rules: &Rules,
    caller_energy: &mut u64,
    book: &AddressBook,
    callee: Address,
    segments: u32,
    now_ms: u64,
) -> Result<Link, DialError> {
    if !book.contains(callee) {
        return Err(DialError::UnknownAddress);
    }
    let cost = rules
        .per_segment
        .checked_mul(u64::from(segments))
        .and_then(|n| n.checked_add(rules.base_cost))
        .ok_or(DialError::Overflow)?;
    let open_ms = now_ms
        .checked_add(rules.dial_ms)
        .ok_or(DialError::Overflow)?;
    if *caller_energy < cost {
        return Err(DialError::NotEnoughEnergy {
            need: cost,
            have: *caller_energy,
        });
    }
    *caller_energy -= cost;
    Ok(Link {
        target: callee,
        phase: LinkPhase::Dialing,
        accept: Accept::default(),
        open_ms,
        last_ms: now_ms,
        reserved: 0,
        locked: 0,
        delivered: 0,
    })
}

impl Link {
    pub fn redial(
        &mut self,
        rules: &Rules,
        caller_energy: &mut u64,
        book: &AddressBook,
        callee: Address,
        segments: u32,
        now_ms: u64,
    ) -> Result<(), DialError> {
        if self.phase != LinkPhase::Closed {
            return Err(DialError::Busy);
        }
        *self = dial(rules, caller_energy, book, callee, segments, now_ms)?;
        Ok(())
    }

    pub fn phase(&self) -> LinkPhase {
        self.phase
    }
    pub fn target(&self) -> Address {
        self.target
    }
    pub fn reserved_seconds(&self) -> u64 {
        self.reserved
    }
    pub fn delivered(&self) -> u64 {
        self.delivered
    }
    pub fn set_accept(&mut self, mode: Accept) {
        self.accept = mode;
    }
    pub fn allows_people(&self) -> bool {
        self.phase == LinkPhase::Open && self.accept.people
    }

    fn check(&self, ends: &Ends) -> Result<(), &'static str> {
        if ends.in_transit != self.locked {
            return Err("在途数量与门锁定量不一致");
        }
        if ends.sender_stock.checked_add(self.locked).is_none() {
            return Err("发出侧没有保留退货空间");
        }
        Ok(())
    }

    fn settle(&mut self, ends: &mut Ends, accept: bool) {
        if accept && self.locked <= ends.free() {
            ends.receive(self.locked);
            self.delivered = self.delivered.saturating_add(self.locked);
        } else {
            ends.sender_stock += self.locked;
        }
        ends.in_transit = 0;
        self.locked = 0;
    }

    /// 人为中断立即退回在途物，不再额外收费或发送。
    pub fn close(&mut self, ends: &mut Ends) -> Result<(), &'static str> {
        self.check(ends)?;
        self.settle(ends, false);
        self.phase = LinkPhase::Closed;
        Ok(())
    }

    /// 连续完整秒：先交付可容纳的整批。空间装不下一整批时不能拆批；
    /// 只有发出侧本来就不足一批，才允许交付这批剩余量。
    fn complete(&mut self, ends: &mut Ends, batch: u64, seconds: u64) {
        if !self.accept.cargo || batch == 0 || seconds == 0 {
            return;
        }
        let full = seconds
            .min(ends.sender_stock / batch)
            .min(ends.free() / batch);
        let mut sent = full * batch;
        let rest = ends.sender_stock - sent;
        if full < seconds && rest < batch && rest <= ends.free() - sent {
            sent += rest;
        }
        ends.sender_stock -= sent;
        ends.receive(sent);
        self.delivered = self.delivered.saturating_add(sent);
    }

    pub fn advance_to(
        &mut self,
        rules: &Rules,
        caller_energy: &mut u64,
        ends: &mut Ends,
        now_ms: u64,
    ) {
        let _ = self.try_advance_to(rules, caller_energy, ends, now_ms);
    }

    /// 结算时钟倒退或外部账面不一致时保持原状，返回诊断。
    pub fn try_advance_to(
        &mut self,
        rules: &Rules,
        caller_energy: &mut u64,
        ends: &mut Ends,
        now_ms: u64,
    ) -> Result<(), &'static str> {
        if now_ms < self.last_ms {
            return Err("链路时间倒退");
        }
        if self.phase == LinkPhase::Closed {
            return Ok(());
        }
        self.check(ends)?;
        self.last_ms = now_ms;
        if now_ms < self.open_ms {
            return Ok(());
        }
        let elapsed = (now_ms - self.open_ms) / 1000;
        if elapsed < self.reserved {
            return Ok(());
        }
        self.settle(ends, self.accept.cargo);
        let elapsed_unpaid = elapsed - self.reserved;
        let affordable = caller_energy.checked_div(rules.upkeep).unwrap_or(u64::MAX);
        let seconds = elapsed_unpaid.min(affordable);
        self.complete(ends, rules.batch, seconds);
        *caller_energy -= seconds * rules.upkeep;
        self.reserved += seconds;
        if *caller_energy < rules.upkeep {
            self.phase = LinkPhase::Closed;
            // 记录实际关闭时刻，分段推进与一次跳算的存档也相同。
            self.last_ms = self.open_ms + self.reserved * 1000;
        } else {
            self.phase = LinkPhase::Open;
            *caller_energy -= rules.upkeep;
            self.reserved += 1;
            self.locked = rules.batch.min(ends.sender_stock);
            ends.sender_stock -= self.locked;
            ends.in_transit = self.locked;
        }
        Ok(())
    }
}
