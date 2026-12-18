use crate::{Board, BoardError, BoardEvent, Message, ReqState, Request};

impl Board {
    #[allow(clippy::too_many_arguments)]
    pub fn post(
        &mut self,
        team: u32,
        author: u64,
        item: &str,
        qty: u32,
        note: &str,
        due_ms: Option<u64>,
        now_ms: u64,
    ) -> Result<u64, BoardError> {
        if item.trim().is_empty() || qty == 0 || note.len() > 200 {
            return Err(BoardError::BadArgument);
        }
        self.advance(now_ms)?;
        let id = (self.requests.len() as u64)
            .checked_add(1)
            .ok_or(BoardError::BadArgument)?;
        let request = Request {
            id,
            team,
            author,
            item: item.to_owned(),
            qty,
            note: note.to_owned(),
            due_ms,
            state: ReqState::Open,
            claimed_by: None,
            claimed_ms: 0,
            last_progress_ms: 0,
            filled: 0,
            delivered_ms: None,
        };
        self.requests.insert(id, request);
        self.emit(now_ms, BoardEvent::Posted { id });
        self.schedule(id, now_ms);
        Ok(id)
    }

    fn change(
        &mut self,
        id: u64,
        now_ms: u64,
        f: impl FnOnce(&mut Request) -> Result<BoardEvent, BoardError>,
    ) -> Result<(), BoardError> {
        self.advance(now_ms)?;
        let r = self
            .requests
            .get_mut(&id)
            .ok_or(BoardError::NoSuchRequest)?;
        let old = r.timer();
        let event = f(r)?;
        let delivered =
            matches!(event, BoardEvent::Filled { .. }) && r.state == ReqState::Delivered;
        if let Some(at) = old {
            self.timers.remove(&(at, id));
        }
        self.emit(now_ms, event);
        if delivered {
            self.emit(now_ms, BoardEvent::Delivered { id });
        }
        self.schedule(id, now_ms);
        Ok(())
    }

    pub fn claim(&mut self, id: u64, by: u64, now_ms: u64) -> Result<(), BoardError> {
        self.change(id, now_ms, |r| {
            match r.state {
                ReqState::Open => {}
                ReqState::Claimed => return Err(BoardError::AlreadyClaimed),
                _ => return Err(BoardError::Finished),
            }
            r.state = ReqState::Claimed;
            r.claimed_by = Some(by);
            r.claimed_ms = now_ms;
            Ok(BoardEvent::Claimed { id, by })
        })
    }

    /// 同一时刻收到的接单请求按账户编号排序，逐项返回处理结果。
    pub fn claim_simultaneous(
        &mut self,
        id: u64,
        accounts: &[u64],
        now_ms: u64,
    ) -> Vec<(u64, Result<(), BoardError>)> {
        let mut order = accounts.to_vec();
        order.sort_unstable();
        order
            .into_iter()
            .map(|by| (by, self.claim(id, by, now_ms)))
            .collect()
    }

    pub fn unclaim(&mut self, id: u64, by: u64, now_ms: u64) -> Result<(), BoardError> {
        self.change(id, now_ms, |r| {
            if r.state != ReqState::Claimed || r.claimed_by != Some(by) {
                return Err(BoardError::NotClaimer);
            }
            r.release();
            Ok(BoardEvent::Unclaimed { id })
        })
    }

    /// 仅由需求箱存入事件调用。计入实际存入的全部数量，空事件不能重置超时。
    pub fn deposit(&mut self, id: u64, amount: u64, now_ms: u64) -> Result<(), BoardError> {
        self.change(id, now_ms, |r| {
            if !matches!(r.state, ReqState::Open | ReqState::Claimed) {
                return Err(BoardError::Finished);
            }
            if amount == 0 {
                return Err(BoardError::BadArgument);
            }
            let total = r
                .filled
                .checked_add(amount)
                .ok_or(BoardError::BadArgument)?;
            r.filled = total;
            r.last_progress_ms = now_ms;
            if total >= u64::from(r.qty) {
                r.state = ReqState::Delivered;
                r.delivered_ms = Some(now_ms);
            }
            Ok(BoardEvent::Filled { id, total })
        })
    }

    pub fn close(&mut self, id: u64, by: u64, now_ms: u64) -> Result<(), BoardError> {
        self.change(id, now_ms, |r| {
            if by != r.author {
                return Err(BoardError::NotAuthor);
            }
            match r.state {
                ReqState::Delivered => r.state = ReqState::Closed,
                ReqState::Open | ReqState::Claimed => return Err(BoardError::NotOpen),
                _ => return Err(BoardError::Finished),
            }
            Ok(BoardEvent::Closed { id, auto: false })
        })
    }

    pub fn cancel(&mut self, id: u64, by: u64, now_ms: u64) -> Result<(), BoardError> {
        self.change(id, now_ms, |r| {
            if by != r.author {
                return Err(BoardError::NotAuthor);
            }
            if !matches!(r.state, ReqState::Open | ReqState::Claimed) {
                return Err(BoardError::Finished);
            }
            r.state = ReqState::Cancelled;
            Ok(BoardEvent::Cancelled { id })
        })
    }

    pub fn say(
        &mut self,
        id: u64,
        author: u64,
        text: &str,
        now_ms: u64,
    ) -> Result<u32, BoardError> {
        if !self.requests.contains_key(&id) {
            return Err(BoardError::NoSuchRequest);
        }
        if text.len() > 280 {
            return Err(BoardError::BadArgument);
        }
        let thread = self.messages.entry(id).or_default();
        let seq = u32::try_from(thread.len())
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or(BoardError::BadArgument)?;
        thread.push(Message {
            seq,
            at_ms: now_ms,
            author,
            text: text.to_owned(),
        });
        self.emit(now_ms, BoardEvent::Message { id, seq });
        Ok(seq)
    }
}
