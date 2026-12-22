//! 钓鱼：手持鱼竿对水面右键抛竿，过一会儿鱼咬钩，在窗口内再右键就钓上一条生鱼。
//!
//! 只用游戏时间；咬钩要等多久由种子、水面坐标与抛竿时刻决定。抛出的状态不存档，
//! 收起鱼竿、走远或水没了就作废。

use crate::bucket_use::first_fluid;
use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::Survival;
use mw_items::ItemStack;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::hash::{below, hash3};

/// 鱼竿与渔获的物品标识，写在 items.json。
pub const ROD_ITEM: &str = "fishing_rod";
const CATCH_ITEM: &str = "raw_fish";

/// 咬钩前至少与最多再等的毫秒数。
const WAIT_MIN_MS: u64 = 5_000;
const WAIT_SPREAD_MS: u64 = 10_000;
/// 咬钩后可提竿的时间。
const BITE_MS: u64 = 2_000;
/// 离抛竿处超过这么多格，线就断了。
const LINE_REACH: f32 = 8.0;

/// 抛出去还没收回的一竿。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cast {
    water: BlockPos,
    bite_at_ms: u64,
    told: bool,
}

impl Cast {
    fn new(seed: i64, water: BlockPos, now_ms: u64) -> Self {
        let h = hash3(
            seed,
            0xF15,
            i64::from(water.x),
            now_ms as i64,
            i64::from(water.z),
        );
        Cast {
            water,
            bite_at_ms: now_ms + WAIT_MIN_MS + below(h, WAIT_SPREAD_MS),
            told: false,
        }
    }

    fn biting(&self, now_ms: u64) -> bool {
        (self.bite_at_ms..self.bite_at_ms + BITE_MS).contains(&now_ms)
    }

    /// 错过了这一口，接着等下一口。
    fn missed(&self, now_ms: u64) -> bool {
        now_ms >= self.bite_at_ms + BITE_MS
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
    let now = game.dim.simulation.now_ms();
    let feet = game.player().body.pos;
    let cast = game.utility.cast.take().filter(|c| {
        let at = glam::Vec3::new(c.water.x as f32, c.water.y as f32, c.water.z as f32);
        holding && is_water(game, c.water) && feet.distance(at) <= LINE_REACH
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
        if cast.biting(now) {
            reel_in(game, survival, out);
        } else {
            say(out, "play.fishing.empty");
        }
        return;
    }
    if cast.missed(now) {
        cast = Cast::new(game.seed(), cast.water, now);
    } else if cast.biting(now) && !cast.told {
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
            [at.x, at.y + 0.5, at.z],
            left,
            survival.items.max_stack(left.item),
            0.5,
        );
    }
    say(out, "play.fishing.caught");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bite_comes_after_a_wait_and_only_lasts_a_moment() {
        let at = BlockPos::new(3, 60, -4);
        let c = Cast::new(9, at, 1_000);
        assert_eq!(c, Cast::new(9, at, 1_000));
        assert!((6_000..16_000).contains(&c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms - 1));
        assert!(c.biting(c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms + BITE_MS));
        assert!(c.missed(c.bite_at_ms + BITE_MS));
    }
}
