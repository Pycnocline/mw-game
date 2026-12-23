//! 桌面端粒子宿主：消费统一表现事件 `FxEvent`，推进纯 CPU 粒子模拟并上传渲染器。

use mw_graphics::Renderer;
use mw_play::{FxEvent, VoxelGame};
use mw_scene::voxel::particles::{
    block_break, block_dig, block_place, eating_crumb, explosion_debris, explosion_smoke,
    underwater_bubble, water_splash, Particle, ParticleLevel, ParticleSystem,
};
use mw_ui::settings::ParticleDensity;
use mw_world::{BlockPos, BlockRegistry};

/// 连续效果（挖掘碎屑、水下气泡、进食碎屑）的发射间隔，秒。
const DIG_EVERY: f32 = 0.12;
const BUBBLE_EVERY: f32 = 0.16;
const CRUMB_EVERY: f32 = 0.18;
/// 一次爆炸最多在几处冒通用的烟和碎屑。
const PARTICLE_SPOTS: usize = 4;

/// 持有桌面端粒子模拟与上传缓冲；只读世界，不写回游戏状态。
pub struct ParticleHost {
    sys: ParticleSystem,
    scratch: Vec<Particle>,
    dig_timer: f32,
    bubble_timer: f32,
    crumb_timer: f32,
    /// 爆炸另有画法，这里不画。
    pub skip_booms: bool,
}

impl Default for ParticleHost {
    fn default() -> Self {
        Self {
            sys: ParticleSystem::default(),
            scratch: Vec::new(),
            dig_timer: 0.0,
            bubble_timer: 0.0,
            crumb_timer: 0.0,
            skip_booms: false,
        }
    }
}

impl ParticleHost {
    /// 同步设置项中的粒子密度档位（`Off` 时立即清空）。
    pub fn set_density(&mut self, density: ParticleDensity) {
        let level = match density {
            ParticleDensity::All => ParticleLevel::All,
            ParticleDensity::Reduced => ParticleLevel::Reduced,
            ParticleDensity::Off => ParticleLevel::Off,
        };
        self.sys.set_level(level);
    }

    /// 立即清空所有粒子与计时器。
    pub fn clear(&mut self) {
        self.sys.clear();
        self.scratch.clear();
        self.dig_timer = 0.0;
        self.bubble_timer = 0.0;
        self.crumb_timer = 0.0;
    }

    /// 当前活动粒子数量。
    pub fn active_count(&self) -> usize {
        self.sys.active_count()
    }

    /// 消费本帧表现事件并推进模拟，不接触 GPU（便于单元测试与复用）。
    pub fn ingest_and_step(&mut self, game: &VoxelGame, events: &[FxEvent], dt: f32) {
        if self.sys.level() == ParticleLevel::Off {
            self.scratch.clear();
            return;
        }
        self.dig_timer = (self.dig_timer - dt).max(0.0);
        self.bubble_timer = (self.bubble_timer - dt).max(0.0);
        self.crumb_timer = (self.crumb_timer - dt).max(0.0);

        for ev in events {
            match ev {
                FxEvent::DigProgress { at, tile, .. } => {
                    if self.dig_timer == 0.0 {
                        self.dig_timer = DIG_EVERY;
                        self.sys.emit(&block_dig(*at, tile.unwrap_or(0)));
                    }
                }
                FxEvent::BlockBreak { at, tile, .. } => {
                    self.sys.emit(&block_break(*at, tile.unwrap_or(0), 24));
                }
                FxEvent::BlockPlace { at, tile, .. } => {
                    self.sys.emit(&block_place(*at, tile.unwrap_or(0)));
                }
                FxEvent::Boom { .. } if self.skip_booms => {}
                FxEvent::Boom { boom } => {
                    let scale = (1.0 + (boom.charges.max(1) as f32).log2() * 0.35).min(2.6);
                    let spots = usize::from(boom.spots).min(boom.samples.len());
                    if spots == 0 {
                        self.sys.emit(&explosion_smoke(boom.at, scale));
                        self.sys.emit(&explosion_debris(boom.at, scale));
                    } else {
                        // 通用粒子有总量上限，匀着挑几处就够。
                        let every = spots.div_ceil(PARTICLE_SPOTS);
                        for at in boom.samples[..spots].iter().step_by(every) {
                            self.sys.emit(&explosion_smoke(*at, scale));
                            self.sys.emit(&explosion_debris(*at, scale));
                        }
                    }
                }
                FxEvent::WaterEnter { at, speed } => {
                    self.sys.emit(&water_splash(*at, *speed));
                }
                FxEvent::UnderwaterBubble { at } => {
                    if self.bubble_timer == 0.0 {
                        self.bubble_timer = BUBBLE_EVERY;
                        self.sys.emit(&underwater_bubble(*at));
                    }
                }
                FxEvent::EatingCrumb { at, tile, .. } => {
                    if self.crumb_timer == 0.0 {
                        self.crumb_timer = CRUMB_EVERY;
                        self.sys.emit(&eating_crumb(*at, tile.unwrap_or(0)));
                    }
                }
                FxEvent::ActorHit { at } => self.sys.emit_hit_sparks(*at),
                FxEvent::ActorDeath { at } => self.sys.emit_death_smoke(*at),
                FxEvent::WaterExit { .. }
                | FxEvent::EatFinish { .. }
                | FxEvent::Hurt { .. }
                | FxEvent::Death { .. } => {}
            }
        }

        let reg = game.registry();
        self.sys.step(
            dt,
            |cell| {
                game.block(BlockPos::new(cell[0], cell[1], cell[2]))
                    .is_some_and(|b| reg.is_solid(b))
            },
            |cell| {
                game.light_at(glam::IVec3::from_array(cell))
                    .map_or((0, 15), |l| (l.block, l.sky))
            },
        );
        self.sys.collect_into(&mut self.scratch);
    }

    /// 更新粒子并把本帧结果交给体素渲染器。
    pub fn update(&mut self, gpu: &mut Renderer, game: &VoxelGame, events: &[FxEvent], dt: f32) {
        self.ingest_and_step(game, events, dt);
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.set_particles(&self.scratch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_stream::StreamConfig;

    #[test]
    fn off_density_drops_everything_and_events_spawn_expected_counts() {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let game = VoxelGame::new(7, cfg).unwrap();
        let mut host = ParticleHost::default();
        let break_ev = FxEvent::BlockBreak {
            at: [0.5, 4.5, 0.5],
            block: None,
            tile: Some(1),
            name: "base:stone".into(),
        };
        host.ingest_and_step(&game, std::slice::from_ref(&break_ev), 1.0 / 60.0);
        assert_eq!(host.active_count(), 24);
        assert_eq!(host.scratch.len(), 24);

        host.set_density(ParticleDensity::Off);
        host.ingest_and_step(&game, &[break_ev], 1.0 / 60.0);
        assert_eq!(host.active_count(), 0);
        assert!(host.scratch.is_empty());
    }
}
