use crate::{Board, BoardError, BoardEvent, ReqState, Request, AUTO_CLOSE_MS, CLAIM_TIMEOUT_MS};

impl Request {
    pub(crate) fn timer(&self) -> Option<u64> {
        match self.state {
            ReqState::Open => self.due_ms?.checked_add(1),
            ReqState::Claimed => self
                .claimed_ms
                .max(self.last_progress_ms)
                .checked_add(CLAIM_TIMEOUT_MS),
            ReqState::Delivered => self.delivered_ms?.checked_add(AUTO_CLOSE_MS),
            _ => None,
        }
    }
    pub(crate) fn release(&mut self) {
        self.state = ReqState::Open;
        self.claimed_by = None;
        self.claimed_ms = 0;
    }
}

impl Board {
    /// 先结清到期事件，再接受同刻的操作。整段跳到未来与逐时推进使用同一时间顺序。
    pub fn tick(&mut self, now_ms: u64) {
        if now_ms < self.clock {
            return;
        }
        self.clock = now_ms;
        while let Some(&(at, id)) = self.timers.first() {
            if at > now_ms {
                break;
            }
            self.timers.pop_first();
            let Some(r) = self.requests.get_mut(&id) else {
                continue;
            };
            let event = match r.state {
                ReqState::Open => {
                    r.state = ReqState::Expired;
                    BoardEvent::Expired { id }
                }
                ReqState::Claimed => {
                    r.release();
                    // 接单期间不受交期限制。若退单时已经过期，先记超时，再于同刻过期。
                    if let Some(due) = r.timer() {
                        self.timers.insert((due.max(at), id));
                    }
                    BoardEvent::ClaimTimeout { id }
                }
                ReqState::Delivered => {
                    r.state = ReqState::Closed;
                    BoardEvent::Closed { id, auto: true }
                }
                _ => continue,
            };
            self.emit(at, event);
        }
    }
    pub(crate) fn advance(&mut self, now_ms: u64) -> Result<(), BoardError> {
        if now_ms < self.clock {
            return Err(BoardError::BadArgument);
        }
        self.tick(now_ms);
        Ok(())
    }
    pub(crate) fn schedule(&mut self, id: u64, now_ms: u64) {
        if let Some(at) = self.requests.get(&id).and_then(Request::timer) {
            self.timers.insert((at.max(now_ms), id));
            if at <= now_ms {
                self.tick(now_ms);
            }
        }
    }
}
