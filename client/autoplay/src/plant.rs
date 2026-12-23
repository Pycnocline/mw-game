//! 摆方块和用设备：找块空地摆下工作台、熔炉、机器，用完能带走的带走。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::path::mid;
use crate::sources::good_tin;
use glam::Vec3;
use mw_play::casting::CastingEdit;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 设备离得比这近就走过去用，更远就在身边新摆一台。
const NEARBY: f32 = 48.0;
/// 机器贵又要接电，隔得远也走回去用。
const WORTH_A_WALK: f32 = 400.0;

impl Bot {
    /// 附近已经摆好的这种设备。
    pub fn placed(&self, item: &str) -> Option<BlockPos> {
        let block = self.bindings().block_of(self.items.id(item)?)?;
        let me = self.feet();
        let cheap = matches!(
            item,
            "workbench" | "furnace" | "campfire" | "casting_bed" | "bed"
        );
        let most = if cheap { NEARBY } else { WORTH_A_WALK };
        // 走远了没载入的，按记得的来，到了再看还在不在。
        let there = |p: &BlockPos| match self.game.block(*p) {
            Some(b) => b == block,
            None => self
                .placed_as
                .get(&[p.x, p.y, p.z])
                .is_some_and(|k| k == item),
        };
        self.mine
            .iter()
            .map(|p| BlockPos::new(p[0], p[1], p[2]))
            .filter(|p| mid(*p).distance(me) < most && there(p))
            .min_by(|a, b| mid(*a).distance(me).total_cmp(&mid(*b).distance(me)))
    }

    /// 摆下的设备清单，每行一件：物品键和坐标。同一种只记最后还在的那几台。
    pub fn places(&self) -> String {
        const SKIP: [&str; 4] = ["cobble", "dirt", "torch", "bed"];
        self.placed_as
            .iter()
            .filter(|(at, k)| self.mine.contains(*at) && !SKIP.contains(&k.as_str()))
            .map(|([x, y, z], k)| format!("{k} {x} {y} {z}\n"))
            .collect()
    }

    /// 工位被挡得看不见、打不开：当它没了，下回另摆一台。返回是不是这种情况。
    pub(crate) fn write_off(&mut self, why: &str, w: &crate::know::Way) -> bool {
        if !(why.starts_with("看不见") || why.contains("没有打开窗口")) {
            return false;
        }
        let station = w.station().unwrap_or("workbench").to_owned();
        let Some(at) = self.placed(&station) else {
            return false;
        };
        self.diary
            .note(format!("{station} 用不了，另摆一台：{why}"));
        self.mine.remove(&[at.x, at.y, at.z]);
        self.placed_as.remove(&[at.x, at.y, at.z]);
        true
    }

    /// 附近能用的一台设备；没有就做一台摆在身边。
    pub fn station(&mut self, item: &str, depth: u32) -> Result<BlockPos, Stuck> {
        if let Some(at) = self.placed(item) {
            return Ok(at);
        }
        let id = self.id(item)?;
        self.bindings()
            .block_of(id)
            .ok_or_else(|| format!("{item} 摆不下去"))?;
        self.obtain(item, 1, depth + 1)?;
        self.set_near(item)
    }

    /// 在身边找个空格把 `item` 摆下，返回位置。
    pub fn set_near(&mut self, item: &str) -> Result<BlockPos, Stuck> {
        let mut why = String::new();
        for round in 0..4 {
            let me = self.cell();
            let mut spots = Vec::new();
            for x in -3i32..=3 {
                for z in -3i32..=3 {
                    for y in -1..=1 {
                        let p = me.offset([x, y, z]);
                        let open = !self.is_solid(p) && !self.is_solid(p.offset([0, 1, 0]));
                        let dry = !self.wet(p) && !self.name(p).is_empty();
                        if x.abs().max(z.abs()) >= 1
                            && (item != "bed" || self.roomy(p, x, z))
                            && !self.shades(p)
                            && open
                            && dry
                            && self.is_solid(p.offset([0, -1, 0]))
                        {
                            spots.push((x * x + z * z + y * y, p));
                        }
                    }
                }
            }
            spots.sort_by_key(|s| (s.0, s.1.x, s.1.y, s.1.z));
            for (_, p) in spots.into_iter().take(8) {
                match self.place_at(item, p) {
                    Ok(()) => return Ok(p),
                    Err(e) => why = e,
                }
            }
            // 太挤：往旁边挖一个小室。
            let side = me.offset([[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]][round]);
            for p in [side.offset([0, 1, 0]), side] {
                if self.is_solid(p) {
                    let _ = self.break_cell(p);
                }
            }
        }
        Err(format!("身边没有地方摆 {item}：{why}"))
    }

    /// 把 `item` 摆在 `at`，贴着已有的某个面。
    pub fn place_at(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Hands);
        let out = self.place_inner(item, at);
        self.diary.doing = was;
        out
    }

    /// 把 `item` 摆到 `at`，摆不成就换个站位再试。
    pub(crate) fn place_firmly(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let mut tried = Vec::new();
        let mut why = String::new();
        for _ in 0..5 {
            self.reach_to_place_but(at, &tried)?;
            match self.place_at(item, at) {
                Ok(()) => return Ok(()),
                Err(e) => why = e,
            }
            tried.push(self.cell());
        }
        Err(why)
    }

    fn place_inner(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        // 草和花占着格子会挡住准星，先拔掉。
        let here = self.name(at);
        if !self.is_solid(at) && !here.ends_with(":air") && !self.wet(at) && !here.is_empty() {
            self.break_cell(at)?;
        }
        self.weed(at)?;
        self.hold(item)?;
        let old = self.game.block(at);
        for d in crate::sense::SIDES {
            let base = at.offset(d);
            if !self.is_solid(base) {
                continue;
            }
            let n = Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32);
            let point = mid(at) + n * 0.52;
            let dir = (point - self.eye()).normalize_or_zero();
            if self.game.pick_far(self.eye(), dir, 5.0) != Some([base.x, base.y, base.z]) {
                continue;
            }
            // 视线要落在朝着 `at` 的那一面上。
            if dir.dot(n) <= 0.05 {
                continue;
            }
            self.aim(point);
            for _ in 0..3 {
                let mouse_delta = self.turn_to(point).0;
                let mut input = FrameInput {
                    mouse_delta,
                    use_pressed: true,
                    ..FrameInput::default()
                };
                input.movement.sneak = true;
                self.tick(input);
                self.settle();
                // 流水退走也会让这格变样，要真放上了东西才算。
                let now = self.name(at);
                let filled = self.is_solid(at) || !(now.ends_with(":air") || self.wet(at));
                if filled && self.game.block(at) != old {
                    self.mine.insert([at.x, at.y, at.z]);
                    self.placed_as.insert([at.x, at.y, at.z], item.to_owned());
                    if self.diary.loud {
                        eprintln!("    摆下 {item} {at:?} 成 {}", self.name(at));
                    }
                    self.book.own(&self.items, item);
                    return Ok(());
                }
            }
        }
        Err(format!("{item} 摆不到 {},{},{}", at.x, at.y, at.z))
    }

    /// 自己站在草丛里时，草会挡住朝下的准星，先拔掉。
    fn weed(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let point = mid(at) - Vec3::Y * 0.52;
        for _ in 0..4 {
            let dir = (point - self.eye()).normalize_or_zero();
            let Some([x, y, z]) = self.game.pick_far(self.eye(), dir, 5.0) else {
                return Ok(());
            };
            let hit = BlockPos::new(x, y, z);
            if self.is_solid(hit) || self.mine.contains(&[x, y, z]) {
                return Ok(());
            }
            self.break_cell(hit)?;
        }
        Ok(())
    }

    /// 砂床浇一炉第 `layout` 套铸件，旁边要有篝火。
    pub(crate) fn cast(&mut self, layout: usize, depth: u32) -> Result<(), Stuck> {
        let bed = self.station("casting_bed", depth)?;
        let ring = (-1..=1).flat_map(|x| (-1..=1).map(move |z| [x, 0, z]));
        let spots: Vec<BlockPos> = ring.map(|d| bed.offset(d)).collect();
        if !spots.iter().any(|p| self.name(*p).contains("campfire")) {
            self.obtain("campfire", 1, depth + 1)?;
            if !self.light_beside(bed, &spots)? {
                // 拆下来，下次换个地方摆。
                self.uproot(bed, "casting_bed")?;
                let from = self.feet();
                let far = move |_: &Bot, p| mid(p).distance(from) > 6.0;
                self.go(from + Vec3::X * 9.0, &far)?;
                return match depth < 20 {
                    true => self.cast(layout, depth + 10),
                    false => Err("砂床旁边摆不下篝火".into()),
                };
            }
        }
        self.open(bed, |_| true)?;
        self.game
            .take_casting_request()
            .ok_or("右键砂床没有打开窗口")?;
        self.carve(bed, layout)?;
        let poured = self.with_survival(|g, s| g.pour_casting(bed, s));
        self.diary.all.clicks += 1;
        self.wait(3.0);
        match poured {
            Ok(p) if p.done() => Ok(()),
            Ok(p) => Err(format!("没铸成：灌到 {:?}，成色 {:?}", p.filled, p.alloy)),
            Err(e) => Err(format!("开不了炉：{e:?}")),
        }
    }

    /// 在砂床边上摆篝火：先挑空着的格，都不行就挖开一格或垫平一格再摆。
    fn light_beside(&mut self, bed: BlockPos, spots: &[BlockPos]) -> Result<bool, Stuck> {
        for dig in [false, true] {
            for p in spots.iter().copied().filter(|p| *p != bed) {
                self.face(bed)?;
                if self.mine.contains(&[p.x, p.y, p.z]) || self.cell() == p {
                    continue;
                }
                if dig && self.is_solid(p) && self.break_cell(p).is_err() {
                    continue;
                }
                let under = p.offset([0, -1, 0]);
                if dig && !self.is_solid(under) {
                    let Ok(block) = self.filler() else { continue };
                    if self.place_at(block, under).is_err() {
                        continue;
                    }
                }
                if !self.is_solid(p) && self.place_at("campfire", p).is_ok() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// 挖槽：学会了就照手艺簿，没学会按铸模现找一套短槽。
    fn carve(&mut self, bed: BlockPos, layout: usize) -> Result<(), Stuck> {
        self.game.edit_casting(bed, CastingEdit::Layout(layout));
        self.game
            .edit_casting(bed, CastingEdit::Tin(good_tin(layout)));
        self.diary.all.clicks += 1 + u64::from(good_tin(layout));
        if self.game.casting_learned(layout) {
            self.game.edit_casting(bed, CastingEdit::Recall);
            self.diary.all.clicks += 1;
            self.wait(0.5);
            return Ok(());
        }
        let cells = crate::mold::channels(layout).ok_or("想不出能灌满的槽")?;
        for c in cells {
            self.game.edit_casting(bed, CastingEdit::Dig(c, true));
            self.diary.all.clicks += 1;
            self.wait(0.15);
        }
        Ok(())
    }
}
