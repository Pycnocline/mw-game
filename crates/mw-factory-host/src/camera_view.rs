//! 探头看到的工厂内容：视野盒与机器、在途货物清单。单机与服务端共用。
//!
//! 方块与实体由调用方从自己持有的世界读；这里只出工厂里的东西。

use crate::FactoryState;
use mw_camera::{status, Cargo, Facing, Machine, Scene, Volume};
use mw_machine::{Block, MachineView, Status};
use mw_mod_camera::CameraView;
use mw_power::Wait;
use mw_world::BlockPos;

/// 一台探头的视野盒。
pub fn camera_volume(pos: BlockPos, view: &CameraView) -> Volume {
    let facing = Facing::from_code(view.facing).unwrap_or(Facing::North);
    Volume::new([pos.x, pos.y, pos.z], facing, view.range)
}

impl FactoryState {
    /// 视野里的机器与在途货物。
    pub fn camera_scene(&self, volume: &Volume) -> Scene {
        let machines = (0..volume.cells())
            .filter_map(|i| {
                let [x, y, z] = volume.position(i);
                self.camera_machine(BlockPos::new(x, y, z))
            })
            .collect();
        let cargo = self
            .industry
            .pipe_cargo()
            .into_iter()
            .filter(|p| volume.index(p.cell).is_some())
            .map(|p| Cargo {
                pos: p.cell,
                item: u16::try_from(p.item).unwrap_or(u16::MAX),
                count: p.count,
            })
            .collect();
        Scene {
            machines,
            cargo,
            actors: Vec::new(),
        }
    }

    fn camera_machine(&self, pos: BlockPos) -> Option<Machine> {
        if !self.industry.is_machine(pos) {
            return None;
        }
        let (status, progress, missing) = self.industry.read_machine(pos, |m| {
            let progress = m.batches().first().map_or(0, |b| {
                (b.progress_ms.saturating_mul(1000) / b.duration_ms.max(1)).min(1000) as u16
            });
            let (code, missing) = match m.status() {
                Status::Running => (status::RUNNING, None),
                // 能开工但还没轮到一次电网求解时算空闲。
                Status::Paused(Wait::None) => (status::IDLE, None),
                Status::Paused(_) => (status::NO_POWER, None),
                Status::Idle(Block::NoOrder) => (status::IDLE, None),
                Status::Idle(Block::MissingInput(item)) => {
                    (status::MISSING, Some((item, m.input.count(item))))
                }
                Status::Idle(Block::MissingFluid(_)) => (status::MISSING, None),
                Status::Idle(_) => (status::BLOCKED, None),
            };
            (code, progress, missing)
        })?;
        // 缺口按本机第一条用到这种料的配方算。
        let shortfall = missing.map_or(0, |(item, have)| {
            self.industry
                .shop
                .recipes_at(pos)
                .iter()
                .flat_map(|r| r.inputs.iter())
                .find(|(id, _)| *id == item)
                .map_or(1, |&(_, need)| need.saturating_sub(have).max(1))
        });
        Some(Machine {
            pos: [pos.x, pos.y, pos.z],
            status,
            progress,
            shortfall,
        })
    }
}
