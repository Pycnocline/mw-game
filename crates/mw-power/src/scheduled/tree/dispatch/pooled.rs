//! 多端口储能的限额：问一个口还能放多少，限额见底时把它从供给链和路径表摘掉。

use super::{Dispatch, Draw};
use crate::scheduled::tree::{Terminal, NONE};
use crate::Power;

impl Dispatch<'_> {
    /// 这个口此刻还能放出多少：自己的余量，再受整台限额约束。
    pub(super) fn available(&self, rank: usize) -> Power {
        let s = &self.supplies[rank];
        let Terminal::Store(i) = s.terminal else {
            return s.left;
        };
        let pending = self
            .trial
            .iter()
            .filter_map(|d| match self.supplies[d.rank].terminal {
                Terminal::Store(j) => Some((j, d.amount)),
                Terminal::Source(_) => None,
            });
        self.pools.cap(i, s.left, pending)
    }

    /// 本批内摘掉一个限额见底的口（它是所在节点链上的第一个）。
    pub(super) fn hide(&mut self, rank: usize) {
        let (node, next) = (self.supplies[rank].node, self.supplies[rank].next);
        self.trial.push(Draw {
            rank,
            join: node,
            amount: 0,
            cut: None,
        });
        self.paths.state[node].local = next;
        self.paths.adjust(node, node, 0, true);
    }

    /// 整批送达后，限额见底的口同时从供给链和路径表里摘掉。
    pub(super) fn retire_emptied(&mut self) {
        let mut emptied = Vec::new();
        self.pools.settle(|rank, root, empty| {
            if empty {
                emptied.push((rank, root));
            }
        });
        for (rank, root) in emptied {
            if self.supplies[rank].left != 0 {
                self.supplies[rank].left = 0;
                self.active.exhaust(root, rank);
                self.unlist(rank);
            }
        }
    }

    /// 把一路供给从它所在节点的链上摘下；已经不在链上就什么都不做。
    fn unlist(&mut self, rank: usize) {
        let (node, next) = (self.supplies[rank].node, self.supplies[rank].next);
        let mut at = self.paths.state[node].local;
        if at == rank as u32 {
            self.paths.state[node].local = next;
            self.paths.adjust(node, node, 0, true);
            return;
        }
        while at != NONE && self.supplies[at as usize].next != rank as u32 {
            at = self.supplies[at as usize].next;
        }
        if at != NONE {
            self.supplies[at as usize].next = next;
        }
    }
}
