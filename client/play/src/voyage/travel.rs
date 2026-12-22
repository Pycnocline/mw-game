//! 右键远行舱控制台起航，右键返航信标回家。
//!
//! 起航时一次付清往返燃料。第一次到外域先找落脚点，站稳后在旁边放下返航信标；
//! 以后每次都落在信标旁。联机暂不支持。

use crate::dimension_travel::{DimensionTransfer, Landing};
use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use glam::Vec3;
use mw_player::FrameInput;
use mw_voyage::capsule::{self, Ship, BEACON};
use mw_voyage::structures::CARGO_CONSOLE;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::DimensionId;

/// 找返航信标空位时的水平偏移，按顺序试。
const BEACON_SPOTS: [[i32; 2]; 8] = [
    [2, 0],
    [-2, 0],
    [0, 2],
    [0, -2],
    [2, 2],
    [-2, -2],
    [1, 0],
    [0, 1],
];
/// 提示最近钨矿床的搜索半径，格。
const SEARCH: i64 = 640;

/// 每帧调用：放下到期的信标，处理右键。
pub(crate) fn voyage(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    if game.remote_edits.is_some() {
        return;
    }
    game.place_due_beacon(&mut out.notices);
    let sneaking = game.player().body.crouching;
    let Some(hit) = out.target.filter(|_| input.use_pressed && !sneaking) else {
        return;
    };
    let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
    let Some(name) = game.block_name(at) else {
        return;
    };
    let result = if name == BEACON {
        game.fly_home()
    } else if let Some(ship) = Ship::of_console(&name) {
        game.launch(ship, at, survival)
    } else if name == CARGO_CONSOLE {
        game.open_port(at)
    } else {
        return;
    };
    match result {
        Ok(note) | Err(note) => out.notices.push(note),
    }
}

impl VoxelGame {
    pub(crate) fn block_name(&self, at: BlockPos) -> Option<String> {
        self.block(at)
            .and_then(|b| self.registry().def(b))
            .map(|d| d.name.clone())
    }

    /// 从 `console` 起航。失败时不扣燃料、不动玩家，返回给玩家看的话。
    pub(crate) fn launch(
        &mut self,
        ship: Ship,
        console: BlockPos,
        survival: &mut Survival<'_>,
    ) -> Result<String, String> {
        // 在外域按下自己搭的控制台，当返航用。
        if !self.active_dimension().is_main() {
            return self.fly_home();
        }
        self.check_parts(capsule::layout(), console, "play.voyage.missing")?;
        let target = DimensionId::parse(ship.dimension)?;
        let fuel = self.fuel_bill(ship.fuel(), survival)?;
        self.dim.voyage.site = Some([console.x, console.y, console.z]);
        self.travel(DimensionTransfer {
            target,
            landing: Landing::Spawn,
        })?;
        // 去过就落在信标旁（传送会取消找落脚点）。
        if let Some([x, y, z]) = self.dim.voyage.site {
            self.teleport(Vec3::new(x as f32 + 1.5, y as f32, z as f32 + 0.5));
        }
        if self.dim.voyage.site.is_none() {
            self.dim.voyage.beacon_due = true;
        }
        for (item, count) in fuel {
            survival.inv.inv.remove(item, count);
        }
        Ok(tr_args(
            "play.voyage.launched",
            &[("fuel", &ship.fuel().to_string())],
        ))
    }

    /// 结构没搭全时返回缺什么。
    pub(crate) fn check_parts(
        &self,
        parts: Vec<([i32; 3], &'static str)>,
        at: BlockPos,
        message: &str,
    ) -> Result<(), String> {
        let gaps = capsule::missing(parts, |o, name| {
            self.block_name(at.offset(o)).as_deref() == Some(name)
        });
        if gaps.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = gaps
            .iter()
            .map(|(name, n)| {
                let key = name.trim_start_matches("base:");
                format!("{} ×{n}", tr(&format!("item.{key}")))
            })
            .collect();
        Err(tr_args(message, &[("list", &list.join("、"))]))
    }

    /// 回到本土起航的控制台旁。返航燃料出发时已经付过。
    pub(crate) fn fly_home(&mut self) -> Result<String, String> {
        if self.active_dimension().is_main() {
            return Err(tr("play.voyage.already_home"));
        }
        self.travel(DimensionTransfer {
            target: DimensionId::main(),
            landing: Landing::Remembered,
        })?;
        if let Some([x, y, z]) = self.dim.voyage.site {
            self.teleport(Vec3::new(x as f32 + 2.5, y as f32, z as f32 + 0.5));
        }
        Ok(tr("play.voyage.home"))
    }

    /// 要从背包扣的燃料。创造模式不扣。
    fn fuel_bill(
        &self,
        need: u64,
        survival: &Survival<'_>,
    ) -> Result<Vec<(mw_items::ItemId, u32)>, String> {
        if survival.mode == Mode::Creative {
            return Ok(Vec::new());
        }
        let have = |key: &str| {
            let id = survival.items.id(key);
            (id, id.map_or(0, |id| survival.inv.inv.count(id)))
        };
        let ((coke, coke_n), (coal, coal_n)) = (have("coke"), have("coal"));
        let (a, b) = capsule::pay(need, coke_n, coal_n)
            .ok_or_else(|| tr_args("play.voyage.no_fuel", &[("fuel", &need.to_string())]))?;
        Ok([(coke, a), (coal, b)]
            .into_iter()
            .filter_map(|(id, n)| Some((id?, n)).filter(|_| n > 0))
            .collect())
    }

    /// 刚到外域且已经站稳时，在旁边放下返航信标。
    pub(crate) fn place_due_beacon(&mut self, notices: &mut Vec<String>) {
        if !self.dim.voyage.beacon_due || self.arriving() {
            return;
        }
        let p = self.player().body.pos;
        let feet = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
        let Some(beacon) = self.registry().lookup(BEACON) else {
            return;
        };
        let free = BEACON_SPOTS.iter().find_map(|&[x, z]| {
            let at = feet.offset([x, 0, z]);
            let open = |b| b == AIR || !self.registry().is_solid(b);
            self.block(at).filter(|&b| open(b)).map(|_| at)
        });
        let Some(at) = free else {
            return;
        };
        self.set_block(at, beacon);
        self.dim.voyage.site = Some([at.x, at.y, at.z]);
        self.dim.voyage.beacon_due = false;
        if let Some(note) = self.ore_bearing(at) {
            notices.push(note);
        }
    }

    /// 最近钨矿床的方向和距离。
    fn ore_bearing(&self, from: BlockPos) -> Option<String> {
        let id = self.active_dimension();
        let seed = mw_worldgen::dimension::derive_seed(self.seed(), id);
        let palette = mw_worldgen::Palette::register(&mut mw_world::Registry::new()).ok()?;
        let gen = mw_voyage::far_world(seed, palette).ok()?;
        let (x, z) = (i64::from(from.x), i64::from(from.z));
        let (ox, oz) = mw_voyage::nearest_tungsten(&gen, x, z, SEARCH)?;
        let (dx, dz) = ((ox - x) as f64, (oz - z) as f64);
        // 北是 -Z，东是 +X；八个方向各占 45 度。
        const DIRS: [&str; 8] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
        let turn = dx.atan2(-dz) / std::f64::consts::TAU;
        let dir = DIRS[((turn * 8.0).round().rem_euclid(8.0)) as usize];
        Some(tr_args(
            "play.voyage.ore",
            &[
                ("dir", &tr(&format!("play.voyage.dir.{dir}"))),
                ("dist", &(dx.hypot(dz).round() as i64).to_string()),
                ("x", &ox.to_string()),
                ("z", &oz.to_string()),
            ],
        ))
    }
}
