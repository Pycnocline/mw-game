//! 大型设备景象的实体载荷：种类、半径、强弱共 4 字节，位置放在实体坐标里。
//! 监控屏在后面多带 17 字节：画面里的格子、探头朝向和位置。

use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;

/// 公开场景中代表大型设备景象的实体类型编号：位置是那一格的毫米坐标。
pub const SPECTACLE_ENTITY_KIND: u16 = 2;

/// 叶轮和换料桥各按四个朝向占四个种类编号。
const ROTOR: u8 = 3;
const ROTOR_LAST: u8 = ROTOR + 3;
const BRIDGE: u8 = ROTOR_LAST + 1;
const BRIDGE_LAST: u8 = BRIDGE + 3;
const MONITOR: u8 = BRIDGE_LAST + 1;
const MONITOR_LAST: u8 = MONITOR + 3;

/// 实体坐标和载荷。
pub fn encode_spectacle(s: &Spectacle) -> ([i32; 3], Vec<u8>) {
    let kind = match s.kind {
        SpectacleKind::StarForge => 0,
        SpectacleKind::PoolGlow => 1,
        SpectacleKind::Plume => 2,
        SpectacleKind::Rotor { turn } => ROTOR + turn % 4,
        SpectacleKind::RefuelBridge { turn } => BRIDGE + turn % 4,
        SpectacleKind::Monitor { face, .. } => MONITOR + face % 4,
    };
    let [low, high] = s.permille.min(1000).to_le_bytes();
    let pos = [s.at.x, s.at.y, s.at.z].map(|n| n.saturating_mul(1000));
    let mut data = vec![kind, s.radius, low, high];
    if let SpectacleKind::Monitor {
        cell, camera, look, ..
    } = s.kind
    {
        data.extend(cell);
        data.push(look);
        for v in [camera.x, camera.y, camera.z] {
            data.extend(v.to_le_bytes());
        }
    }
    (pos, data)
}

/// 读回 [`encode_spectacle`] 的结果；不认得的种类和超范围的强弱都算坏数据，返回 `None`。
pub fn decode_spectacle(pos: [i32; 3], data: &[u8]) -> Option<Spectacle> {
    let &[kind, radius, low, high, ref rest @ ..] = data else {
        return None;
    };
    let monitor = (MONITOR..=MONITOR_LAST).contains(&kind);
    if rest.len() != if monitor { 17 } else { 0 } {
        return None;
    }
    let kind = match kind {
        0 => SpectacleKind::StarForge,
        1 => SpectacleKind::PoolGlow,
        2 => SpectacleKind::Plume,
        ROTOR..=ROTOR_LAST => SpectacleKind::Rotor { turn: kind - ROTOR },
        BRIDGE..=BRIDGE_LAST => SpectacleKind::RefuelBridge {
            turn: kind - BRIDGE,
        },
        MONITOR..=MONITOR_LAST => monitor_kind(kind - MONITOR, rest)?,
        _ => return None,
    };
    let permille = u16::from_le_bytes([low, high]);
    if permille > 1000 {
        return None;
    }
    let [x, y, z] = pos.map(|n| n.div_euclid(1000));
    Some(Spectacle {
        kind,
        at: BlockPos::new(x, y, z),
        radius,
        permille,
    })
}

fn monitor_kind(face: u8, rest: &[u8]) -> Option<SpectacleKind> {
    let (&[col, row, cols, rows, look], at) = rest.split_first_chunk::<5>()?;
    let axis = |i: usize| Some(i32::from_le_bytes(at.get(i..i + 4)?.try_into().ok()?));
    (col < cols && row < rows && look < 6).then_some(())?;
    Some(SpectacleKind::Monitor {
        face,
        cell: [col, row, cols, rows],
        camera: BlockPos::new(axis(0)?, axis(4)?, axis(8)?),
        look,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectacles_roundtrip_and_bad_bytes_are_refused() {
        let plume = Spectacle {
            kind: SpectacleKind::Plume,
            at: BlockPos::new(-97, 58, -56),
            radius: 13,
            permille: 700,
        };
        let (pos, data) = encode_spectacle(&plume);
        assert_eq!(pos, [-97_000, 58_000, -56_000]);
        assert_eq!(data, [2, 13, 0xBC, 0x02]);
        assert_eq!(decode_spectacle(pos, &data), Some(plume));
        for turn in 0..4 {
            let kinds = [
                (SpectacleKind::Rotor { turn }, 3 + turn),
                (SpectacleKind::RefuelBridge { turn }, 7 + turn),
            ];
            for (kind, code) in kinds {
                let turned = Spectacle { kind, ..plume };
                let (pos, data) = encode_spectacle(&turned);
                assert_eq!(data[0], code);
                assert_eq!(decode_spectacle(pos, &data), Some(turned));
            }
        }
        let screen = Spectacle {
            kind: SpectacleKind::Monitor {
                face: 3,
                cell: [1, 0, 2, 1],
                camera: BlockPos::new(-5, 70, 300),
                look: 4,
            },
            ..plume
        };
        let (at, sent) = encode_spectacle(&screen);
        assert_eq!((sent[0], sent.len()), (14, 21));
        assert_eq!(decode_spectacle(at, &sent), Some(screen));
        assert!(decode_spectacle(at, &sent[..20]).is_none());
        assert!(decode_spectacle(pos, &[15, 0, 0, 0]).is_none());
        assert!(decode_spectacle(pos, &[]).is_none());
        assert!(decode_spectacle(pos, &[2, 13, 0xFF, 0xFF]).is_none());
    }
}
