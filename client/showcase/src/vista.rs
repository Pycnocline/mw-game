//! 光影验收景观：在 [`Vista`] 的地形上摆房屋、灯和家具，存成可直接载入的存档。
//!
//! 坐标用景观的本地坐标：`u` 向右，`v` 向前，原点是机位。

use crate::ctx;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::{vista::VISTA_SEA, Vista};
use std::ops::RangeInclusive;
use std::path::Path;

type Span = RangeInclusive<i64>;

/// 玩家离要放的方块超过这么多格就先走过去，免得等不到区块。
const NEAR: i32 = 20;
/// 竖直方向只加载上下各一个区块，人又站得比落点高，留得更紧。
const NEAR_UP: i32 = 8;

struct Site<'a> {
    vista: Vista,
    game: &'a mut VoxelGame,
    here: BlockPos,
}

impl Site<'_> {
    fn put(&mut self, u: i64, y: i64, v: i64, name: &str) -> Result<(), String> {
        let (x, z) = self.vista.to_world(u, v);
        self.put_world(BlockPos::new(x as i32, y as i32, z as i32), name)
    }

    fn put_world(&mut self, at: BlockPos, name: &str) -> Result<(), String> {
        let far = |a: i32, b: i32, most: i32| (a - b).abs() > most;
        let h = self.here;
        if far(at.x, h.x, NEAR) || far(at.y, h.y, NEAR_UP) || far(at.z, h.z, NEAR) {
            ctx::goto(self.game, at)?;
            self.here = at;
        }
        let id = self
            .game
            .registry()
            .lookup(&format!("base:{name}"))
            .ok_or_else(|| format!("没有方块 base:{name}"))?;
        ctx::put(self.game, at, id)
    }

    fn fill(&mut self, us: Span, ys: Span, vs: Span, name: &str) -> Result<(), String> {
        for v in vs {
            for u in us.clone() {
                for y in ys.clone() {
                    self.put(u, y, v, name)?;
                }
            }
        }
        Ok(())
    }

    /// 一间坡顶小屋，屋脊沿 `v`；`us`、`vs` 是墙的外沿，`floor` 是地板所在格，`high` 是墙高。
    /// 墙脚一圈石头，四角立柱，墙面用 `wall` 砌，开窗。
    fn house(
        &mut self,
        us: Span,
        vs: Span,
        (floor, high): (i64, i64),
        wall: &str,
    ) -> Result<(), String> {
        let (u0, u1, v0, v1) = (*us.start(), *us.end(), *vs.start(), *vs.end());
        let top = floor + high;
        self.fill(us.clone(), floor - 3..=floor, vs.clone(), "cobble")?;
        for v in vs {
            for u in us.clone() {
                let (side, end) = (u == u0 || u == u1, v == v0 || v == v1);
                for y in floor + 1..=top {
                    let middle = y == floor + 2 || y == floor + 3;
                    let window = middle
                        && ((side && (v - v0) % 4 == 2 && v < v1 - 1)
                            || (end && (u - u0) % 4 == 2 && u < u1 - 1));
                    let name = match (side, end) {
                        (true, true) => "log",
                        (false, false) => "air",
                        _ if y == floor + 1 => "cobble",
                        _ if window => "glass",
                        _ => wall,
                    };
                    self.put(u, y, v, name)?;
                }
            }
        }
        // 每升一格收进一格，屋檐四面各挑出一格。
        for step in 0..=(u1 - u0) / 2 + 1 {
            let (a, b, y) = (u0 - 1 + step, u1 + 1 - step, top + step);
            for v in v0 - 1..=v1 + 1 {
                self.put(a, y, v, "planks")?;
                self.put(b, y, v, "planks")?;
                let gable = v == v0 || v == v1;
                if gable && step > 0 {
                    for u in a + 1..b {
                        self.put(u, y, v, wall)?;
                    }
                }
            }
        }
        // 屋里点一盏灯，傍晚能看见窗里的暖光。
        self.put((u0 + u1) / 2, floor + 1, (v0 + v1) / 2, "vault_lamp_lit")
    }

    fn lamp_room(&mut self) -> Result<(), String> {
        let floor = self.vista.ground(0, 0);
        self.fill(-7..=6, floor..=floor, -6..=10, "planks")?;
        self.fill(-7..=6, floor + 1..=floor + 1, 7..=10, "air")?;
        self.fill(-7..=6, floor + 1..=floor + 4, -6..=6, "log")?;
        self.fill(-6..=5, floor + 1..=floor + 4, -5..=4, "air")?;
        self.fill(-7..=6, floor + 5..=floor + 5, -6..=6, "planks")?;
        // 门洞两格厚，右上角缺一块，不是规整的方框。
        self.fill(-2..=1, floor + 1..=floor + 4, 5..=6, "air")?;
        self.put(1, floor + 4, 5, "planks")?;
        self.fill(-7..=6, floor + 1..=floor + 1, 10..=10, "fence_wood")?;
        self.put(-1, floor + 1, 3, "stool")?;
        // 灯挂在屋檐外的柱子上，只斜着扫到门洞，屋顶和屋里都暗。
        self.fill(-3..=-3, floor + 1..=floor + 4, 7..=7, "log")?;
        self.put(-2, floor + 3, 7, "torch_south")
    }

    fn lantern_pond(&mut self) -> Result<(), String> {
        let shore = VISTA_SEA + 2;
        self.put(-1, shore - 1, 7, "cobble")?;
        self.put(-1, shore, 7, "lantern")?;
        for (u, v, name) in [
            (-6, 8, "flower_red"),
            (-5, 9, "flower_red"),
            (-3, 7, "flower_red"),
            (-2, 7, "bloom_white"),
            (1, 9, "flower_red"),
            (0, 10, "flower_red"),
        ] {
            self.put(u, shore - 1, v, "grass")?;
            self.put(u, shore, v, name)?;
        }
        Ok(())
    }

    fn golden_village(&mut self) -> Result<(), String> {
        let ground = self.vista.ground(0, 0);
        // 土黄色的砂岩墙，哑光：低太阳直照也不会反光烧白。
        self.house(-15..=-6, 5..=14, (ground, 5), "sandstone")?;
        let far = self.vista.ground(9, 26);
        self.house(6..=12, 23..=29, (far, 3), "sandstone")?;
        for (u, name) in [
            (-3, "flower_red"),
            (-2, "flower_yellow"),
            (-1, "flower_orange"),
        ] {
            // 花槽：四周木板围着一格土。
            self.fill(u..=u, ground + 1..=ground + 1, 4..=4, "grass")?;
            self.put(u, ground + 1, 3, "fence_wood")?;
            self.put(u, ground + 2, 4, name)?;
        }
        Ok(())
    }

    fn rain_valley(&mut self) -> Result<(), String> {
        for (u, v) in [
            (1, 2),
            (2, 2),
            (2, 3),
            (-1, 3),
            (-2, 4),
            (3, 4),
            (-1, 5),
            (0, 6),
        ] {
            let y = self.vista.ground(u, v);
            self.put(u, y + 1, v, "flower_violet")?;
        }
        Ok(())
    }

    fn dawn_meadow(&mut self) -> Result<(), String> {
        for (u, v) in [(0, 5), (6, 5)] {
            let y = self.vista.ground(u, v) + 1;
            self.put(u, y, v, "bed")?;
            let (x, z) = self.vista.to_world(u, v);
            self.put_world(BlockPos::new(x as i32, y as i32, z as i32 + 1), "bed_head")?;
        }
        Ok(())
    }

    fn misty_river(&mut self) -> Result<(), String> {
        for (us, vs, high) in [
            (16..=23, 20..=28, 5),
            (29..=35, 20..=27, 4),
            (-11..=-7, 20..=24, 3),
        ] {
            let floor = self.vista.ground((us.start() + us.end()) / 2, *vs.start());
            self.house(us, vs, (floor, high), "marble")?;
        }
        Ok(())
    }

    fn furnish(&mut self) -> Result<(), String> {
        match self.vista {
            Vista::LampRoom => self.lamp_room(),
            Vista::LanternPond => self.lantern_pond(),
            Vista::GoldenVillage => self.golden_village(),
            Vista::RainValley => self.rain_valley(),
            Vista::DawnMeadow => self.dawn_meadow(),
            Vista::MistyRiver => self.misty_river(),
            Vista::RedHeadland | Vista::MoonCove => Ok(()),
        }
    }
}

/// 在 `dir` 里生成一处景观的存档，时刻和天气已拨好，玩家站在机位上。
pub fn build(vista: Vista, dir: &Path) -> Result<(), String> {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        &vista.preset(),
    )?;
    ctx::hover(&mut game);
    let view = vista.view();
    let start = BlockPos::new(0, view.eye[1] as i32, 0);
    ctx::goto(&mut game, start)?;
    let mut site = Site {
        vista,
        game: &mut game,
        here: start,
    };
    site.furnish()?;
    ctx::goto(&mut game, start)?;
    game.teleport(glam::Vec3::new(0.5, vista.ground(0, 0) as f32 + 1.05, 0.5));
    game.set_time_hours(view.hours);
    game.set_weather(view.weather)?;
    game.save()
}

/// 在 `out` 下为每处选中的景观各建一个存档目录；`which` 是标识或 `all`，`campus-` 开头的交给 [`crate::campus`]。
pub fn build_named(which: &str, out: &Path) -> Result<(), String> {
    if let Some(site) = which.strip_prefix("campus-") {
        return crate::campus::build_named(site, out);
    }
    let list: Vec<Vista> = Vista::ALL
        .into_iter()
        .filter(|v| which == "all" || v.slug() == which)
        .collect();
    if list.is_empty() {
        let names = Vista::ALL.map(Vista::slug).join("、");
        return Err(format!("没有景观 {which}，可选：all、{names}"));
    }
    for v in list {
        let dir = out.join(v.slug());
        if dir.exists() {
            return Err(format!("{} 已存在，请换个目录", dir.display()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        build(v, &dir)?;
        println!("ok 景观 {}", dir.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每处景观都摆得出来，重新打开后预设认得、机位那一格没被挡住。
    #[test]
    fn every_vista_builds_and_reopens() {
        let root = std::env::temp_dir().join(format!("mw-vista-{}", std::process::id()));
        build_named("all", &root).unwrap();
        for v in Vista::ALL {
            let dir = root.join(v.slug());
            let cfg = StreamConfig {
                radius_h: 1,
                radius_v: 1,
                threads: 2,
                ..StreamConfig::default()
            };
            let mut game = VoxelGame::open_with(&Models::default(), Some(dir), 1, cfg).unwrap();
            let [x, y, z] = v.view().eye.map(|c| c.floor() as i32);
            let eye = BlockPos::new(x, y, z);
            ctx::wait_loaded(&mut game, eye).unwrap();
            assert_eq!(game.block(eye), Some(mw_world::AIR), "{}", v.slug());
        }
        assert!(build_named("nowhere", &root).is_err());
        assert!(build_named("all", &root).is_err(), "不能盖掉已有存档");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
