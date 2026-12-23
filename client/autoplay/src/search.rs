//! 找没见过的方块：先绕着家在地面转，再下到矿床的深度打巷道。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_world::{BlockId, BlockPos, BlockRegistry, ToolKind};

/// 找黏土时在水面附近游，这是水面那一格的高度。
const SHOAL: f32 = 62.5;
/// 离出生点多远以内的露头算认得出，格。
const OUTCROP_REACH: i32 = 80;

impl Bot {
    /// 没见过这种方块：地表的去远处转，矿就下去打巷道。每次只找一小段，看见了就停。
    pub(crate) fn search(&mut self, block: BlockId) -> Result<(), Stuck> {
        let name = self
            .game
            .registry()
            .def(block)
            .map_or(String::new(), |d| d.name.clone());
        let deep = name.contains("ore_") && self.best_tool(ToolKind::Pickaxe).is_some();
        let n = self.sense.trips.entry(block).or_default();
        *n += 1;
        let n = *n;
        if n > 160 {
            return Err(format!("找了一百六十段路也没看见 {name}"));
        }
        // 石头就在脚下几格，不用到处找露头。
        if name.ends_with(":stone") && deep_enough(self) {
            let down = self.feet() - Vec3::Y * 8.0;
            let seen = self.sense.count(block);
            return self.go_until(down, &move |_, p| mid(p).y < down.y + 1.0, block, seen);
        }
        // 家附近的铜铁露头老玩家扫一眼地面就认得出：先直奔过去，不行就往下挖。
        let showing = name.ends_with("ore_copper") || name.ends_with("ore_iron");
        if let Some(at) = self.outcrop(block).filter(|_| showing && n <= 3) {
            let goal = if n == 1 { at } else { at - Vec3::Y * 5.0 };
            let seen = self.sense.count(block);
            let there = move |_: &Bot, p: BlockPos| (mid(p) - goal).length() < 2.5;
            return self.go_until(goal, &there, block, seen);
        }
        // 去最近的一块没到过的地方。先在地面找几段露头，再下去。
        let from = self.feet();
        let y = if deep && (n > 45 || self.dark()) {
            ore_floor(&name)
        } else {
            99.0
        };
        let mut goal = self.unseen(from.with_y(y));
        // 水面底下看不见露头，湖和海不去。
        // 黏土正相反，只在浅水底下；还没载入的地方说不准，也去看看。
        let shoal = name.ends_with(":clay");
        let been = self.sense.been.clone();
        for _ in 0..600 {
            if y < 60.0 || self.is_wet(goal).is_none_or(|wet| wet == shoal) {
                break;
            }
            self.sense.been.insert(crate::sense::patch(goal));
            goal = self.unseen(from.with_y(y));
        }
        if shoal {
            // 旱地只是不长黏土，找别的东西时还要去。
            self.sense.been = been;
        }
        let place = crate::sense::patch(goal);
        if y > 60.0 {
            goal.y = if shoal {
                SHOAL
            } else {
                self.ground(goal).unwrap_or(from.y)
            };
        }
        // 露头底下就是矿床：在挖到过这种矿的地方往下打。
        let clue = self.sense.clues.get_mut(&block).and_then(Vec::pop);
        if let Some([x, z]) = clue.filter(|_| deep) {
            self.sense.clues.remove(&block);
            goal = Vec3::new(x as f32 + 0.5, ore_floor(&name), z as f32 + 0.5);
        }
        let seen = self.sense.count(block);
        let there = move |_: &Bot, p: BlockPos| (mid(p) - goal).length() < 4.0;
        let out = self.go_until(goal, &there, block, seen);
        // 到没到都算去过，免得守着一块去不了的地方。
        if self.sense.count(block) == seen {
            self.sense.been.insert(place);
        }
        out
    }

    /// 出生点周围已载入的地面上，离自己最近的一块这种露头。
    fn outcrop(&self, block: BlockId) -> Option<Vec3> {
        let home = self.game.respawn_point();
        let (hx, hz) = (home.x.floor() as i32, home.z.floor() as i32);
        let top = self.cell().y + 40;
        let span = -OUTCROP_REACH..=OUTCROP_REACH;
        let from = self.feet();
        span.clone()
            .flat_map(|x| span.clone().map(move |z| (hx + x, hz + z)))
            .filter_map(|(x, z)| {
                let y = self.game.surface_below(x, z, top, 90)?;
                let here = self.game.block(BlockPos::new(x, y, z)) == Some(block);
                here.then(|| mid(BlockPos::new(x, y + 1, z)))
            })
            .min_by(|a, b| from.distance(*a).total_cmp(&from.distance(*b)))
    }

    /// 这个水平位置的地表是不是水；还没载入时为 `None`。
    fn is_wet(&self, at: Vec3) -> Option<bool> {
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let top = self.cell().y + 40;
        (0..90)
            .map(|d| BlockPos::new(x, top - d, z))
            .filter_map(|p| self.game.block(p))
            .filter_map(|b| self.game.registry().def(b))
            .find(|d| d.solid || d.liquid)
            .map(|d| d.liquid)
    }

    /// 离 `at` 最近的一块没到过的地方的中心，高度照旧。
    fn unseen(&self, at: Vec3) -> Vec3 {
        let [x0, y, z0] = crate::sense::patch(at);
        // 离家越远越不愿去：绕着家往外扩，不朝一个方向越走越远。
        let [hx, _, hz] = crate::sense::patch(self.game.respawn_point().as_vec3());
        let far = move |x: i32, z: i32| {
            let home = ((x0 + x - hx) as f32).hypot((z0 + z - hz) as f32);
            (((x as f32).hypot(z as f32) + home) * 100.0) as u32
        };
        let ring = (-12..=12).flat_map(|x: i32| (-12..=12).map(move |z: i32| (far(x, z), x, z)));
        let near = ring
            .filter(|(_, x, z)| !self.sense.been.contains(&[x0 + x, y, z0 + z]))
            .min()
            .map_or((0, 0), |(_, x, z)| (x, z));
        let mid = |v: i32| v as f32 * 32.0 + 16.0;
        Vec3::new(mid(x0 + near.0), at.y, mid(z0 + near.1))
    }

    fn go_until(
        &mut self,
        goal: Vec3,
        there: &dyn Fn(&Bot, BlockPos) -> bool,
        block: BlockId,
        seen: usize,
    ) -> Result<(), Stuck> {
        self.watch = Some((block, seen));
        let out = self.go(goal, there);
        self.watch = None;
        match out {
            Err(e) if e == "看见了" => Ok(()),
            // 这个方向走不通，下次换一个。
            Err(e) if e == "找不到路" || e == "反复走不过去" => Ok(()),
            other => other,
        }
    }

    fn ground(&self, at: Vec3) -> Option<f32> {
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        self.game
            .surface_below(x, z, self.cell().y + 40, 90)
            .map(|y| y as f32 + 1.0)
    }
}

/// 有镐、脚下还没挖太深。
fn deep_enough(bot: &Bot) -> bool {
    bot.best_tool(ToolKind::Pickaxe).is_some() && bot.feet().y > 24.0
}

/// 各种矿床最深到哪，照矿床表取，留两格。
fn ore_floor(name: &str) -> f32 {
    match name.trim_start_matches("base:") {
        "ore_iron" | "ore_copper" => 44.0,
        "ore_coal" => 26.0,
        "ore_tin" => 24.0,
        _ => 16.0,
    }
}
