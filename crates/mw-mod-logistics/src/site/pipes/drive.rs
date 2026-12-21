//! 抽取管的动力：手摇柄、发条盒贴在抽取管上，抽取管才会从源容器拉货。
//!
//! 抽取管必须是一条线的源端第一格，驱动件贴在它旁边。线没接好或没有驱动件时抽取管不动，
//! 不会扣货。发条圈数和下次脉冲时间随线重建保留，随 `pipes_drives` 域存档。
//! 小型动力机的电网口与取电在 `motor.rs`。

use super::*;
use mw_logistics::conduit::Part;
use mw_logistics::grid::Granted;
use mw_logistics::pump::{Drive, Pump, MAX_TURNS};
use mw_power::PowerClient;

const DRIVE_VERSION: u8 = 1;
const HAND: u8 = 0;
pub(super) const CLOCKWORK: u8 = 1;

/// 一台驱动的可存状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DriveState {
    pub(super) kind: u8,
    pub(super) turns: u32,
    pub(super) next_ms: u64,
}

pub(super) fn neighbours(p: BlockPos) -> [BlockPos; 6] {
    [
        p.offset([1, 0, 0]),
        p.offset([-1, 0, 0]),
        p.offset([0, 1, 0]),
        p.offset([0, -1, 0]),
        p.offset([0, 0, 1]),
        p.offset([0, 0, -1]),
    ]
}

impl Pipes {
    /// 这一格上的驱动件，没有返回 `None`。
    pub fn part_at(&self, cell: BlockPos) -> Option<Part> {
        self.parts.get(&cell).copied()
    }

    /// 这一格是不是右键能用的驱动件（手摇柄、发条盒）。
    pub fn is_usable_part(&self, cell: BlockPos) -> bool {
        matches!(
            self.part_at(cell),
            Some(Part::HandCrank | Part::ClockworkBox)
        )
    }

    /// 贴在抽取管旁的驱动件种类：先按手摇、发条、动力机的顺序取。
    fn drive_part(&self, head: BlockPos) -> Option<Part> {
        self.drive_cell(head).map(|(_, p)| p)
    }

    /// 这条线的泵：源端第一格是抽取管才有。没有驱动件或动力机未接电时是不会脉冲的手动泵。
    pub(super) fn pump_for(&self, run: &Run, now_ms: u64) -> Option<Pump> {
        self.pump_at(*run.chain.cells.first()?, now_ms)
    }

    /// 以 `head` 为源端第一格的泵：该格是抽取管才有。直链和分叉管网共用。
    pub(super) fn pump_at(&self, head: BlockPos, now_ms: u64) -> Option<Pump> {
        if self.specials.get(&head) != Some(&Special::Extractor) {
            return None;
        }
        let saved = self.drive_state.get(&head).copied();
        Some(match self.drive_part(head) {
            Some(Part::ClockworkBox) => {
                let turns = saved.filter(|s| s.kind == CLOCKWORK);
                let mut p = Pump::started(Drive::Clockwork { turns: 0 }, now_ms);
                if let Some(s) = turns {
                    p.drive = Drive::Clockwork {
                        turns: s.turns.min(MAX_TURNS),
                    };
                    p.set_next_ms(s.next_ms);
                }
                p
            }
            Some(Part::SmallDriver) => Pump::started(Drive::Motor, now_ms),
            _ => Pump::started(Drive::Hand, now_ms),
        })
    }

    /// 旧线的泵和现在该有的泵是不是同一种：驱动件换了就要换线，货物与发条状态靠重建时保留。
    pub(super) fn pump_fits(&self, run: &Run, link: &ItemLink) -> bool {
        let want = self
            .pump_for(run, 0)
            .map(|p| std::mem::discriminant(&p.drive));
        let have = link.pump.as_ref().map(|p| std::mem::discriminant(&p.drive));
        want == have
    }

    /// 线重建前记下旧泵的状态，新线按抽取管位置接着用。
    pub(super) fn keep_drives(&mut self, old: &[Option<(Run, ItemLink)>]) {
        for (run, link) in old.iter().flatten() {
            let (Some(&head), Some(pump)) = (run.chain.cells.first(), &link.pump) else {
                continue;
            };
            if let Some(s) = state_of(pump) {
                self.drive_state.insert(head, s);
            }
        }
    }

    /// 使用一个驱动件：手摇柄抽一包，发条盒上满发条。返回是否有效果。
    pub fn actuate(&mut self, part: BlockPos, now_ms: u64) -> bool {
        let Some(kind) = self.parts.get(&part).copied() else {
            return false;
        };
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        let mut done = false;
        for (run, link) in self.runs.iter().zip(links.items.iter_mut()) {
            let Some(&head) = run.chain.cells.first() else {
                continue;
            };
            if !neighbours(head).contains(&part) || link.pump.is_none() {
                continue;
            }
            link.deliver(now_ms);
            let Some(mut pump) = link.pump.take() else {
                continue;
            };
            done |= match (kind, pump.drive) {
                (Part::HandCrank, Drive::Hand) => {
                    let mut src = link.src.write().unwrap_or_else(|e| e.into_inner());
                    pump.pulse(&mut link.line, &mut *src, &mut Granted::from_units(0))
                        .is_ok()
                }
                (Part::ClockworkBox, Drive::Clockwork { .. }) => pump.wind(MAX_TURNS, now_ms) > 0,
                _ => false,
            };
            link.pump = Some(pump);
        }
        drop(links);
        done | self.actuate_trees(part, kind, now_ms)
    }

    /// 保存所有驱动状态：线上正在跑的泵，加上暂存的。
    pub fn save_drives(&self) -> Vec<u8> {
        let mut rows = self.drive_state.clone();
        let links = self.links.read().unwrap_or_else(|e| e.into_inner());
        for (run, link) in self.runs.iter().zip(links.items.iter()) {
            if let (Some(&head), Some(s)) = (
                run.chain.cells.first(),
                link.pump.as_ref().and_then(state_of),
            ) {
                rows.insert(head, s);
            }
        }
        drop(links);
        rows.extend(self.tree_drive_rows());
        let mut out = vec![DRIVE_VERSION];
        out.extend((rows.len() as u32).to_le_bytes());
        for (p, s) in rows {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(s.kind);
            out.extend(s.turns.to_le_bytes());
            out.extend(s.next_ms.to_le_bytes());
        }
        out
    }

    /// 读回驱动状态，线下次重建时接上。
    pub fn load_drives(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("管线驱动存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != DRIVE_VERSION {
            return Err("管线驱动存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let kind = take(1)?[0];
            let turns = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            let next_ms = u64::from_le_bytes(take(8)?.try_into().map_err(|_| "长度")?);
            map.insert(
                BlockPos::new(c[0], c[1], c[2]),
                DriveState {
                    kind,
                    turns,
                    next_ms,
                },
            );
        }
        if !r.is_empty() {
            return Err("管线驱动存档有多余数据".into());
        }
        self.drive_state = map;
        // 线可能已经建好并沿用：直接把读到的状态落到在跑的泵上。
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        for (run, link) in self.runs.iter().zip(links.items.iter_mut()) {
            let saved = run
                .chain
                .cells
                .first()
                .and_then(|h| self.drive_state.get(h));
            if let (Some(s), Some(pump)) = (saved, link.pump.as_mut()) {
                if let (CLOCKWORK, Drive::Clockwork { .. }) = (s.kind, pump.drive) {
                    pump.drive = Drive::Clockwork {
                        turns: s.turns.min(MAX_TURNS),
                    };
                    pump.set_next_ms(s.next_ms);
                }
            }
        }
        drop(links);
        self.load_tree_drives();
        self.dirty = true;
        Ok(())
    }
}

pub(super) fn state_of(pump: &Pump) -> Option<DriveState> {
    match pump.drive {
        Drive::Clockwork { turns } => Some(DriveState {
            kind: CLOCKWORK,
            turns,
            next_ms: pump.next_ms(),
        }),
        Drive::Hand => Some(DriveState {
            kind: HAND,
            turns: 0,
            next_ms: pump.next_ms(),
        }),
        Drive::Motor => None,
    }
}
