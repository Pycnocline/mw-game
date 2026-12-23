//! 一次配电：收集在制、外接与待开工的申请，分完电再开工。
use super::turns::{next_turn, rank_running, rank_starters, shortage, Starter};
use super::{read_lock, write_lock, Plant};
use mw_power::{Allocation, LoadReq, PageExecutor, Wait};
use std::sync::Arc;

// One temporary row per live machine in stable map order. IDs can be
// sparse after removal. No ID-indexed storage or per-batch tree lookup.
struct OneThread;

impl PageExecutor for OneThread {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Send + Sync>(
        &self,
        data: &mut [T],
        size: usize,
        visit: F,
    ) {
        for (i, page) in data.chunks_mut(size).enumerate() {
            visit(i * size, page);
        }
    }
}

pub(super) struct Powered {
    pub(super) running: Vec<bool>,
    pub(super) starts: Option<u64>,
    pub(super) wait: Wait,
}

#[derive(Clone, Copy)]
pub(super) enum Request {
    Running(usize, usize),
    Start(usize),
    Client,
}

impl Request {
    pub(super) fn row(self) -> Option<usize> {
        match self {
            Request::Running(row, _) | Request::Start(row) => Some(row),
            Request::Client => None,
        }
    }
}

impl Plant {
    /// Allocate power, then start the new batches that received it.
    pub(super) fn solve(&mut self) -> Result<(Arc<Allocation>, Vec<Powered>), &'static str> {
        for (_, client) in &mut self.clients {
            client.refuel(&mut self.grid, self.now);
        }
        let mut loads: Vec<LoadReq> = Vec::with_capacity(self.machines.len());
        let mut keys = Vec::with_capacity(self.machines.len());
        let mut powered = Vec::with_capacity(self.machines.len());
        // 只有开了轮流且有机器在排队或改过档位时才另外取队伍信息。
        let mut ranked = false;
        for (row, cell) in self.machines.values().enumerate() {
            let machine = read_lock(cell);
            ranked |= self.fair_turns && machine.turn != Default::default();
            powered.push(Powered {
                running: vec![false; machine.batches.len()],
                starts: None,
                wait: Wait::None,
            });
            for (index, batch) in machine.batches.iter().enumerate() {
                loads.push(machine.load(loads.len(), batch.mode, batch.min_tier));
                keys.push(Request::Running(row, index));
            }
        }
        let turns = ranked.then(|| self.turns());
        if let Some(turns) = &turns {
            rank_running(&mut loads, &mut keys, turns);
        }
        let mut client_spans = Vec::new();
        for (_, client) in &self.clients {
            let start = loads.len();
            for mut req in client.requests(self.now) {
                req.id = loads.len();
                loads.push(req);
                keys.push(Request::Client);
            }
            client_spans.push(start..loads.len());
        }
        let mut sequence_limits = Vec::new();
        let mut starters = Vec::new();
        for (row, cell) in self.machines.values().enumerate() {
            let machine = read_lock(cell);
            if let (Ok(count), Some((mode, min_tier))) = (machine.startable(), machine.candidate())
            {
                powered[row].starts = Some(0);
                let left = u64::MAX - machine.next_seq;
                if count > left {
                    sequence_limits.push((row, left));
                }
                let starter = Starter {
                    row,
                    count,
                    load: machine.load(0, mode, min_tier),
                };
                // 不用排队时直接进申请表，不经过中间表。
                match turns {
                    Some(_) => starters.push(starter),
                    None => starter.push(&mut loads, &mut keys),
                }
            }
        }
        if let Some(turns) = &turns {
            rank_starters(&mut starters, turns);
            for starter in starters {
                starter.push(&mut loads, &mut keys);
            }
        }
        let alloc = self.dispatch_scheduled(&loads, &OneThread);
        // 有开工申请因供电不足被拒的行。不开轮流时不分配。
        let mut short = vec![false; if self.fair_turns { powered.len() } else { 0 }];
        for (result, key) in alloc.loads.iter().zip(keys) {
            let row = match key {
                Request::Client => continue,
                Request::Running(row, _) | Request::Start(row) => row,
            };
            let state = &mut powered[row];
            let ok = result.granted == loads[result.id].demand;
            if let Request::Running(_, index) = key {
                state.running[index] = ok;
            } else {
                *state.starts.as_mut().expect("start request") += u64::from(ok);
                if self.fair_turns && !ok && shortage(result.wait) {
                    short[row] = true;
                }
            }
            if !ok && state.wait == Wait::None {
                state.wait = result.wait;
            }
        }
        for (row, left) in sequence_limits {
            if powered[row].starts.is_some_and(|n| n > left) {
                return Err("machine sequence exhausted");
            }
        }
        for ((_, client), span) in self.clients.iter_mut().zip(client_spans) {
            let granted: Vec<_> = alloc.loads[span].iter().map(|r| r.granted).collect();
            client.step(self.now, &granted);
        }
        self.flush_ports();
        for (row, (cell, state)) in self.machines.values().zip(&mut powered).enumerate() {
            let mut machine = write_lock(cell);
            if let Some(n) = state.starts {
                machine.start(n);
                state.running.extend(std::iter::repeat_n(true, n as usize));
            }
            machine.last_wait = state.wait;
            if self.fair_turns {
                machine.turn.waited_ms = next_turn(short[row], state.starts, machine.turn);
            }
        }
        self.refresh_ports();
        Ok((alloc, powered))
    }
}
