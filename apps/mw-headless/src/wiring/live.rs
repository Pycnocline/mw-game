//! 把物流快照投影到调度台。库存基于实物，已出箱的在途货物不记在收货箱。
use mw_mod_automation::{Desk, Lane};
use mw_mod_logistics::{LogisticsSnapshot, LOGISTICS_ID};
use mw_runtime::Context;
use mw_world::BlockPos;

fn cell(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

pub(super) fn observe(desk: &mut Desk, ctx: &Context<'_>) -> bool {
    let Some(binding) = desk.binding() else {
        return false;
    };
    let Some((_, view)) = ctx.read::<LogisticsSnapshot>(LOGISTICS_ID) else {
        return desk.observe(None, []);
    };
    let item = binding.item;
    let count = |at| {
        let index = view
            .chests
            .binary_search_by_key(&at, |chest| chest.pos)
            .ok()?;
        Some(view.chests[index].count_room(item))
    };
    let [x, y, z] = binding.to;
    let stock = count(BlockPos::new(x, y, z)).map(|p| p.0);
    let lanes = view.lines.iter().map(|line| {
        let room = if line.whitelist.is_empty() || line.whitelist.contains(&item) {
            line.room.min(count(line.to).map_or(0, |p| p.1))
        } else {
            0
        };
        Lane {
            from: cell(line.from),
            to: cell(line.to),
            ms: line.ms,
            room,
        }
    });
    desk.observe(stock, lanes)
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
