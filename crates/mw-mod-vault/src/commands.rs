//! 库网与盘架运行时命令解析与执行。

use crate::system::{VaultChanged, VaultSystem};
use mw_vault::access::{Perm, PlayerId};
use mw_vault::channels::DeviceKind;
use mw_vault::media::{Medium, Store};
use mw_vault_site::{role_of, Role, SLOTS};
use mw_world::BlockPos;

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn parse_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(
        next_num(parts, "x")?,
        next_num(parts, "y")?,
        next_num(parts, "z")?,
    ))
}

fn parse_medium(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<Medium, String> {
    match parts.next().ok_or("缺少介质类型")? {
        "item" => Ok(Medium::Item),
        "fluid" => Ok(Medium::Fluid),
        other => Err(format!("不支持的介质类型：{other}")),
    }
}

fn exec_topology(
    sys: &mut VaultSystem,
    op: &str,
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
) -> Result<Vec<u8>, String> {
    match op {
        "place" => {
            let pos = parse_pos(parts)?;
            let role_name = parts.next().ok_or("缺少库网方块名称")?;
            ensure_end(parts)?;
            let role = role_of(role_name).ok_or_else(|| format!("未知库网角色：{role_name}"))?;
            if sys.site.role_at(pos).is_some() {
                return Err("指定位置已有库网方块".into());
            }
            sys.site.set_role(pos, Some(role));
            sys.dirty = true;
            Ok(Vec::new())
        }
        "remove" => {
            let pos = parse_pos(parts)?;
            ensure_end(parts)?;
            let old = sys.site.role_at(pos).ok_or("指定位置没有库网方块")?;
            sys.site.set_role(pos, None);
            let ejected = if matches!(old, Role::Device(DeviceKind::Rack)) {
                sys.racks.take_all(pos).len() as u32
            } else {
                0
            };
            sys.dirty = true;
            Ok(ejected.to_le_bytes().to_vec())
        }
        "disk_add" => {
            let pos = parse_pos(parts)?;
            let medium = parse_medium(parts)?;
            let tier: u8 = next_num(parts, "tier")?;
            let priority = match parts.next() {
                Some(raw) => {
                    let p: i8 = raw.parse().map_err(|_| "参数 priority 缺失或非法")?;
                    if !(-9..=9).contains(&p) {
                        return Err("存储盘优先级须在 -9 至 9 之间".into());
                    }
                    p
                }
                None => 0,
            };
            ensure_end(parts)?;
            if !matches!(sys.site.role_at(pos), Some(Role::Device(DeviceKind::Rack))) {
                return Err("指定位置没有驱动器盘架".into());
            }
            let disk = Store::disk(medium, tier)
                .ok_or("存储盘等级仅支持 1 至 4")?
                .with_priority(priority);
            let slot = sys
                .racks
                .insert_first(pos, disk)
                .map_err(|_| "该盘架已无空盘位")?;
            sys.dirty = true;
            Ok((slot as u32).to_le_bytes().to_vec())
        }
        "disk_eject" => {
            let pos = parse_pos(parts)?;
            let slot: usize = next_num(parts, "slot")?;
            ensure_end(parts)?;
            if slot >= SLOTS {
                return Err("盘位编号超出范围".into());
            }
            let disk = sys
                .racks
                .eject(pos, slot)
                .ok_or("指定盘位为空或盘架不存在")?;
            sys.dirty = true;
            Ok(disk.used().to_le_bytes().to_vec())
        }
        _ => unreachable!(),
    }
}

fn require_perm(sys: &VaultSystem, actor: PlayerId, need: Perm) -> Result<(), String> {
    if !sys.acl.perm(actor).has(need) {
        return Err("操作者缺少对应的库网权限".into());
    }
    Ok(())
}

pub(crate) fn exec_cmd(
    sys: &mut VaultSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "库网命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("库网命令不能为空")?;
    sys.now_ms = sys.now_ms.max(now_ms);
    match op {
        "place" | "remove" | "disk_add" | "disk_eject" => exec_topology(sys, op, &mut parts),
        "acl_set" => {
            let actor: PlayerId = next_num(&mut parts, "actor")?;
            let target: PlayerId = next_num(&mut parts, "target")?;
            let bits: u8 = next_num(&mut parts, "perm_bits")?;
            ensure_end(&mut parts)?;
            if bits > Perm::ALL.0 {
                return Err("权限位标志超出有效范围".into());
            }
            if !sys.acl.set(actor, target, Perm(bits)) {
                return Err("无权修改权限或无法移除最后一位管理者".into());
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
        "insert" => {
            let actor: PlayerId = next_num(&mut parts, "actor")?;
            let term = parse_pos(&mut parts)?;
            let medium = parse_medium(&mut parts)?;
            let key: u32 = next_num(&mut parts, "key")?;
            let amount: u64 = next_num(&mut parts, "amount")?;
            ensure_end(&mut parts)?;
            if amount == 0 {
                return Err("存入数量必须大于 0".into());
            }
            require_perm(sys, actor, Perm::INSERT)?;
            let online = sys.site.racks_for(term);
            if online.is_empty() {
                return Err("终端未在线或网络内没有在线盘架".into());
            }
            let mut vault = sys.racks.assemble(&online);
            let deposit = vault.insert(medium, key, amount);
            sys.racks.write_back(&online, &vault);
            if deposit.stored > 0 {
                sys.total_inserted += deposit.stored;
                sys.dirty = true;
                sys.queued.push(VaultChanged {
                    terminal: [term.x, term.y, term.z],
                    medium,
                    key,
                    delta: i64::try_from(deposit.stored).unwrap_or(i64::MAX),
                });
            }
            Ok(deposit.stored.to_le_bytes().to_vec())
        }
        "extract" => {
            let actor: PlayerId = next_num(&mut parts, "actor")?;
            let term = parse_pos(&mut parts)?;
            let medium = parse_medium(&mut parts)?;
            let key: u32 = next_num(&mut parts, "key")?;
            let amount: u64 = next_num(&mut parts, "amount")?;
            ensure_end(&mut parts)?;
            if amount == 0 {
                return Err("取出数量必须大于 0".into());
            }
            require_perm(sys, actor, Perm::EXTRACT)?;
            let online = sys.site.racks_for(term);
            if online.is_empty() {
                return Err("终端未在线或网络内没有在线盘架".into());
            }
            let mut vault = sys.racks.assemble(&online);
            let got = vault.extract(medium, key, amount);
            sys.racks.write_back(&online, &vault);
            if got > 0 {
                sys.total_extracted += got;
                sys.dirty = true;
                sys.queued.push(VaultChanged {
                    terminal: [term.x, term.y, term.z],
                    medium,
                    key,
                    delta: -i64::try_from(got).unwrap_or(i64::MAX),
                });
            }
            Ok(got.to_le_bytes().to_vec())
        }
        "query" => {
            let actor: PlayerId = next_num(&mut parts, "actor")?;
            let term = parse_pos(&mut parts)?;
            let medium = parse_medium(&mut parts)?;
            let key: u32 = next_num(&mut parts, "key")?;
            ensure_end(&mut parts)?;
            require_perm(sys, actor, Perm::VIEW)?;
            let online = sys.site.racks_for(term);
            if online.is_empty() {
                return Err("终端未在线或网络内没有在线盘架".into());
            }
            let vault = sys.racks.assemble(&online);
            Ok(vault.total(medium, key).to_le_bytes().to_vec())
        }
        _ => Err(format!("未知库网命令：{op}")),
    }
}
