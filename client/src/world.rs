//! Single-player workshop. Only this layer converts edits into factory inputs.
//! Reading a view, aiming or drawing the scene never advances production.

mod controls;
mod grid;
mod save;
#[cfg(test)]
mod tests;
mod view;

use glam::Vec3;
use mw_machine::orders::Factory;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::atomic::{AtomicU64, Ordering},
};

pub use controls::Motion;
pub use mw_player::{Mining, MiningEvent, RepeatTimer};

pub type Cell = [i32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    Generator,
    Press,
    Assembler,
    Warehouse,
    Cable,
    Pipe,
    Plate,
    Grass,
    Rock,
}

pub const SLOTS: [Block; 8] = [
    Block::Generator,
    Block::Press,
    Block::Assembler,
    Block::Warehouse,
    Block::Cable,
    Block::Pipe,
    Block::Plate,
    Block::Grass,
];

impl Block {
    pub fn label(self) -> &'static str {
        match self {
            Self::Generator => "发电机",
            Self::Press => "冲压机",
            Self::Assembler => "装配机",
            Self::Warehouse => "仓库",
            Self::Cable => "电缆",
            Self::Pipe => "运输管",
            Self::Plate => "基板",
            Self::Grass => "草地",
            Self::Rock => "岩石",
        }
    }

    pub fn machine(self) -> bool {
        matches!(
            self,
            Self::Generator | Self::Press | Self::Assembler | Self::Warehouse
        )
    }
}

// A render cache key must change across new worlds and restores too. It is
// process-local, never part of the saved world or simulation state.
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub struct World {
    pub blocks: BTreeMap<Cell, Block>,
    pub power: bool,
    pub revision: u64,
    pub transfer: Vec<Cell>,
    pub output: Vec<Cell>,
    pub live: BTreeSet<Cell>,
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    links: u32,
    velocity: Vec3,
    body: mw_player::Body,
    cfg: mw_player::PlayerConfig,
    factory: Factory,
    history: VecDeque<(Cell, Option<Block>)>,
}

impl World {
    pub fn new(preset: bool) -> Self {
        let mut world = Self::from_grid(grid::island(preset), Factory::default(), true);
        world.home();
        world.reconnect();
        if preset {
            world.command("order", 10_000).expect("valid starter order");
            world.advance(385_000);
        }
        world
    }

    fn from_grid(blocks: BTreeMap<Cell, Block>, factory: Factory, power: bool) -> Self {
        let cfg = controls::config();
        Self {
            blocks,
            power,
            revision: next_revision(),
            transfer: Vec::new(),
            output: Vec::new(),
            live: BTreeSet::new(),
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            flying: false,
            links: 0,
            velocity: Vec3::ZERO,
            body: mw_player::Body::new(Vec3::ZERO, &cfg),
            cfg,
            factory,
            history: VecDeque::new(),
        }
    }

    pub fn view(&self) -> serde_json::Value {
        self.factory.view()
    }

    pub fn links(&self) -> u32 {
        self.links
    }

    pub fn command(&mut self, op: &str, value: u32) -> Result<(), String> {
        match op {
            "order" | "cancel" | "supply" | "collect" => self.factory.command(op, value),
            _ => Err("未知的订单操作".into()),
        }
    }

    pub fn advance(&mut self, ms: u32) {
        if ms != 0 {
            // A checkpoint at the clock limit must stay playable. The factory
            // rejects overflow atomically and the line stays at that instant.
            let _ = self.factory.command("advance", ms);
        }
    }

    pub fn toggle_power(&mut self) -> Result<(), String> {
        if !self.blocks.values().any(|&b| b == Block::Generator) {
            return Err("请先放置发电机".into());
        }
        self.power = !self.power;
        self.reconnect();
        Ok(())
    }

    fn reconnect(&mut self) {
        self.links = self.refresh_routes();
        self.factory
            .command("links", self.links)
            .expect("five connection bits");
        self.revision = next_revision();
    }

    pub fn edit(&mut self, remove: bool, block: Block) -> Result<(), String> {
        let (target, adjacent) = self.ray().ok_or("请靠近方块操作")?;
        let pos = if remove { target } else { adjacent };
        if !grid::inside(pos) {
            return Err("已到达工场边界".into());
        }
        let old = self.blocks.get(&pos).copied();
        if remove {
            self.blocks.remove(&pos);
        } else {
            if !SLOTS.contains(&block) || old.is_some() || self.intersects(pos) {
                return Err("此处无法放置".into());
            }
            if block.machine() && self.blocks.values().any(|&b| b == block) {
                return Err(format!("{}已放置，拆下后可移动", block.label()));
            }
            self.blocks.insert(pos, block);
        }
        if self.history.len() == 128 {
            self.history.pop_front();
        }
        self.history.push_back((pos, old));
        self.reconnect();
        Ok(())
    }

    // Only undo the voxel edit. A successful delivery or time advance is final.
    pub fn undo(&mut self) -> Result<(), String> {
        let &(pos, old) = self.history.back().ok_or("没有可撤销的建造操作")?;
        if let Some(block) = old {
            if self.intersects(pos) {
                return Err("请先离开要恢复的方块位置".into());
            }
            self.blocks.insert(pos, block);
        } else {
            self.blocks.remove(&pos);
        }
        self.history.pop_back();
        self.reconnect();
        Ok(())
    }
}
