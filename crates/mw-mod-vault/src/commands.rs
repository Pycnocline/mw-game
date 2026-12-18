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
    let p = BlockPos::new(
        next_num(parts, "x")?,
        next_num(parts, "y")?,
        next_num(parts, "z")?,
    );
    check_pos(p)?;
    Ok(p)
}

pub(crate) fn check_pos(p: BlockPos) -> Result<(), String> {
    if [p.x, p.y, p.z]
        .iter()
        .any(|v| matches!(*v, i32::MIN | i32::MAX))
    {
        return Err("库网坐标越界".into());
    }
    Ok(())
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
            if sys.net.site.role_at(pos).is_some() {
                return Err("指定位置已有库网方块".into());
            }
            sys.net.site.set_role(pos, Some(role));
            sys.dirty = true;
            Ok(Vec::new())
        }
        "remove" => {
            let pos = parse_pos(parts)?;
            ensure_end(parts)?;
            let old = sys.net.site.role_at(pos).ok_or("指定位置没有库网方块")?;
            sys.issued
                .checked_add(sys.net.racks.disks_in(pos) as u64)
                .ok_or("盘号已耗尽")?;
            sys.net.site.set_role(pos, None);
            let ejected = if matches!(old, Role::Device(DeviceKind::Rack)) {
                let disks = sys.net.racks.take_all(pos);
                let count = disks.len() as u32;
                for d in disks {
                    sys.detach(d);
                }
                count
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
            if !matches!(
                sys.net.site.role_at(pos),
                Some(Role::Device(DeviceKind::Rack))
            ) {
                return Err("指定位置没有驱动器盘架".into());
            }
            let disk = Store::disk(medium, tier)
                .ok_or("存储盘等级仅支持 1 至 4")?
                .with_priority(priority);
            let slot = sys
                .net
                .racks
                .insert_first(pos, disk)
                .map_err(|_| "该盘架已无空盘位")?;
            sys.dirty = true;
            Ok((slot as u32).to_le_bytes().to_vec())
        }
        "disk_mount" => {
            let pos = parse_pos(parts)?;
            let slot: usize = next_num(parts, "slot")?;
            let id: u64 = next_num(parts, "id")?;
            ensure_end(parts)?;
            if !sys.net.is_rack(pos) || slot >= SLOTS || sys.net.racks.disk(pos, slot).is_some() {
                return Err("目标盘位不可用".into());
            }
            let disk = sys.detached.remove(&id).ok_or("没有这张待装盘")?;
            if let Err(disk) = sys.net.racks.insert(pos, slot, disk) {
                sys.detached.insert(id, disk);
                return Err("装盘失败".into());
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
        "disk_eject" => {
            sys.issued.checked_add(1).ok_or("盘号已耗尽")?;
            let pos = parse_pos(parts)?;
            let slot: usize = next_num(parts, "slot")?;
            ensure_end(parts)?;
            if slot >= SLOTS {
                return Err("盘位编号超出范围".into());
            }
            let disk = sys
                .net
                .racks
                .eject(pos, slot)
                .ok_or("指定盘位为空或盘架不存在")?;
            sys.dirty = true;
            let used = disk.used();
            sys.detach(disk);
            Ok(used.to_le_bytes().to_vec())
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
    player: Option<PlayerId>,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "库网命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("库网命令不能为空")?;
    let actor = |parts: &mut std::str::SplitAsciiWhitespace<'_>| -> Result<PlayerId, String> {
        let id = next_num(parts, "actor")?;
        if player.is_some_and(|p| p != id) {
            return Err("操作者与会话身份不符".into());
        }
        Ok(id)
    };
    let result = match op {
        "place" | "remove" | "disk_add" | "disk_eject" | "disk_mount" => {
            if let Some(p) = player {
                require_perm(sys, p, Perm::MANAGE)?;
            }
            exec_topology(sys, op, &mut parts)
        }
        "acl_set" => {
            let actor: PlayerId = actor(&mut parts)?;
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
        "insert" | "extract" | "query" => {
            let actor = actor(&mut parts)?;
            let term = parse_pos(&mut parts)?;
            let medium = parse_medium(&mut parts)?;
            let key: u32 = next_num(&mut parts, "key")?;
            let amount = if op == "query" {
                1
            } else {
                next_num(&mut parts, "amount")?
            };
            ensure_end(&mut parts)?;
            if amount == 0 {
                return Err("存取数量必须大于 0".into());
            }
            require_perm(
                sys,
                actor,
                match op {
                    "insert" => Perm::INSERT,
                    "extract" => Perm::EXTRACT,
                    _ => Perm::VIEW,
                },
            )?;
            let moved = match op {
                "insert" => sys.net.put(term, medium, key, amount),
                "extract" => sys.net.take(term, medium, key, amount, amount),
                _ => {
                    let online = sys.net.online(term).ok_or("终端离线")?;
                    return Ok(sys
                        .net
                        .racks
                        .assemble(&online)
                        .total(medium, key)
                        .to_le_bytes()
                        .to_vec());
                }
            }
            .ok_or("终端离线")?
            .map_err(|_| "终端拒绝操作")?;
            if moved > 0 {
                let count = i64::try_from(moved).unwrap_or(i64::MAX);
                let delta = if op == "insert" {
                    sys.total_inserted = sys.total_inserted.saturating_add(moved);
                    count
                } else {
                    sys.total_extracted = sys.total_extracted.saturating_add(moved);
                    -count
                };
                sys.dirty = true;
                sys.queued.push(VaultChanged {
                    terminal: [term.x, term.y, term.z],
                    medium,
                    key,
                    delta,
                });
            }
            Ok(moved.to_le_bytes().to_vec())
        }
        _ => Err(format!("未知库网命令：{op}")),
    }?;
    sys.now_ms = sys.now_ms.max(now_ms);
    Ok(result)
}
