//! 信号电路的权威接线：按地形流水把方块变化报给电路，每刻推进，再把外观写回地形。规则在 `mw-circuit`。
//!
//! 写回与设备外观走同一条路（先写交接日志）。电路状态自己存一个域，与区块同一批次提交；
//! 崩溃后从上个存档点的状态继续，并按重放后的方块对账。

mod sense;

use super::circuit_chip::ChipLog;
use super::factory::link::Link;
use super::state::AuthorityState;
use super::terrain::{TerrainEvent, TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Result};
use mw_circuit::{Cell, Piece, Pieces, Site, DOMAIN};
use mw_save::StateStore;
use mw_world::{BlockPos, Chunk, ChunkPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 一个维度的信号电路。
#[derive(Default)]
pub(super) struct CircuitHost {
    site: Site,
    pieces: Pieces,
    /// 地形流水读到第几条；还没看过现有区块时为空。
    seen: Option<u64>,
    /// 与工厂线的交换，见 `factory/link.rs`。
    pub(super) link: Link,
    /// 装芯片的日志修订，见 `circuit_chip`。
    pub(super) chips: ChipLog,
}

fn corner(c: ChunkPos) -> Cell {
    [c.x, c.y, c.z].map(|v| v * CHUNK_SIZE)
}

impl CircuitHost {
    /// 读当前作用域的电路；域损坏则拒绝开服，与其他状态域一致。
    pub(super) fn open(store: &mut dyn StateStore, names: &[String]) -> Result<Self> {
        let site = match store.read_state(DOMAIN)? {
            Some(bytes) => Site::load(&bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))?,
            None => Site::new(),
        };
        Ok(Self {
            site,
            pieces: Pieces::new(names.iter().map(String::as_str)),
            seen: None,
            link: Link::open(store)?,
            chips: ChipLog::open(store)?,
        })
    }

    pub(super) fn save(&mut self, store: &mut dyn StateStore) -> Result<()> {
        match self.site.save() {
            Some(bytes) => store.write_state(DOMAIN, &bytes)?,
            None => store.remove_state(DOMAIN)?,
        }
        self.chips.save(store)?;
        self.link.save(store)
    }

    /// 最近一次推进越过的各个周期时刻，被信号停住的方块。
    pub(super) fn held_every(&self, period_ms: u64) -> BTreeMap<u64, BTreeSet<Cell>> {
        self.site.held_every(period_ms).into_iter().collect()
    }

    /// 最近一次推进里各时刻刚收到信号的方块。
    pub(super) fn rises(&self) -> Vec<(u64, Cell)> {
        self.site.rises()
    }

    pub(super) fn site_mut(&mut self) -> &mut Site {
        &mut self.site
    }

    fn mount(&mut self, at: ChunkPos, chunk: &Chunk) {
        let any = chunk.present().any(|id| self.pieces.get(id).is_some());
        if !any && self.site.is_empty() {
            return;
        }
        let min = corner(at);
        let mut present: Vec<(Cell, Piece)> = Vec::new();
        if any {
            for (p, id) in chunk.iter() {
                if let Some(piece) = self.pieces.get(id) {
                    let local = [p.x, p.y, p.z].map(i32::from);
                    present.push((std::array::from_fn(|k| min[k] + local[k]), piece));
                }
            }
        }
        self.site.load_chunk(min, CHUNK_SIZE, &present);
    }

    /// 补读上次以来的地形变化。
    fn observe(&mut self, terrain: &TerrainSnapshot) {
        let end = terrain.log.end();
        match self.seen.and_then(|seq| terrain.log.since(seq)) {
            Some(events) => {
                for e in events {
                    match e {
                        TerrainEvent::Edited { at, old, new } => {
                            let (old, new) = (self.pieces.get(old), self.pieces.get(new));
                            if old.is_some() || new.is_some() {
                                self.site.edit([at.x, at.y, at.z], new);
                            }
                        }
                        // 装入后又移出的区块不在快照里，随后就有移出的那一条。
                        TerrainEvent::Mounted(at) => {
                            if let Some(chunk) = terrain.chunks.get(&at) {
                                self.mount(at, chunk);
                            }
                        }
                        TerrainEvent::Dropped(at) => {
                            self.site.unload_chunk(corner(at), CHUNK_SIZE);
                        }
                    }
                }
            }
            None => {
                self.site.unload_all();
                for (&at, chunk) in &terrain.chunks {
                    self.mount(at, chunk);
                }
            }
        }
        self.seen = Some(end);
    }
}

impl AuthorityState {
    /// 让电路看到最新的方块。没有地形时返回假。
    pub(super) fn observe_circuit(&mut self) -> bool {
        let Some((_, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return false;
        };
        self.circuit.observe(terrain);
        true
    }

    /// 库存信号口往外送的强度。要在工厂对接之后：对接会撤掉不认识的端口。
    fn hear_vault(&mut self, now_ms: u64) {
        let ports = self.factory.as_ref().map(|f| f.vault_signals());
        for (pos, level) in ports.unwrap_or_default() {
            let cell = [pos.x, pos.y, pos.z];
            self.circuit.site.emit(cell, level, now_ms);
        }
    }

    /// 当前维度的电路推进到现在。
    pub(super) fn step_circuit(&mut self) -> Result<()> {
        let feet: Vec<Cell> = self
            .online_positions()
            .iter()
            .filter(|(id, _)| self.dims.current(*id).dim == self.cur_dim)
            .map(|(_, f)| f.map(|v| v.floor() as i32))
            .collect();
        let now = self.world.now_ms();
        if !self.observe_circuit() {
            return Ok(());
        }
        // 先看过地形再登记端口：那一格可能刚从电路方块换成机器。
        self.hear_factory()?;
        self.hear_vault(now);
        let senses = self.circuit_senses(&feet);
        let host = &mut self.circuit;
        host.site.sense(senses);
        let out = host.site.advance(now, &feet);
        self.tell_factory(&out.ports)?;
        // 炸药从没信号变成有信号的那一刻点着。
        let lit: Vec<Cell> = out
            .signals
            .iter()
            .filter(|c| c.old == 0 && c.new > 0)
            .map(|c| c.cell)
            .collect();
        let writes = out.writes;
        if !lit.is_empty() {
            self.ignite_by_signal(&lit, mw_mod_blast::SIGNAL_FUSE_MS)?;
        }
        if writes.is_empty() {
            return Ok(());
        }
        let pieces = &self.circuit.pieces;
        let edits = writes
            .iter()
            .filter_map(|&(c, p)| Some((BlockPos::new(c[0], c[1], c[2]), pieces.id(p)?)))
            .collect();
        if !self.land_block_edits(edits) {
            self.circuit.site.recheck(writes.into_iter().map(|w| w.0));
        }
        Ok(())
    }
}
