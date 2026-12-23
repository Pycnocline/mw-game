//! 火焰认矿的单机接线：拿矿石或泥土右键篝火，火按矿变色，过一会儿变回来。
//!
//! 规则在 `mw_sandbox::campfire`。变色只用游戏时间；存档、换维度和走远前都先变回平常的火，
//! 所以世界里不会留下染了色的篝火。联机版还没接。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use mw_player::FrameInput;
use mw_sandbox::campfire::{is_campfire, survey, Flame, CAMPFIRE, FLAMES, SOILS};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::VecDeque;

/// 每种火色烧多久。
const COLOR_MS: u64 = 5_000;
/// 离篝火超过这么多格就提前变回来，免得区块带着颜色卸载。
const KEEP_REACH: f32 = 32.0;

/// 一堆正在变色的篝火：当前颜色何时结束，后面还排着哪些。
#[derive(Debug)]
pub(crate) struct Burning {
    at: BlockPos,
    until_ms: u64,
    next: VecDeque<Flame>,
}

impl VoxelGame {
    /// 把 `at` 的篝火换成另一种火色；那里已经不是篝火就返回假。
    fn recolor(&mut self, at: BlockPos, fire: &str) -> bool {
        let lit = self
            .block(at)
            .and_then(|id| self.registry().def(id))
            .is_some_and(|d| is_campfire(&d.name));
        let Some(id) = self.registry().lookup(fire).filter(|_| lit) else {
            return false;
        };
        if self.set_block(at, id).is_none() {
            return false;
        }
        self.dim.streamer.mark_interactive(at);
        true
    }

    /// 所有篝火立刻变回平常的颜色。存档和换维度前调用。
    pub(crate) fn settle_flames(&mut self) {
        for b in std::mem::take(&mut self.utility.flames) {
            self.recolor(b.at, CAMPFIRE);
        }
    }
}

/// 推进变色的篝火，颜色到时换下一种，全部烧完变回来。
fn advance(game: &mut VoxelGame, now: u64, out: &mut FrameOutput) {
    let feet = game.player().body.pos;
    for mut b in std::mem::take(&mut game.utility.flames) {
        let spot = glam::Vec3::new(b.at.x as f32, b.at.y as f32, b.at.z as f32);
        if feet.distance(spot.as_dvec3()) > f64::from(KEEP_REACH) {
            game.recolor(b.at, CAMPFIRE);
            continue;
        }
        if now >= b.until_ms {
            let Some(flame) = b.next.pop_front() else {
                game.recolor(b.at, CAMPFIRE);
                continue;
            };
            if !game.recolor(b.at, flame.fire) {
                continue;
            }
            out.notices.push(crate::i18n::tr(flame.notes[1]));
            b.until_ms = now + COLOR_MS;
        }
        game.utility.flames.push(b);
    }
}

/// 每帧调用：推进火色，处理手持矿石或泥土对篝火的右键。
pub(crate) fn campfire(
    game: &mut VoxelGame,
    input: &FrameInput,
    s: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    let now = game.dim.simulation.now_ms();
    if !game.utility.flames.is_empty() {
        advance(game, now, out);
    }
    // 潜行右键照常贴着篝火放方块。
    let sneaking = game.player().body.crouching;
    let Some(hit) = out.target.filter(|_| input.use_pressed && !sneaking) else {
        return;
    };
    let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let on_fire = game
        .block(at)
        .and_then(|id| game.registry().def(id))
        .is_some_and(|d| is_campfire(&d.name));
    if !on_fire {
        return;
    }
    let say = |out: &mut FrameOutput, key| out.notices.push(crate::i18n::tr(key));
    let Some(held) = s.inv.held() else {
        return idle_by_fire(game, at, out);
    };
    let key = s.items.get(held.item).key.clone();
    let mut queue: VecDeque<Flame>;
    let note;
    if let Some(flame) = FLAMES.iter().find(|f| f.ore_item == key) {
        // 刮一点粉末就够，矿石不消耗。
        queue = VecDeque::from([*flame]);
        note = 0;
    } else if SOILS.contains(&key.as_str()) {
        queue = survey(game.dim.streamer.world(), game.registry(), at).into();
        note = 1;
        if s.mode != Mode::Creative {
            let slot = s.inv.selected;
            let left = (held.count > 1).then(|| mw_items::ItemStack {
                count: held.count - 1,
                ..held
            });
            s.inv.inv.set(slot, left);
        }
    } else {
        return idle_by_fire(game, at, out);
    }
    game.utility.flames.retain(|b| b.at != at);
    let Some(first) = queue.pop_front() else {
        game.recolor(at, CAMPFIRE);
        return say(out, "play.campfire.nothing");
    };
    if game.recolor(at, first.fire) {
        say(out, first.notes[note]);
        game.utility.flames.push(Burning {
            at,
            until_ms: now + COLOR_MS,
            next: queue,
        });
    }
}

/// 手里没有能撒进火里的东西：夜里就靠着火睡到天亮，白天只提示篝火怎么用。
fn idle_by_fire(game: &mut VoxelGame, at: BlockPos, out: &mut FrameOutput) {
    let note = game.rest_by_fire(at);
    out.notices
        .push(note.unwrap_or_else(|| crate::i18n::tr("play.campfire.hint")));
}
