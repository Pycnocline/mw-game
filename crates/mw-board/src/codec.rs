//! 版本 1 保留原单、留言、交接记录与已读位置。恢复时用同一状态机核对交接顺序，
//! 顺带重建超时索引，避免为未完成的需求漏排或重复安排超时。
use crate::{Board, BoardError, BoardEvent, Handoff, Message, Request};
use std::collections::BTreeMap;

const VERSION: u8 = 1;
type Requests = BTreeMap<u64, Request>;
type Threads = BTreeMap<u64, Vec<Message>>;
type Snapshot = (u64, usize, Requests, Threads, Vec<Handoff>);

fn checksum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

impl Board {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![VERSION];
        let snapshot = (
            self.clock,
            self.drained,
            &self.requests,
            &self.messages,
            &self.history,
        );
        serde_json::to_writer(&mut b, &snapshot).expect("需求板只含整数、整数键、列表和字符串");
        b.extend(checksum(&b).to_le_bytes());
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, BoardError> {
        let invalid = BoardError::BadArgument;
        let (body, sum) = b.split_at(b.len().checked_sub(8).ok_or(invalid)?);
        let data = body.strip_prefix(&[VERSION]).ok_or(invalid)?;
        if sum != checksum(body).to_le_bytes() {
            return Err(invalid);
        }
        let (clock, drained, requests, threads, history): Snapshot =
            serde_json::from_slice(data).map_err(|_| invalid)?;
        if drained > history.len() {
            return Err(invalid);
        }
        let mut board = Self::new();
        while board.history.len() < history.len() {
            let start = board.history.len();
            board
                .replay(history[start], &requests, &threads)
                .map_err(|_| invalid)?;
            let end = board.history.len();
            // 一次存入可能同时产生达标事件，多个计时器也可能同刻到期。
            if end == start || history.get(start..end) != Some(&board.history[start..end]) {
                return Err(invalid);
            }
        }
        board.advance(clock)?;
        if board.history.len() != history.len()
            || board.requests != requests
            || board.messages != threads
        {
            return Err(invalid);
        }
        board.drained = drained;
        Ok(board)
    }

    fn replay(
        &mut self,
        h: Handoff,
        requests: &Requests,
        threads: &Threads,
    ) -> Result<(), BoardError> {
        use BoardEvent::*;
        let at = h.at_ms;
        let id = h.event.id();
        let r = requests.get(&id).ok_or(BoardError::BadArgument)?;
        match h.event {
            Posted { .. } => {
                self.post(r.team, r.author, &r.item, r.qty, &r.note, r.due_ms, at)?;
            }
            Claimed { by, .. } => self.claim(id, by, at)?,
            Unclaimed { .. } => {
                let by = self
                    .get(id)
                    .and_then(|r| r.claimed_by)
                    .ok_or(BoardError::BadArgument)?;
                self.unclaim(id, by, at)?;
            }
            Filled { total, .. } => {
                let prior = self.get(id).ok_or(BoardError::BadArgument)?.filled;
                self.deposit(
                    id,
                    total.checked_sub(prior).ok_or(BoardError::BadArgument)?,
                    at,
                )?;
            }
            Closed { auto: false, .. } => self.close(id, r.author, at)?,
            Cancelled { .. } => self.cancel(id, r.author, at)?,
            Message { seq, .. } => {
                let i = seq.checked_sub(1).ok_or(BoardError::BadArgument)? as usize;
                let message = threads
                    .get(&id)
                    .and_then(|v| v.get(i))
                    .ok_or(BoardError::BadArgument)?;
                self.say(id, message.author, &message.text, at)?;
            }
            ClaimTimeout { .. } | Closed { auto: true, .. } | Expired { .. } => self.tick(at),
            // 达标事件只能紧跟产生它的 Filled 一起重建。
            Delivered { .. } => return Err(BoardError::BadArgument),
        }
        Ok(())
    }
}
