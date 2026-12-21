//! 吸物箱分区。石框是水平方向最后一圈可吸取的格子，箱内名单只收煤。
//! 由游戏生成掉落，按堆号核对哪些被取走、哪些原数留在地上。

use crate::ctx::{advance_ms, goto, put, revive, wait_loaded};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 石框正中的吸物箱。
pub const AT: BlockPos = BlockPos::new(392, 65, 24);
const BATCH: u32 = 5;

/// 放置一只吸物箱，给它一张只放行煤的名单卡，再投放三堆物品。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    revive(game);
    goto(game, AT)?;
    let stone = game.registry().lookup("base:stone").ok_or("缺少岩石")?;
    for dx in -6i32..=6 {
        for dz in -6i32..=6 {
            if dx.abs() == 6 || dz.abs() == 6 {
                put(game, AT.offset([dx, -1, dz]), stone)?;
            }
        }
    }
    let block = game
        .registry()
        .lookup("base:chest_vacuum")
        .ok_or("缺少吸物箱方块")?;
    put(game, AT, block)?;
    game.frame(&FrameInput::default(), 0.0);
    game.set_vacuum_filter(AT, Some(vec!["coal".into()]))?;
    Ok(ZoneReport {
        id: "vacuum".into(),
        center: [AT.x, AT.y, AT.z],
        title: "吸物箱每 500 毫秒只收煤。石框标出距箱六格的边界，框上也能吸取。".into(),
        lines: vec![trial(game, false)?],
    })
}

/// 读档后再次投放，不重设名单或箱内库存。
pub fn verify(game: &mut VoxelGame) -> Result<String, String> {
    revive(game);
    goto(game, AT)?;
    trial(game, true)
}

fn scatter(game: &mut VoxelGame, offset: [i32; 3], key: &str, count: u32) -> Result<u64, String> {
    let p = AT.offset(offset);
    let pos = [p.x, p.y, p.z].map(|v| v as f32 + 0.5);
    let item = game
        .items()
        .id(key)
        .ok_or_else(|| format!("缺少物品 {key}"))?;
    if !game.drop_by_key(pos, key, count) {
        return Err(format!("吸物箱分区无法生成 {key}"));
    }
    game.loose_items()
        .filter(|d| d.item == item.0 && d.pos == pos && d.count == count)
        .map(|d| d.id)
        .max()
        .ok_or_else(|| format!("吸物箱分区找不到刚投放的 {key}"))
}

fn trial(game: &mut VoxelGame, reloaded: bool) -> Result<String, String> {
    // 分两侧投放，避免读档后新旧地面物品合堆。避开玩家和边界，留出撒落时的小段滑行。
    let side = if reloaded { -1 } else { 1 };
    wait_loaded(game, AT.offset([0, 0, side * 9]))?;
    if !matches!(game.vacuum_filter(AT), Some([key]) if key == "coal") {
        return Err(format!(
            "吸物箱名单应只放行煤，实际为 {:?}",
            game.vacuum_filter(AT)
        ));
    }
    let coal = game.items().id("coal").ok_or("缺少煤")?;
    let chest = game.chest_at(AT).ok_or("未找到吸物箱")?;
    let contents = || {
        let c = chest.read().map_err(|_| "无法读取吸物箱")?;
        Ok::<_, String>((c.count_of(coal.0), c.total()))
    };
    let before = contents()?;
    let near = scatter(game, [4, 0, side * 4], "coal", BATCH)?;
    let stone = scatter(game, [-4, 0, side * 4], "stone", 3)?;
    let far = scatter(game, [0, 0, side * 9], "coal", 7)?;
    advance_ms(game, 500);
    let left = |id| game.loose_items().find(|d| d.id == id).map(|d| d.count);
    let ground = (left(near), left(stone), left(far));
    let after = contents()?;
    let expected = if reloaded { BATCH } else { 0 };
    let ok = before == (expected, expected)
        && after == (expected + BATCH, expected + BATCH)
        && ground == (None, Some(3), Some(7));
    let when = if reloaded { "读档后" } else { "首次" };
    Ok(if ok {
        format!(
            "ok {when}吸物箱内的煤从 {} 件增至 {} 件，框内 3 件岩石、框外 7 件煤留在地面",
            before.0, after.0
        )
    } else {
        format!(
            "FAIL {when}箱内（煤、总量）{before:?} → {after:?}，地面（近煤、岩石、远煤）{ground:?}"
        )
    })
}
