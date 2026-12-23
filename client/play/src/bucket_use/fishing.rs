//! 钓鱼：手持鱼竿对水面右键抛竿，过一会儿鱼咬钩，在窗口内再右键就钓上一条生鱼。
//!
//! 只用游戏时间；咬钩要等多久由种子、水面坐标与抛竿时刻决定。抛出的状态不存档，
//! 收起鱼竿、走远或水没了就作废。

use crate::bucket_use::first_fluid;
use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::remote::RemoteCmd;
use crate::survival::Survival;
use mw_items::ItemStack;
use mw_player::FrameInput;
use mw_sandbox::fishing::{Line, CATCH_ITEM, ROD_ITEM};
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::hash::hash3;

/// 离抛竿处超过这么多格，线就断了。
const LINE_REACH: f32 = 8.0;

/// 单机里抛出去还没收回的一竿。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cast {
    water: BlockPos,
    line: Line,
    told: bool,
}

impl Cast {
    fn new(seed: i64, water: BlockPos, now_ms: u64) -> Self {
        let roll = hash3(seed, 0xF15, water.x.into(), now_ms as i64, water.z.into());
        Cast {
            water,
            line: Line::new(roll, now_ms),
            told: false,
        }
    }
}

fn is_water(game: &VoxelGame, pos: BlockPos) -> bool {
    game.block(pos)
        .and_then(|b| game.registry().def(b))
        .is_some_and(|d| d.name == "base:water")
}

fn say(out: &mut FrameOutput, key: &str) {
    out.notices.push(crate::i18n::tr(key));
}

/// 每帧调用：推进抛出的鱼竿，处理手持鱼竿的右键。
pub(crate) fn fishing(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    let holding = survival
        .inv
        .held()
        .is_some_and(|h| survival.items.get(h.item).key == ROD_ITEM);
    // 联机时一切由服务端判定：对着水右键，把水面坐标发过去。
    if game.remote_edits.is_some() {
        if holding && input.use_pressed {
            let eye = out.camera.eye.to_array();
            let dir = game.player().look.direction().to_array();
            if let Some((water, true)) = first_fluid(game, eye, dir) {
                let pos = [water.x, water.y, water.z];
                game.push_remote_use(RemoteCmd::ToolUse { pos });
            }
        }
        return;
    }
    let now = game.dim.simulation.now_ms();
    let feet = game.player().body.pos;
    let cast = game.utility.cast.take().filter(|c| {
        let at = glam::Vec3::new(c.water.x as f32, c.water.y as f32, c.water.z as f32);
        holding && is_water(game, c.water) && feet.distance(at.as_dvec3()) <= f64::from(LINE_REACH)
    });
    let busy = out.opened.is_some()
        || out.chest.is_some()
        || out.opened_vault.is_some()
        || out.bench
        || out.placed.is_some();
    let used = holding && input.use_pressed && !busy;
    let Some(mut cast) = cast else {
        if !used {
            return;
        }
        let eye = out.camera.eye.to_array();
        let dir = game.player().look.direction().to_array();
        if let Some((water, true)) = first_fluid(game, eye, dir) {
            if is_water(game, water) {
                game.utility.cast = Some(Cast::new(game.seed(), water, now));
                say(out, "play.fishing.cast");
            }
        }
        return;
    };
    if used {
        if cast.line.biting(now) {
            reel_in(game, survival, out);
        } else {
            say(out, "play.fishing.empty");
        }
        return;
    }
    if cast.line.missed(now) {
        cast = Cast::new(game.seed(), cast.water, now);
    } else if cast.line.biting(now) && !cast.told {
        cast.told = true;
        say(out, "play.fishing.bite");
    }
    game.utility.cast = Some(cast);
}

fn reel_in(game: &mut VoxelGame, survival: &mut Survival<'_>, out: &mut FrameOutput) {
    let Some(fish) = survival.items.id(CATCH_ITEM) else {
        return;
    };
    if let Some(left) = survival.inv.give(survival.items, ItemStack::new(fish, 1)) {
        let at = game.player().body.pos;
        game.drop_item(
            (at + glam::DVec3::Y * 0.5).as_vec3().to_array(),
            left,
            survival.items.max_stack(left.item),
            0.5,
        );
    }
    say(out, "play.fishing.caught");
}
