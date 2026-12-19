//! 重力方块接入游戏循环：沙、砂砾下方没有支撑时逐格下落，规则见 `mw_world::gravity`。
//!
//! 每 [`TICK`] 秒处理一批待查格，下落一格算一步，所以沙大约每秒落 16 格。
//! 同一个节拍里还检查花草、灌木这类“需要支撑”的方块：下方被挖走就掉落成物品。
//! 落在火把、半砖这类非整格方块上会碎成物品；碎出的物品和机器拆除的一样，
//! 生存模式下落成世界里的掉落物（见 `crate::loose`），其余交给 [`crate::game::FrameOutput::drops`]。

use crate::dropped::Dropped;
use crate::production::Frame;
use mw_world::{Fall, Gravity, Support, WorldEvent};

/// 两次处理之间的游戏秒数。
const TICK: f32 = 0.06;
/// 一次处理最多检查的格数。
const BUDGET: usize = 64;
/// 一帧最多补几次处理，卡顿时不会一帧里算太多。
const MAX_TICKS: u32 = 3;

#[derive(Default)]
pub(crate) struct Falling {
    gravity: Gravity,
    /// 花草、作物失去支撑后掉落，规则见 `mw_world::support`。
    support: Support,
    clock: f32,
}

impl Frame<'_> {
    /// 吸收这一帧的世界事件并推进下落，返回碎掉的方块变成的物品。
    pub(crate) fn fall(&mut self, events: &[WorldEvent], dt: f32) -> Vec<Dropped> {
        self.flow(events, dt);
        self.falling.gravity.observe(events);
        self.falling.support.observe(events);
        self.falling.clock += dt;
        let mut drops = Vec::new();
        let mut ticks = 0;
        while self.falling.clock >= TICK && ticks < MAX_TICKS {
            self.falling.clock -= TICK;
            ticks += 1;
            let world = self.streamer.world_mut();
            for f in self.falling.gravity.step(world, self.registry, BUDGET) {
                if let Fall::Broke { at, block } = f {
                    if let Some(item) = self.bindings.item_of(block) {
                        drops.push(Dropped {
                            pos: at,
                            items: vec![(item.0, 1)],
                            fluids: Vec::new(),
                        });
                    }
                }
            }
            let world = self.streamer.world_mut();
            for b in self.falling.support.step(world, self.registry, BUDGET) {
                crate::doors::break_door_partner(world, self.registry, b.at, b.block);
                if let Some(item) = self.bindings.item_of(b.block) {
                    drops.push(Dropped {
                        pos: b.at,
                        items: vec![(item.0, 1)],
                        fluids: Vec::new(),
                    });
                }
            }
        }
        self.falling.clock = self.falling.clock.min(TICK);
        drops
    }
}
