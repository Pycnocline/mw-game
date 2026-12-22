//! 把物流快照投影到调度台。库存基于实物，已出箱的在途货物不记在收货箱。
use mw_mod_automation::{Desk, Lane, Lanes};
use mw_mod_logistics::{LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::sites::Sampler;
use mw_world::BlockPos;

fn cell(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 箱里 `item` 的现有数量与还能放进的数量；没有这个箱子时为空。
fn count(view: &LogisticsSnapshot, at: BlockPos, item: u32) -> Option<(u32, u32)> {
    let index = view.chests.binary_search_by_key(&at, |c| c.pos).ok()?;
    Some(view.chests[index].count_room(item))
}

/// 每个调度台系统一个读取函数，全部调度台共用一张运输图。
pub(super) fn observer() -> Sampler<Desk> {
    let mut lanes = Lanes::default();
    Box::new(move |desk, ctx| {
        let Some(binding) = desk.binding() else {
            return false;
        };
        let Some((revision, view)) = ctx.read::<LogisticsSnapshot>(LOGISTICS_ID) else {
            return desk.observe(None, &mut lanes, |_| 0);
        };
        let ([x, y, z], item) = (binding.to, binding.item);
        let stock = count(view, BlockPos::new(x, y, z), item).map(|p| p.0);
        // 没有目标箱就没有读数，用不到运输图，也就不必跟着线路重建。
        if stock.is_none() {
            return desk.observe(None, &mut lanes, |_| 0);
        }
        let lines = view.lines.iter().map(|line| Lane {
            from: cell(line.from),
            to: cell(line.to),
            ms: line.ms,
        });
        lanes.refresh(ctx.now_ms(), revision, lines);
        desk.observe(stock, &mut lanes, |i| {
            let line = &view.lines[i];
            if line.whitelist.is_empty() || line.whitelist.contains(&item) {
                line.room.min(count(view, line.to, item).map_or(0, |p| p.1))
            } else {
                0
            }
        })
    })
}

/// 机组和电网共用设备格。语法和本域的冲突仍交给各系统检查。
pub(super) fn check_site(
    world: &mw_runtime::World,
    cmd: &mw_runtime::RawCmd,
) -> Result<(), String> {
    use mw_mod_machine::{MachineSnapshot, MACHINE_ID};
    use mw_mod_power::{PowerReading, BLOCK_POWER_ID};
    let target = cmd.target.as_str();
    if !matches!(target, MACHINE_ID | BLOCK_POWER_ID) {
        return Ok(());
    }
    let Ok(text) = std::str::from_utf8(&cmd.payload) else {
        return Ok(());
    };
    let mut fields = text.split_ascii_whitespace();
    if !matches!(
        (target, fields.next()),
        (
            MACHINE_ID,
            Some("place_machine" | "place_furnace" | "place_rack")
        ) | (BLOCK_POWER_ID, Some("place"))
    ) {
        return Ok(());
    }
    let mut coord = || {
        fields
            .next()
            .and_then(|x| x.parse::<i32>().ok())
            .ok_or("坐标无效")
    };
    let p = BlockPos::new(coord()?, coord()?, coord()?);
    let occupied = if target == MACHINE_ID {
        world
            .snapshot::<PowerReading>()
            .is_some_and(|(_, power)| power.blocks.contains_key(&p))
    } else {
        world
            .snapshot::<MachineSnapshot>()
            .is_some_and(|(_, line)| {
                line.machines.iter().any(|m| m.pos == p)
                    || line.furnaces.iter().any(|m| m.pos == p)
                    || line.racks.iter().any(|m| m.pos == p)
            })
    };
    if occupied {
        return Err("机组与电网设备不能占同一格".into());
    }
    Ok(())
}
