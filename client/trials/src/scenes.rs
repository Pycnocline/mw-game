//! 超平坦地面上的场景。坐标以出生点为原点，`-z` 是北，也就是进场时面朝的方向。

mod voyage;
pub(crate) use voyage::voyage;

use glam::Vec3;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, put, settle, wait_loaded};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;
use std::ops::RangeInclusive;

/// 地面最上面一层实心方块的 y。
const GROUND: i32 = FLAT_SURFACE as i32;
/// 熔星炉控制器相对炉底的高度。
const FORGE_HEIGHT: i32 = 111;
/// 地不平时载具最多往上抬多少格。
const LIFT: i32 = 16;

pub(crate) fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, GROUND + y, z)
}

pub(crate) fn id(game: &VoxelGame, name: &str) -> Result<BlockId, String> {
    let full = format!("base:{name}");
    let found = game.registry().lookup(&full);
    found.ok_or_else(|| format!("没有方块 {full}"))
}

pub(crate) fn fill(
    game: &mut VoxelGame,
    xs: RangeInclusive<i32>,
    ys: RangeInclusive<i32>,
    zs: RangeInclusive<i32>,
    name: &str,
) -> Result<(), String> {
    let block = id(game, name)?;
    for x in xs {
        for z in zs.clone() {
            for y in ys.clone() {
                reach(game, at(x, y, z))?;
                put(game, at(x, y, z), block)?;
            }
        }
    }
    Ok(())
}

/// 目标区块没载入就先飞过去，离得远的地方不会自己流进来。
fn reach(game: &mut VoxelGame, at: BlockPos) -> Result<(), String> {
    if game.block(at).is_none() {
        goto(game, at)?;
    }
    Ok(())
}

/// 把玩家放到地面上的 `(x, z)`。
pub(crate) fn stand(game: &mut VoxelGame, x: i32, z: i32) -> Result<(), String> {
    goto(game, at(x, 1, z))?;
    let feet = Vec3::new(x as f32 + 0.5, GROUND as f32 + 1.05, z as f32 + 0.5);
    game.teleport(feet);
    settle(game, 10);
    Ok(())
}

/// 载具连同抬高余量占到的范围都载入才搭得下来。区块是后台陆续到的，逐块等。
/// 水平和竖直都按区块边长取点，最长的飞艇前后各伸出十几格、高近二十格；
/// 再往上超出竖直视距的区块永远不会到。
fn wait_around(game: &mut VoxelGame, x: i32, z: i32) -> Result<(), String> {
    for dx in (-16..=16).step_by(8) {
        for dz in (-16..=16).step_by(8) {
            for up in (0..=24).step_by(8) {
                wait_loaded(game, at(x + dx, up, z + dz))?;
            }
        }
    }
    Ok(())
}

/// 看全局光照：白房间左红墙右绿墙，屋顶开一条天窗，后墙的门通进拐弯的石洞。
pub(crate) fn global_light(game: &mut VoxelGame) -> Result<(), String> {
    // 房间里面宽 11、深 13、高 5，朝南留门。
    fill(game, -6..=6, 0..=0, -13..=1, "cloth_white")?;
    fill(game, -6..=6, 6..=6, -13..=1, "cloth_white")?;
    fill(game, -6..=6, 1..=5, -13..=-13, "cloth_white")?;
    fill(game, -6..=6, 1..=5, 1..=1, "cloth_white")?;
    fill(game, -6..=-6, 1..=5, -12..=0, "cloth_red")?;
    fill(game, 6..=6, 1..=5, -12..=0, "cloth_green")?;
    fill(game, 0..=0, 1..=3, -9..=-9, "cloth_white")?;
    fill(game, -4..=4, 6..=6, -7..=-5, "air")?;
    fill(game, -1..=1, 1..=3, 1..=1, "air")?;
    // 石洞：从后墙往北，再向东拐，深处没有灯。
    fill(game, -6..=10, 1..=5, -30..=-14, "stone")?;
    fill(game, -4..=-2, 1..=3, -26..=-13, "air")?;
    fill(game, -1..=7, 1..=3, -26..=-24, "air")?;
    stand(game, 0, -1)
}

/// 车、飞艇、飞机停在地上，船停在水池里。
pub(crate) fn vehicles(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 各停各的，前面都空着。跑道用天然石头铺，和地面一样不会被当成载具的一部分。
    fill(game, -52..=-34, -1..=0, -34..=-10, "water")?;
    fill(game, 37..=43, 0..=0, -110..=-4, "stone")?;
    let parked = [
        ("car", -14, -14),
        ("boat", -43, -19),
        ("airship", 6, -44),
        ("plane", 40, -14),
    ];
    for (kind, x, z) in parked {
        goto(game, at(x, 4, z))?;
        wait_around(game, x, z)?;
        let mut built = Err(String::new());
        for up in 1..=LIFT {
            built = game.build_vehicle(kind, at(x, up, z));
            if built.is_ok() {
                break;
            }
        }
        built.map_err(|e| format!("{kind}：{e}"))?;
        settle(game, 5);
    }
    stand(game, -2, 0)
}

/// 一间石屋，屋里屋外都埋着炸药。
pub(crate) fn blast(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    fill(game, -6..=6, 1..=6, -22..=-12, "cobble")?;
    fill(game, -5..=5, 1..=5, -21..=-13, "air")?;
    fill(game, -1..=1, 1..=3, -12..=-12, "air")?;
    fill(game, -4..=-3, 3..=4, -12..=-12, "glass")?;
    fill(game, 3..=4, 3..=4, -12..=-12, "glass")?;
    fill(game, -6..=6, 7..=7, -22..=-12, "planks")?;
    fill(game, -2..=2, 1..=2, -19..=-17, "tnt")?;
    // 屋外单独一块，点它看连锁之前的单个爆炸。
    fill(game, 8..=8, 1..=1, -8..=-8, "tnt")?;
    stand(game, 0, 0)
}

/// 指挥台、工程仓和一块高低不平的地。
pub(crate) fn console(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    fill(game, -16..=-6, 1..=2, -24..=-14, "dirt")?;
    fill(game, -13..=-9, 3..=4, -21..=-17, "dirt")?;
    fill(game, 6..=16, -2..=0, -24..=-14, "air")?;
    fill(game, 0..=0, 1..=1, -3..=-3, "command_post")?;
    fill(game, 3..=3, 1..=1, -3..=-3, "work_depot")?;
    stand(game, 0, 0)
}

/// 只放一个熔星炉控制器在它该在的高度，玩家飞在旁边，一键搭建由玩家自己点。
pub(crate) fn forge(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    let core = at(0, 1 + FORGE_HEIGHT, -50);
    goto(game, core)?;
    let block = id(game, "star_forge_core_controller")?;
    put(game, core, block)?;
    settle(game, 10);
    game.teleport(Vec3::new(
        core.x as f32 + 0.5,
        core.y as f32,
        core.z as f32 + 3.5,
    ));
    wait_loaded(game, core)?;
    settle(game, 5);
    Ok(())
}

/// 双塔天桥。进场站在南面空地上抬头看，往前走进左边的塔就是升降台。
pub(crate) fn sky_towers(game: &mut VoxelGame) -> Result<(), String> {
    mw_showcase::sky_towers::build(game)?;
    stand(game, -52, 120)
}

/// 核电站样板厂区，灌好料正在发电。
pub(crate) fn nuclear(game: &mut VoxelGame) -> Result<(), String> {
    let report = mw_showcase::nuclear::build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let [x, y, z] = report.center;
    let gate = BlockPos::new(x, y + 6, z);
    mw_showcase::ctx::revive(game);
    goto(game, gate)?;
    settle(game, 5);
    Ok(())
}

/// 展示世界的炼化厂房，备好料正在出塑料。进场飞在两排设备之间的走道上。
pub(crate) fn refinery(game: &mut VoxelGame) -> Result<(), String> {
    let mut halls = mw_showcase::running_hall::ALL.iter();
    let sample = halls.find(|s| s.id == "refinery-hall");
    let sample = sample.ok_or("没有炼化厂房样板")?;
    let report = sample.build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let aisle = sample.origin.offset([3, 6, 11]);
    mw_showcase::ctx::revive(game);
    goto(game, aisle)?;
    settle(game, 5);
    Ok(())
}

/// 电池厂房样板，备好料正在出电池包。进场站在过道西头朝东看。
pub(crate) fn battery(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "battery-hall", [4, 1, 12])
}

/// 铝厂房样板，备好料正在出铝板铝杆。进场站在北过道西头朝东看。
pub(crate) fn alum(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "alum-hall", [2, 1, 12])
}

/// 展示世界的汽车厂，备好料正在出整车。进场站在停车场东边的出车道上，朝西北看得到厂房和卷帘门。
pub(crate) fn car(game: &mut VoxelGame) -> Result<(), String> {
    running_hall(game, "car-hall", [86, 1, 60])
}

/// 整座汽车厂区：五栋车间互相供料，正在出整车。进场站在停车场北边的路上，面朝总装车间的玻璃南墙。
pub(crate) fn car_campus(game: &mut VoxelGame) -> Result<(), String> {
    mw_showcase::campus::raise(game, "car")?;
    mw_showcase::ctx::revive(game);
    goto(game, at(-10, 1, 50))?;
    game.teleport(Vec3::new(-9.5, GROUND as f32 + 1.05, 50.5));
    settle(game, 5);
    Ok(())
}

/// 搭好一座会运转的样板厂房，让玩家站到 `spot`（相对厂房西北下角）。
pub(crate) fn running_hall(game: &mut VoxelGame, id: &str, spot: [i32; 3]) -> Result<(), String> {
    let hall = mw_showcase::running_hall::ALL
        .into_iter()
        .find(|s| s.id == id)
        .ok_or(format!("缺少样板厂房 {id}"))?;
    let report = hall.build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let o = hall.origin;
    let stand_at = BlockPos::new(o.x + spot[0], o.y + spot[1], o.z + spot[2]);
    mw_showcase::ctx::revive(game);
    goto(game, stand_at)?;
    game.teleport(Vec3::new(
        stand_at.x as f32 + 0.5,
        stand_at.y as f32 + 0.05,
        stand_at.z as f32 + 0.5,
    ));
    settle(game, 5);
    Ok(())
}

/// 正北 `gap` 格起摆一整块 `w`×`h`×`d` 的炸药，一根信号线接到玩家面前的拉杆，隔远处点燃。
///
/// `gap` 按实测的坑半径留足，炸完玩家脚下还是实地。
fn pile(game: &mut VoxelGame, [w, h, d]: [i32; 3], gap: i32) -> Result<(), String> {
    stand(game, 0, 0)?;
    let near = -gap;
    let west = -(w / 2);
    fill(game, west..=west + w - 1, 1..=h, near - d + 1..=near, "tnt")?;
    stand(game, 0, 0)?;
    fill(game, 0..=0, 1..=1, near + 1..=-3, "signal_wire")?;
    fill(game, 0..=0, 1..=1, -2..=-2, "lever")?;
    stand(game, 0, 0)
}

/// 正好一千个炸药。
pub(crate) fn blast_1k(game: &mut VoxelGame) -> Result<(), String> {
    pile(game, [10, 10, 10], 52)
}

/// 正好一万个炸药。
pub(crate) fn blast_10k(game: &mut VoxelGame) -> Result<(), String> {
    pile(game, [25, 16, 25], 60)
}

/// 正好五万个炸药。
pub(crate) fn blast_50k(game: &mut VoxelGame) -> Result<(), String> {
    pile(game, [50, 20, 50], 70)
}

/// 看插帧的陈列：由近到远几排东西，平移时近的移得快、远的移得慢，细栏杆最容易看出错。
pub(crate) fn framegen(game: &mut VoxelGame) -> Result<(), String> {
    const COLORS: [&str; 4] = ["brick", "planks", "stone", "glass"];
    for (i, x) in (-32..=32).step_by(4).enumerate() {
        let name = COLORS[i % COLORS.len()];
        fill(game, x..=x, 1..=3 + (i as i32 % 3), -8..=-8, name)?;
        fill(game, x + 1..=x + 2, 1..=8 + (i as i32 % 4), -20..=-19, name)?;
    }
    fill(game, -32..=32, 1..=1, -4..=-4, "fence_wood")?;
    fill(game, -32..=32, 1..=12, -32..=-32, "stone")?;
    stand(game, 0, 2)?;
    let feet = Vec3::new(0.5, GROUND as f32 + 3., 2.5);
    game.teleport(feet);
    settle(game, 10);
    Ok(())
}
