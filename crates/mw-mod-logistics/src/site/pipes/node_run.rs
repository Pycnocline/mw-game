//! 传输节点的运行：抽取一包货放进管里，以及货到站时的落地。

use super::node::NodeCfg;
use super::node_flight::{travel_ms, Flight};
use super::*;
use mw_logistics::belt::PACKET;
use mw_logistics::logistics_transfer_nodes::{interval_ms, BOOST_MAX};
use mw_logistics::{Blocked, Stack};

pub(super) struct Dest {
    pub pos: BlockPos,
    pub store: Shared<dyn ItemStore>,
    pub allow: Vec<Vec<u32>>,
    pub cap: Option<u32>,
    pub path: Vec<(BlockPos, u8)>,
}

impl Dest {
    /// 这件物品还能送几件：不在名单里是 0，限量管按已有数量加上路上的算剩余。
    fn room(&self, item: u32, on_the_way: u32) -> u32 {
        if self.allow.iter().any(|l| !l.contains(&item)) {
            return 0;
        }
        let Some(cap) = self.cap else { return u32::MAX };
        let held = self
            .store
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .held(item)
            .unwrap_or(0);
        cap.saturating_sub(held.saturating_add(on_the_way))
    }
}

pub(super) struct NodeRun {
    pub(super) pos: BlockPos,
    pub(super) source: Shared<dyn ItemStore>,
    pub(super) dests: Vec<Dest>,
    pub(super) cfg: NodeCfg,
    pub(super) waiting: Option<Blocked>,
    /// 上一包到站时目的地没收完。只给堵塞提示用，不存档。
    pub(super) refused: bool,
    pub(super) flights: Vec<Flight>,
}

impl NodeRun {
    fn on_the_way(&self, pos: BlockPos, item: u32) -> u32 {
        self.flights
            .iter()
            .filter(|f| f.dest == pos && f.stack.item == item)
            .map(|f| f.stack.count)
            .sum()
    }

    /// 在 `at_ms` 抽一包，放进管里出发。
    pub(super) fn pull(&mut self, at_ms: u64) {
        let n = self.dests.len();
        if n == 0 {
            self.waiting = Some(Blocked::ReceiverFull);
            return;
        }
        let mut src = self.source.write().unwrap_or_else(|e| e.into_inner());
        let mut saw_cargo = false;
        for k in 0..n {
            let at = (self.cfg.ptr as usize + k) % n;
            let d = &self.dests[at];
            let Some(got) = src.take(PACKET, &|i| d.room(i, self.on_the_way(d.pos, i)) > 0) else {
                continue;
            };
            saw_cargo = true;
            let room = d.room(got.item, self.on_the_way(d.pos, got.item));
            let send = Stack {
                count: got.count.min(room),
                ..got
            };
            if send.count < got.count {
                src.give(Stack {
                    count: got.count - send.count,
                    ..got
                });
            }
            if send.count > 0 {
                let ms = travel_ms(&d.path, self.cfg.kits);
                self.flights.push(Flight {
                    dest: d.pos,
                    stack: send,
                    depart_ms: at_ms,
                    arrive_ms: at_ms + ms,
                    path: d.path.iter().map(|&(p, _)| p).collect(),
                });
                self.cfg.ptr = ((at + 1) % n) as u32;
                self.waiting = None;
                return;
            }
        }
        // 目的地全满时上面一件也不会抽，要看源里到底有没有货。
        self.waiting = Some(if saw_cargo || src.peek(&|_| true).is_some() {
            Blocked::ReceiverFull
        } else {
            Blocked::SourceEmpty
        });
    }

    /// 最早到站的一包（同时到站按先出发的）。
    pub(super) fn next_arrival(&self) -> Option<usize> {
        self.flights
            .iter()
            .enumerate()
            .min_by_key(|(i, f)| (f.arrive_ms, *i))
            .map(|(i, _)| i)
    }

    /// 一包到站：能收的进目的地，放不下的退回源箱，源箱也满就隔一个抽取间隔再试。
    pub(super) fn land(&mut self, idx: usize) {
        let f = self.flights.remove(idx);
        let room = self.dests.iter().find(|d| d.pos == f.dest).map_or(0, |d| {
            d.room(f.stack.item, self.on_the_way(d.pos, f.stack.item))
        });
        let send = f.stack.count.min(room);
        let took = match self.dests.iter().find(|d| d.pos == f.dest) {
            Some(d) if send > 0 => d
                .store
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(Stack {
                    count: send,
                    ..f.stack
                }),
            _ => 0,
        };
        self.refused = took < f.stack.count;
        if self.refused {
            let rest = Stack {
                count: f.stack.count - took,
                ..f.stack
            };
            let back = self
                .source
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(rest);
            if back < rest.count {
                self.flights.push(Flight {
                    stack: Stack {
                        count: rest.count - back,
                        ..rest
                    },
                    arrive_ms: f.arrive_ms + interval_ms(self.cfg.kits.min(BOOST_MAX)),
                    ..f
                });
            }
        }
    }
}
