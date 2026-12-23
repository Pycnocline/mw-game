//! 本帧表现事件汇总逻辑（从 `fx_events.rs` 拆分以保持单文件精简）。

use super::{FxEvent, FxInputs};
use crate::game::VoxelGame;
use mw_player::MiningEvent;
use mw_world::{BlockId, BlockPos, BlockRegistry};

fn cell_center(x: i32, y: i32, z: i32) -> [f32; 3] {
    [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5]
}

impl VoxelGame {
    /// 记录生物受击表现事件（供受击同步系统调用）。
    pub fn emit_actor_hit_fx(&mut self, at: [f32; 3]) {
        self.fx.push(FxEvent::ActorHit { at });
    }

    /// 记录生物死亡表现事件（供死亡同步系统调用）。
    pub fn emit_actor_death_fx(&mut self, at: [f32; 3]) {
        self.fx.push(FxEvent::ActorDeath { at });
    }

    /// 解析某个方块在粒子和音效里用到的 `(name, tile_slot)`。
    pub(crate) fn block_fx_meta(&self, block: BlockId) -> (String, Option<u16>) {
        let Some(def) = self.registry().def(block) else {
            return (String::new(), None);
        };
        let name = def.name.clone();
        let tiles = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let tile = tiles.get(&name).map(|faces| faces[2]);
        (name, tile)
    }

    fn held_fx_tile(&self, key: &str) -> Option<u16> {
        let tiles = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        if let Some(faces) = tiles.get(key) {
            return Some(faces[2]);
        }
        let slot = self.icon_slot(key);
        (slot != 0).then_some(slot)
    }

    /// 汇总本帧所有表现事件（音效与粒子共用）。
    pub(crate) fn collect_fx_events(&mut self, inputs: FxInputs<'_>) -> Vec<FxEvent> {
        let mut out = std::mem::take(&mut self.fx.queued);
        self.collect_block_fx(&inputs, &mut out);
        self.collect_remote_and_boom_fx(&mut out);
        self.collect_body_and_life_fx(&inputs, &mut out);
        out
    }

    fn collect_block_fx(&mut self, inputs: &FxInputs<'_>, out: &mut Vec<FxEvent>) {
        match inputs.mining {
            MiningEvent::Progress {
                cell,
                fraction: progress,
            } => {
                let p = BlockPos::new(cell.x, cell.y, cell.z);
                let block = self.block(p);
                if let Some(b) = block {
                    self.fx.last_mining = Some((p, b));
                }
                let (name, tile) = block.map(|b| self.block_fx_meta(b)).unwrap_or_default();
                out.push(FxEvent::DigProgress {
                    at: cell_center(cell.x, cell.y, cell.z),
                    block,
                    tile,
                    name,
                    progress,
                });
            }
            MiningEvent::Break(cell) => {
                let p = BlockPos::new(cell.x, cell.y, cell.z);
                let block = inputs
                    .pre_break
                    .filter(|(bp, _)| *bp == p)
                    .map(|(_, b)| b)
                    .or_else(|| {
                        self.fx
                            .last_mining
                            .filter(|(bp, _)| *bp == p)
                            .map(|(_, b)| b)
                    })
                    .or_else(|| self.block(p));
                self.fx.last_mining = None;
                let (name, tile) = block.map(|b| self.block_fx_meta(b)).unwrap_or_default();
                out.push(FxEvent::BlockBreak {
                    at: cell_center(cell.x, cell.y, cell.z),
                    block,
                    tile,
                    name,
                });
            }
            MiningEvent::Idle => {
                if let Some(cue) = inputs.space_cue {
                    let (name, tile) = self.block_fx_meta(cue.block);
                    match cue.action {
                        crate::spaces::SpaceBlockAction::Dig => out.push(FxEvent::DigProgress {
                            at: cue.at,
                            block: Some(cue.block),
                            tile,
                            name,
                            progress: 0.5,
                        }),
                        crate::spaces::SpaceBlockAction::Break => out.push(FxEvent::BlockBreak {
                            at: cue.at,
                            block: Some(cue.block),
                            tile,
                            name,
                        }),
                        crate::spaces::SpaceBlockAction::Place => out.push(FxEvent::BlockPlace {
                            at: cue.at,
                            block: Some(cue.block),
                            tile,
                            name,
                        }),
                    }
                }
            }
        }
        if let Some(p) = inputs.placed {
            let block = self.block(p);
            let (name, tile) = block.map(|b| self.block_fx_meta(b)).unwrap_or_default();
            out.push(FxEvent::BlockPlace {
                at: cell_center(p.x, p.y, p.z),
                block,
                tile,
                name,
            });
        }
    }

    fn collect_remote_and_boom_fx(&mut self, out: &mut Vec<FxEvent>) {
        let remote_breaks: Vec<_> = self.fx.remote_breaks.drain(..).collect();
        for (cell, block) in remote_breaks {
            let (name, tile) = self.block_fx_meta(block);
            out.push(FxEvent::BlockBreak {
                at: cell_center(cell[0], cell[1], cell[2]),
                block: Some(block),
                tile,
                name,
            });
        }
        let (seen, booms) = self.booms_after(self.fx.boom_seen);
        self.fx.boom_seen = seen;
        for boom in booms {
            out.push(FxEvent::Boom {
                boom: Box::new(boom),
            });
        }
    }

    fn collect_body_and_life_fx(&mut self, inputs: &FxInputs<'_>, out: &mut Vec<FxEvent>) {
        let body_pos = self.player().body.pos.as_vec3().to_array();
        let vel_y_abs = self.player().body.vel.y.abs();
        let eye = inputs.camera.eye.as_vec3();
        let (sy, cy) = inputs.camera.yaw.sin_cos();
        let (sp, cp) = inputs.camera.pitch.sin_cos();
        let forward = glam::Vec3::new(sy * cp, sp, -cy * cp);
        if inputs.entered_liquid {
            out.push(FxEvent::WaterEnter {
                at: eye.to_array(),
                speed: vel_y_abs,
            });
        }
        if inputs.left_liquid {
            out.push(FxEvent::WaterExit { at: eye.to_array() });
        }
        if self.submerged_at(eye).is_some() {
            let mouth = eye + forward * 0.28 - glam::Vec3::Y * 0.14;
            out.push(FxEvent::UnderwaterBubble {
                at: mouth.to_array(),
            });
        }
        let eating = self.hunger_view().eating;
        let mouth = (eye + forward * 0.32 - glam::Vec3::Y * 0.16).to_array();
        if eating > 0.0 {
            let key = self.in_hand.clone().unwrap_or_default();
            let tile = self.held_fx_tile(&key);
            out.push(FxEvent::EatingCrumb {
                at: mouth,
                item_key: key.clone(),
                tile,
            });
            self.fx.last_eating_key = Some(key);
        } else if self.fx.last_eating > 0.9 {
            let key = self
                .fx
                .last_eating_key
                .take()
                .or_else(|| self.in_hand.clone())
                .unwrap_or_default();
            let tile = self.held_fx_tile(&key);
            out.push(FxEvent::EatFinish {
                at: mouth,
                item_key: key,
                tile,
            });
        } else {
            self.fx.last_eating_key = None;
        }
        self.fx.last_eating = eating;
        let v = self.vitals_view();
        if inputs.died {
            out.push(FxEvent::Death { at: body_pos });
        } else if self.fx.last_health.is_some_and(|h| v.health < h) && !v.dead {
            out.push(FxEvent::Hurt { at: body_pos });
        }
        self.fx.last_health = Some(v.health);
    }
}
