//! 库网与盘架系统二进制存档编码与解码。

use crate::system::{VaultChanged, VaultSystem};
use mw_runtime::{Reader, Writer};
use mw_vault::access::{Acl, Perm, PlayerId};
use mw_vault::channels::{DeviceKind, LineKind, LINE_COLORS};
use mw_vault::media::Medium;
use mw_vault::{Key, Key as VaultKey};
use mw_vault_site::{Racks, Role, Site};
use mw_world::BlockPos;

fn role_to_code(role: Role) -> u32 {
    match role {
        Role::Line(LineKind::Light, 0) => 0,
        Role::Line(LineKind::Trunk, 0) => 1,
        // 染色线缆从 8 起，每色两个编号。
        Role::Line(kind, color) => {
            8 + 2 * u32::from(color - 1) + u32::from(kind == LineKind::Trunk)
        }
        Role::Core => 2,
        Role::Device(DeviceKind::Terminal) => 3,
        Role::Device(DeviceKind::Rack) => 4,
        Role::Device(DeviceKind::ExtPort) => 5,
        Role::Device(DeviceKind::Feed) => 6,
        Role::Device(DeviceKind::Gate) => 7,
        Role::Device(DeviceKind::BulkItem) => 48,
        Role::Device(DeviceKind::BulkFluid) => 49,
        Role::Device(DeviceKind::Signal) => 51,
        Role::BulkCell => 50,
        // 处理核从 32 起，编号带路数。
        Role::Processor(lanes) => 32 + u32::from(lanes),
    }
}

fn code_to_role(code: u32) -> Result<Role, String> {
    match code {
        0 => Ok(Role::Line(LineKind::Light, 0)),
        1 => Ok(Role::Line(LineKind::Trunk, 0)),
        2 => Ok(Role::Core),
        3 => Ok(Role::Device(DeviceKind::Terminal)),
        4 => Ok(Role::Device(DeviceKind::Rack)),
        5 => Ok(Role::Device(DeviceKind::ExtPort)),
        6 => Ok(Role::Device(DeviceKind::Feed)),
        7 => Ok(Role::Device(DeviceKind::Gate)),
        48 => Ok(Role::Device(DeviceKind::BulkItem)),
        49 => Ok(Role::Device(DeviceKind::BulkFluid)),
        51 => Ok(Role::Device(DeviceKind::Signal)),
        50 => Ok(Role::BulkCell),
        c if c >= 8 && (c - 8) / 2 < LINE_COLORS.len() as u32 => {
            let kind = if c % 2 == 0 {
                LineKind::Light
            } else {
                LineKind::Trunk
            };
            Ok(Role::Line(kind, ((c - 8) / 2 + 1) as u8))
        }
        c @ 33..=40 => Ok(Role::Processor((c - 32) as u8)),
        _ => Err(format!("库网存档角色编号非法：{code}")),
    }
}

fn key_name(key: VaultKey) -> Option<String> {
    Some(format!("k:{key}"))
}

fn parse_key(name: &str) -> Option<Key> {
    name.strip_prefix("k:")?.parse::<Key>().ok()
}

pub(crate) fn save_state(sys: &VaultSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .u64(sys.total_inserted)
        .u64(sys.total_extracted)
        .u32(u32::from(sys.dirty));

    let placed: Vec<(BlockPos, Role)> = sys.net.site.placed().collect();
    w.u32(placed.len() as u32);
    for (pos, role) in placed {
        w.u32(pos.x as u32)
            .u32(pos.y as u32)
            .u32(pos.z as u32)
            .u32(role_to_code(role));
    }

    w.bytes(&sys.net.racks.save(&key_name));

    let acl: Vec<(PlayerId, Perm)> = sys.acl.entries().collect();
    w.u32(acl.len() as u32);
    for (player, perm) in acl {
        w.u64(player).u32(u32::from(perm.0));
    }

    w.u32(sys.queued.len() as u32);
    for ev in &sys.queued {
        let med = match ev.medium {
            Medium::Item => 0u32,
            Medium::Fluid => 1u32,
        };
        w.u32(ev.terminal[0] as u32)
            .u32(ev.terminal[1] as u32)
            .u32(ev.terminal[2] as u32)
            .u32(med)
            .u32(ev.key)
            .u64(ev.delta as u64);
    }
    // 旧档无尾段。存在待装盘或设备顺序不同于坐标顺序时，附加可选扩展。
    let devices = sys.net.site.devices();
    if sys.issued > 0 || !devices.windows(2).all(|w| w[0].1 < w[1].1) {
        w.u64(sys.issued).u32(sys.detached.len() as u32);
        for (id, disk) in &sys.detached {
            w.u64(*id)
                .bytes(&mw_vault_site::encode_disk(disk, &key_name));
        }
        w.u32(devices.len() as u32);
        for (_, p) in devices {
            w.i32(p.x).i32(p.y).i32(p.z);
        }
    }
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<VaultSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的库网系统版本 {version}"));
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let total_inserted = r.u64()?;
    let total_extracted = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("库网存档脏标记非法".into());
    }

    let placed_len = r.u32()? as usize;
    let mut entries = Vec::with_capacity(placed_len.min(1024));
    for _ in 0..placed_len {
        let pos = BlockPos::new(r.u32()? as i32, r.u32()? as i32, r.u32()? as i32);
        crate::commands::check_pos(pos)?;
        let role = code_to_role(r.u32()?)?;
        entries.push((pos, role));
    }
    let mut site = Site::default();
    site.restore_roles(entries);

    let mut racks = Racks::new();
    let dropped = racks.load(r.bytes()?, &parse_key)?;
    if dropped > 0 {
        return Err("库网存档存在无法解析的资源编号".into());
    }

    let acl_len = r.u32()? as usize;
    let mut acl_entries = Vec::with_capacity(acl_len.min(256));
    for _ in 0..acl_len {
        let player = r.u64()?;
        let bits = r.u32()?;
        if bits > u32::from(Perm::ALL.0) {
            return Err("库网存档权限位非法".into());
        }
        acl_entries.push((player, Perm(bits as u8)));
    }
    let acl = Acl::from_entries(acl_entries);

    let q_len = r.u32()? as usize;
    let mut queued = Vec::with_capacity(q_len.min(256));
    for _ in 0..q_len {
        let terminal = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
        let medium = match r.u32()? {
            0 => Medium::Item,
            1 => Medium::Fluid,
            m => return Err(format!("库网存档介质编号非法：{m}")),
        };
        let key = r.u32()?;
        let delta = r.u64()? as i64;
        queued.push(VaultChanged {
            terminal,
            medium,
            key,
            delta,
        });
    }
    let mut detached = std::collections::BTreeMap::new();
    let mut issued = 0;
    if !r.is_empty() {
        issued = r.u64()?;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let (disk, lost) = mw_vault_site::decode_disk(r.bytes()?, &parse_key)?;
            if id == 0 || id > issued || lost != 0 || detached.insert(id, disk).is_some() {
                return Err("无效待装盘".into());
            }
        }
        let mut ordered = Site::default();
        for (p, role) in site.placed().filter(|(_, r)| !matches!(r, Role::Device(_))) {
            ordered.set_role(p, Some(role));
        }
        for _ in 0..r.u32()? {
            let p = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            if ordered.role_at(p).is_some() || !matches!(site.role_at(p), Some(Role::Device(_))) {
                return Err("设备次序有误".into());
            }
            ordered.set_role(p, site.role_at(p));
        }
        if ordered.devices().len() != site.devices().len() {
            return Err("设备次序不完整".into());
        }
        site = ordered;
    }
    if racks
        .positions()
        .into_iter()
        // 控制器被毁掉的巨库仍留着内容，原位重放即接回。
        .any(|p| {
            !matches!(site.role_at(p), Some(Role::Device(DeviceKind::Rack))) && !racks.is_bulk(p)
        })
    {
        return Err("缺少对应盘架".into());
    }
    if !r.is_empty() {
        return Err("库网存档存在多余字节".into());
    }

    Ok(VaultSystem {
        now_ms,
        net: crate::Network::from_parts(site, racks),
        issued,
        detached,
        acl,
        total_inserted,
        total_extracted,
        dirty: dirty_flag == 1,
        queued,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_color_survives_a_round_trip() {
        for kind in [LineKind::Light, LineKind::Trunk] {
            for color in 0..=LINE_COLORS.len() as u8 {
                let role = Role::Line(kind, color);
                assert_eq!(code_to_role(role_to_code(role)), Ok(role));
            }
        }
        for lanes in [1, 2, 4, 8] {
            let role = Role::Processor(lanes);
            assert_eq!(code_to_role(role_to_code(role)), Ok(role));
        }
        assert!(code_to_role(20).is_err());
    }
}
