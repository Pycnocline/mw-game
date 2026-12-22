//! 风机：挨着一台机器就能带动它，但头顶不能有东西，一架只带一台。

use crate::bot::{Bot, Stuck};
use crate::gather::eye_at;
use crate::path::mid;
use mw_world::BlockPos;

/// 至少往上看多少格才算露天。
const SKY: i32 = 48;
/// 山顶不会高过这里，在矿洞里要一直看到这个高度。
const PEAK: i32 = 160;
/// 低于这里多半在地下，没载入的格子不能当空的。
const GROUND: i32 = 60;

impl Bot {
    /// 头顶一直到天上都是空的。地面以上没载入的、风机自己占着的都当空的。
    pub(crate) fn open_sky(&self, p: BlockPos) -> bool {
        (1..=SKY.max(PEAK - p.y)).all(|y| {
            let name = self.name(p.offset([0, y, 0]));
            (name.is_empty() && p.y + y > GROUND)
                || name.ends_with(":air")
                || name.starts_with("base:body_")
        })
    }

    /// 这一档机器能不能由风机带，风机又比发电机好做。
    pub(crate) fn windy(&self, station: &str) -> bool {
        let late = (2..=9).any(|t| station.ends_with(&format!("_t{t}")));
        !late && self.book.cost("wind_hub") < self.book.cost("generator")
    }

    /// 机器边上已经有一架转得起来、又没挨着别的机器的风机。
    pub(crate) fn has_wind(&self, at: BlockPos) -> bool {
        const PLAIN: [&str; 7] = [
            "workbench",
            "furnace",
            "chest",
            "bed",
            "torch",
            "campfire",
            "cobble",
        ];
        let machine = |p: &BlockPos| {
            let set = self.placed_as.get(&[p.x, p.y, p.z]);
            set.is_some_and(|k| !PLAIN.contains(&k.as_str()) && !self.name(*p).ends_with(":air"))
        };
        crate::power::FLAT.iter().any(|d| {
            let p = at.offset(*d);
            let mine = crate::power::FLAT.iter().map(|d| p.offset(*d));
            self.name(p).ends_with(":wind_hub")
                && self.open_sky(p)
                && mine.filter(|q| *q != at).all(|q| !machine(&q))
        })
    }

    /// 在 `p` 摆东西会挡住下面哪架风机，或者挨着风机抢走它的动力。
    pub(crate) fn shades(&self, p: BlockPos) -> bool {
        let hub = |q| self.name(q).ends_with(":wind_hub");
        (1..=16).any(|y| hub(p.offset([0, -y, 0])))
            || crate::power::FLAT.iter().any(|d| hub(p.offset(*d)))
    }

    /// 能立风机的格：空着、露天，而且不挨着别的机器。
    pub(crate) fn takes_wind(&self, p: BlockPos, machine: BlockPos) -> bool {
        let alone = crate::power::FLAT.iter().all(|d| {
            let q = p.offset(*d);
            q == machine || !self.mine.contains(&[q.x, q.y, q.z])
        });
        alone && self.stands(p) && self.open_sky(p)
    }

    /// 走到露天、身边摆得下机器和风机的地方。
    pub(crate) fn seek_yard(&mut self) -> Result<(), Stuck> {
        let me = self.cell();
        let up = mid(BlockPos::new(me.x, me.y.max(68), me.z));
        self.go(up, &|bot, p| {
            !bot.wet(p)
                && crate::power::FLAT.iter().any(|d| {
                    let [a, b] = [2, 3].map(|n| p.offset([d[0] * n, 0, d[2] * n]));
                    let far = eye_at(p).distance(mid(b)) < 4.2;
                    far && bot.stands(a) && bot.takes_wind(b, a)
                })
                && bot.open_sky(p)
        })
    }

    /// 在机器边上立一架风机。
    pub(crate) fn add_wind(&mut self, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        self.obtain("wind_hub", 1, depth + 1)?;
        self.face(at)?;
        for p in crate::power::FLAT.map(|d| at.offset(d)) {
            if self.takes_wind(p, at)
                && self.reach_to_place(p).is_ok()
                && self.place_at("wind_hub", p).is_ok()
            {
                return Ok(());
            }
        }
        Err(format!("{} 旁边没有露天的地方立风机", self.name(at)))
    }

    /// 摆在立不了风机的地方的机器，拆下来带走重摆。
    pub(crate) fn uproot(&mut self, at: BlockPos, station: &str) -> Result<(), Stuck> {
        let around: Vec<String> = crate::power::FLAT
            .iter()
            .map(|d| at.offset(*d))
            .map(|p| format!("{} 露天 {}", self.name(p), self.open_sky(p)))
            .collect();
        self.diary
            .note(format!("拆走 {station} 重摆，四周：{around:?}"));
        let had = self.have(station);
        self.reach(at)?;
        self.break_cell(at)?;
        self.mine.remove(&[at.x, at.y, at.z]);
        self.placed_as.remove(&[at.x, at.y, at.z]);
        self.pick_up(station, had);
        Ok(())
    }
}
