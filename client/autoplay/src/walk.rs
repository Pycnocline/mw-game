//! 走路：照找好的路一步步走过去，路上该挖的挖、该垫的垫。

use crate::bot::{Bot, Stuck, DT};
use crate::diary::Doing;
use crate::path::{mid, Step};
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 垫脚用的方块，按先后取。
pub const FILLER: [&str; 7] = [
    "cobble",
    "dirt",
    "sandstone",
    "limestone",
    "stone",
    "deep_stone",
    "red_sand",
];

impl Bot {
    /// 用背包里最合适的工具挖开这种方块要几秒；挖不动为 `None`。
    pub fn break_secs(&self, id: BlockId) -> Option<f32> {
        let ms = self.game.registry().def(id)?.break_ms;
        if ms == mw_world::block::UNBREAKABLE {
            return None;
        }
        let req = self.game.registry().harvest(id);
        let tool = req.and_then(|r| self.best_tool(r.kind)).map(|(_, t)| t);
        mw_world::effective_break_ms(ms, req, tool).map(|ms| ms as f32 / 1000.0)
    }

    /// 走到满足 `there` 的格子。`aim` 只用来估方向。
    pub fn go(&mut self, aim: Vec3, there: &dyn Fn(&Bot, BlockPos) -> bool) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Walk);
        let out = self.travel(aim, there);
        self.diary.doing = was;
        out
    }

    fn travel(&mut self, aim: Vec3, there: &dyn Fn(&Bot, BlockPos) -> bool) -> Result<(), Stuck> {
        let mut bad = 0;
        let (mut spot, mut idle) = (self.cell(), 0);
        while !there(self, self.cell()) {
            if self.late() {
                return Err("超过时限".into());
            }
            self.mind_night();
            self.await_ground();
            // 停下来看路也要时间；也免得原地反复找路，时钟却不走。
            self.wait(0.1);
            let Some(path) = self.route(aim, there) else {
                // 手里一块垫脚的都没有时，先从身边抠一块下来再试。
                if self.filler().is_err() && self.chip() {
                    continue;
                }
                self.note_trap(aim);
                return Err("找不到路".into());
            };
            // 原地打转，再算也是同一条路。
            idle = if spot == self.cell() { idle + 1 } else { 0 };
            spot = self.cell();
            if idle > 12 {
                return Err("原地走不动".into());
            }
            let ahead = path.len();
            for i in 0..ahead {
                if self.watch.is_some_and(|(b, n)| self.sense.count(b) > n) {
                    return Err("看见了".into());
                }
                let run = path[i..ahead.min(i + 5)]
                    .iter()
                    .all(|s| s.to.y == path[i].to.y && s.fill.is_none());
                if let Err(e) = self.step(path[i], run && ahead > i + 4) {
                    self.diary.note(format!("走不过去：{e}"));
                    let to = path[i].to;
                    *self.sore.entry([to.x, to.y, to.z]).or_default() += 1;
                    bad += 1;
                    break;
                }
            }
            if bad > 6 {
                return Err("反复走不过去".into());
            }
        }
        Ok(())
    }

    /// 一步都走不了时，把自己和身边的方块记下来。带 `*` 的是自己摆的。
    fn note_trap(&mut self, aim: Vec3) {
        let me = self.cell();
        let mut around = Vec::new();
        for y in [2, 1, 0, -1] {
            for d in [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] {
                let p = me.offset([d[0], y, d[1]]);
                let own = self.mine.contains(&[p.x, p.y, p.z]);
                around.push(format!("{}{}", self.name(p), if own { "*" } else { "" }));
            }
        }
        self.diary
            .note(format!("困在 {me:?}，想去 {aim:?}，从上到下：{around:?}"));
    }

    /// 从身边挖一块能垫脚的。
    fn chip(&mut self) -> bool {
        let me = self.cell();
        let sides = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
        for d in sides.into_iter().flat_map(|d| [[d[0], 1, d[2]], d]) {
            let p = me.offset(d);
            if self.is_solid(p)
                && !self.mine.contains(&[p.x, p.y, p.z])
                && self.break_cell(p).is_ok()
            {
                self.wait(0.8);
                if self.filler().is_ok() {
                    return true;
                }
            }
        }
        false
    }

    fn step(&mut self, s: Step, run: bool) -> Result<(), Stuck> {
        let from = self.cell();
        let to = s.to;
        if (from.x - to.x).abs() + (from.z - to.z).abs() > 1 {
            return Err("偏离了路线".into());
        }
        let top = from.y.max(to.y) + 1;
        let mut cells: Vec<BlockPos> = (to.y..=top)
            .rev()
            .map(|y| BlockPos::new(to.x, y, to.z))
            .collect();
        if to.y > from.y {
            cells.insert(0, BlockPos::new(from.x, from.y + 2, from.z));
        }
        for c in cells {
            if self.is_solid(c) {
                self.break_cell(c)?;
            }
        }
        match s.fill {
            Some(at) if at == from => return self.pillar(from),
            Some(at) if !self.is_solid(at) => self.bridge(from, at)?,
            _ => {}
        }
        self.stride(to, run)
    }

    /// 这一格是不是实心。
    pub fn is_solid(&self, p: BlockPos) -> bool {
        self.game
            .block(p)
            .is_some_and(|b| self.game.registry().is_solid(b))
    }

    fn stride(&mut self, to: BlockPos, run: bool) -> Result<(), Stuck> {
        let goal = Vec3::new(to.x as f32 + 0.5, to.y as f32, to.z as f32 + 0.5);
        let deaths = self.diary.all.deaths;
        let floor = to.y.min(self.cell().y);
        let wet = self.wet(to);
        for i in 0..80 {
            if self.diary.all.deaths > deaths {
                return Err("路上死了".into());
            }
            let p = self.feet();
            let flat = (goal - p).with_y(0.0);
            // 踩空掉到更低处，原来的路已经不作数。
            if i > 6 && self.cell().y < floor && self.is_solid(self.cell().offset([0, -1, 0])) {
                return Err("踩空了".into());
            }
            // 身子半宽 0.3：要往下落时得站到正中，否则会搭在旁边那格的边上。
            let drop = p.y > goal.y + 0.05;
            let near = flat.length()
                < if drop {
                    0.12
                } else if run {
                    0.45
                } else {
                    0.25
                };
            // 在水里浮浮沉沉，高低放宽些。
            let bob = if wet { 1.1 } else { 0.6 };
            if near && (-0.6..bob).contains(&(p.y - goal.y)) {
                return Ok(());
            }
            let look = p + flat.normalize_or_zero() * 4.0 + Vec3::Y * 1.6;
            let (mouse_delta, _) = self.turn_to(look);
            let facing = self
                .game
                .player()
                .look
                .direction()
                .with_y(0.0)
                .normalize_or_zero();
            let on = facing.dot(flat.normalize_or_zero());
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            if !near {
                input.movement.forward = if drop && on < -0.7 {
                    // 往下落时冲过了头，倒着收回来。
                    -1.0
                } else if on > 0.8 {
                    (flat.length() * 4.0).clamp(0.3, if drop { 0.6 } else { 1.0 })
                } else {
                    0.0
                };
            }
            input.movement.jump = goal.y > p.y + 0.1 && (wet || flat.length() < 1.3 || i > 20);
            // 头没在水里就一直往上浮。
            input.movement.jump |= self.under_water() && goal.y > p.y - 0.5;
            // 跑步耗饱食度，自动玩家不会找吃的：只在还很饱时跑。
            input.sprint_pressed = run && on > 0.95 && self.game.hunger_view().bar > 14;
            input.movement.sprint = input.sprint_pressed;
            self.tick(input);
        }
        Err(format!("四秒走不到下一格（挡路的是 {}）", self.name(to)))
    }

    /// 手头能拿来垫脚的方块。
    pub fn filler(&self) -> Result<&'static str, Stuck> {
        FILLER
            .into_iter()
            .find(|k| self.free(k) > 0)
            .ok_or_else(|| "没有垫脚的方块".into())
    }

    /// 原地跳起，在脚下垫一块。
    fn pillar(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.stride(at, false)?;
        self.hold(self.filler()?)?;
        self.aim(mid(at.offset([0, -1, 0])) + Vec3::Y * 0.5);
        for i in 0..40 {
            let high = self.feet().y > at.y as f32 + 1.02;
            let mut input = FrameInput {
                use_pressed: high,
                ..FrameInput::default()
            };
            input.movement.jump = i % 16 < 4;
            input.mouse_delta = self.turn_to(mid(at.offset([0, -1, 0])) + Vec3::Y * 0.5).0;
            self.tick(input);
            if self.is_solid(at) && self.cell().y > at.y {
                return Ok(());
            }
        }
        Err(format!(
            "垫脚没成功：手里 {:?}，这格 {}，头上 {}，脚高 {:.2}",
            self.inv.held().map(|s| self.items.get(s.item).key.clone()),
            self.name(at),
            self.name(at.offset([0, 2, 0])),
            self.feet().y
        ))
    }

    /// 探身到边上，贴着脚下那块的侧面往外接一块。
    fn bridge(&mut self, from: BlockPos, at: BlockPos) -> Result<(), Stuck> {
        self.hold(self.filler()?)?;
        let d = Vec3::new((at.x - from.x) as f32, 0.0, (at.z - from.z) as f32);
        let edge = mid(from).with_y(from.y as f32) + d * 0.75;
        let face = mid(from.offset([0, -1, 0])) + d * 0.5;
        for i in 0..80 {
            let gap = (edge - self.feet()).with_y(0.0).dot(d);
            let (mouse_delta, _) = self.turn_to(face - d * 0.02);
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            input.movement.sneak = true;
            // 倒着探出去：脸朝脚下那块的侧面。
            let facing = self
                .game
                .player()
                .look
                .direction()
                .with_y(0.0)
                .normalize_or_zero()
                .dot(d);
            input.movement.forward = if gap > 0.05 { facing.signum() } else { 0.0 };
            input.use_pressed = gap < 0.12 && i % 5 == 0;
            self.tick(input);
            if self.is_solid(at) {
                return Ok(());
            }
        }
        Err("搭桥没成功".into())
    }

    /// 站着不动等一帧的倍数，给刚落地的身子稳一稳。
    pub fn settle(&mut self) {
        self.wait(DT * 4.0);
    }
}
