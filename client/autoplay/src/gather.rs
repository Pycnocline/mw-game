//! 找东西和挖：先用看见过的，没有就去地面上转，矿就下到合适的深度打巷道。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::same_kind;
use crate::path::mid;
use glam::Vec3;
use mw_items::ItemId;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, MiningTool, ToolKind};

/// 准星够得着的距离，留一点余地。
const REACH: f32 = 4.6;

/// 挖够以后，身边的矿最多再多带几个。
const SPARE: u32 = 16;

impl Bot {
    /// 背包里这一类最好的工具：等级高的优先。返回格号和参数。
    pub fn best_tool(&self, kind: ToolKind) -> Option<(usize, MiningTool)> {
        let slots = self.inv.inv.slots().iter().enumerate();
        slots
            .filter_map(|(i, s)| Some((i, self.items.get(s.as_ref()?.item).tool?)))
            .filter(|(_, t)| same_kind(t.kind, kind))
            .max_by_key(|(_, t)| (t.tier, t.speed_pct))
            .map(|(i, t)| {
                (
                    i,
                    MiningTool {
                        kind,
                        tier: t.tier,
                        speed_pct: t.speed_pct,
                    },
                )
            })
    }

    /// 挖开一格，前面有东西挡着就先挖挡着的。
    pub fn break_cell(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Dig);
        let out = self.dig_through(at);
        self.diary.doing = was;
        out
    }

    fn dig_through(&mut self, at: BlockPos) -> Result<(), Stuck> {
        for _ in 0..8 {
            let Some(point) = self.sight_on(at) else {
                let dir = (mid(at) - self.eye()).normalize_or_zero();
                let hit = self.game.pick_far(self.eye(), dir, REACH + 0.4);
                let Some([x, y, z]) = hit else {
                    return Err("够不着要挖的格".into());
                };
                let front = BlockPos::new(x, y, z);
                if self.mine.contains(&[x, y, z]) {
                    return Err("被自己摆的东西挡着".into());
                }
                self.dig_one(front, mid(front))?;
                continue;
            };
            return self.dig_one(at, point);
        }
        Err("挡着的东西太多".into())
    }

    /// 能直接看见这一格的一个点：中心或某一面。
    pub fn sight_on(&self, at: BlockPos) -> Option<Vec3> {
        self.sight_from(self.eye(), at)
    }

    fn sight_from(&self, eye: Vec3, at: BlockPos) -> Option<Vec3> {
        let c = mid(at);
        let faces = crate::sense::SIDES
            .into_iter()
            .map(|d| c + Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * 0.46);
        std::iter::once(c).chain(faces).find(|p| {
            let far = p.distance(eye);
            let dir = (*p - eye).normalize_or_zero();
            far < REACH + 0.3
                && self.game.pick_far(eye, dir, REACH + 0.4) == Some([at.x, at.y, at.z])
        })
    }

    fn dig_one(&mut self, at: BlockPos, point: Vec3) -> Result<(), Stuck> {
        let Some(id) = self.game.block(at) else {
            return Err("要挖的格没载入".into());
        };
        let req = self.game.registry().harvest(id);
        if let Some((slot, _)) = req.and_then(|r| self.best_tool(r.kind)) {
            self.hold_slot(slot)?;
        } else if self
            .inv
            .held()
            .is_some_and(|s| self.items.get(s.item).key.ends_with("_sword"))
        {
            // 手里是剑挖不动方块。
            self.empty_hand()?;
        }
        let secs = self
            .break_secs(id)
            .ok_or_else(|| format!("挖不动 {}", self.name(at)))?;
        self.aim(point);
        for _ in 0..((secs + 1.5) / crate::bot::DT) as u32 + 10 {
            let mouse_delta = self.turn_to(point).0;
            self.tick(FrameInput {
                mouse_delta,
                attack_held: true,
                ..FrameInput::default()
            });
            if self.game.block(at) != Some(id) {
                self.diary.all.dug += 1;
                self.mine.remove(&[at.x, at.y, at.z]);
                self.sense.opened(&self.game, at);
                self.tick(FrameInput::default());
                return Ok(());
            }
        }
        Err(format!("挖了 {:.0} 秒没挖开 {}", secs + 1.5, self.name(at)))
    }

    /// 走到够得着 `at` 的地方。
    pub fn reach(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let c = mid(at);
        self.go(c, &move |_, p| in_reach(p, at))
    }

    /// 走到够得着、而且看得见 `at` 的地方。
    pub fn face(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.go(mid(at), &move |bot, p| {
            in_reach(p, at) && bot.sight_from(eye_at(p), at).is_some()
        })
    }

    /// 挖到物品 `item` 增加为止，来源是 `block`。
    pub fn dig_for(&mut self, item: &str, block: BlockId, want: u32) -> Result<(), Stuck> {
        if self
            .game
            .registry()
            .def(block)
            .is_some_and(|d| d.name.contains("ore_"))
            && !self.covered()
        {
            self.kit();
        }
        let mut fails = 0;
        let mut deaths = self.diary.all.deaths;
        while self.free(item) < want {
            if self.late() {
                return Err(format!("超过时限还差 {} 个 {item}", want - self.free(item)));
            }
            self.fetch_grave();
            if self.diary.all.deaths > deaths {
                deaths = self.diary.all.deaths;
                self.kit();
            }
            self.tidy()?;
            // 镐挖着挖着会断，断了先补一把。
            let need = self
                .game
                .registry()
                .harvest(block)
                .filter(|r| r.min_tier > 0);
            if let Some(r) = need {
                self.arm(r.kind, r.min_tier, 1)?;
            }
            let from = self.feet();
            let Some(at) = self
                .sense
                .known(&self.game, block, from, 1)
                .first()
                .copied()
            else {
                self.search(block)?;
                continue;
            };
            let had = self.have(item);
            let done = self.reach(at).and_then(|()| self.break_cell(at));
            if let Err(e) = done {
                self.sense.barred.insert([at.x, at.y, at.z]);
                fails += 1;
                if fails > 12 {
                    return Err(format!("十二处 {item} 都拿不到：{e}"));
                }
                continue;
            }
            self.sense
                .clues
                .entry(block)
                .or_default()
                .push([at.x, at.z]);
            self.pick_up(item, had);
        }
        self.dig_more(item, block, want + SPARE);
        Ok(())
    }

    /// 难得跑一趟，矿脉里身边还有就多带些走。挖不成就算了。
    fn dig_more(&mut self, item: &str, block: BlockId, most: u32) {
        let ore = |d: &mw_world::BlockDef| d.name.contains("ore_");
        if !self.game.registry().def(block).is_some_and(ore) {
            return;
        }
        while self.free(item) < most && !self.late() && !self.under_water() {
            let from = self.feet();
            let near = self.sense.known(&self.game, block, from, 1);
            let Some(at) = near.first().copied() else {
                return;
            };
            let rule = self.game.registry().harvest(block);
            let armed = rule.is_none_or(|r| {
                self.best_tool(r.kind)
                    .is_some_and(|(_, t)| t.tier >= r.min_tier)
            });
            if !armed || (crate::path::mid(at) - from).length() > 6.0 {
                return;
            }
            let had = self.have(item);
            if self.reach(at).and_then(|()| self.break_cell(at)).is_err() {
                return;
            }
            self.pick_up(item, had);
        }
    }

    /// 走过去捡刚掉的东西。
    pub fn pick_up(&mut self, item: &str, had: u32) {
        let Ok(id) = self.id(item) else { return };
        for _ in 0..3 {
            if self.have(item) > had {
                return;
            }
            self.settle();
            let Some(at) = self.loose(id) else { return };
            let cell = BlockPos::new(
                at.x.floor() as i32,
                at.y.floor() as i32,
                at.z.floor() as i32,
            );
            let near = move |_: &Bot, p: BlockPos| (mid(p) - at).length() < 1.5;
            if self.go(mid(cell), &near).is_err() {
                self.diary.note(format!("掉落的 {item} 捡不回来"));
                return;
            }
        }
    }

    fn loose(&self, id: ItemId) -> Option<Vec3> {
        let me = self.feet();
        self.game
            .loose_items()
            .filter(|d| d.item == id.0)
            .map(|d| Vec3::from(d.pos))
            .filter(|p| p.distance(me) < 16.0)
            .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
    }
}

/// 站在这一格时眼睛的位置。
pub(crate) fn eye_at(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 1.62, p.z as f32 + 0.5)
}

fn in_reach(p: BlockPos, at: BlockPos) -> bool {
    let below = p.offset([0, -1, 0]);
    eye_at(p).distance(mid(at)) < REACH - 0.6 && key3(p) != key3(at) && key3(below) != key3(at)
}

fn key3(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}
