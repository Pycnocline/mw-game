//! 大型设备景象的实体载荷：种类、半径、强弱共 4 字节，位置放在实体坐标里。

use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;

/// 公开场景中代表大型设备景象的实体类型编号：位置是那一格的毫米坐标。
pub const SPECTACLE_ENTITY_KIND: u16 = 2;

/// 叶轮和换料桥各按四个朝向占四个种类编号。
const ROTOR: u8 = 3;
const ROTOR_LAST: u8 = ROTOR + 3;
const BRIDGE: u8 = ROTOR_LAST + 1;
const BRIDGE_LAST: u8 = BRIDGE + 3;

/// 实体坐标和载荷。
pub fn encode_spectacle(s: &Spectacle) -> ([i32; 3], Vec<u8>) {
    let kind = match s.kind {
        SpectacleKind::StarForge => 0,
        SpectacleKind::PoolGlow => 1,
        SpectacleKind::Plume => 2,
        SpectacleKind::Rotor { turn } => ROTOR + turn % 4,
        SpectacleKind::RefuelBridge { turn } => BRIDGE + turn % 4,
    };
    let [low, high] = s.permille.min(1000).to_le_bytes();
    let pos = [s.at.x, s.at.y, s.at.z].map(|n| n.saturating_mul(1000));
    (pos, vec![kind, s.radius, low, high])
}

/// 读回 [`encode_spectacle`] 的结果；不认得的种类和超范围的强弱都算坏数据，返回 `None`。
pub fn decode_spectacle(pos: [i32; 3], data: &[u8]) -> Option<Spectacle> {
    let &[kind, radius, low, high] = data else {
        return None;
    };
    let kind = match kind {
        0 => SpectacleKind::StarForge,
        1 => SpectacleKind::PoolGlow,
        2 => SpectacleKind::Plume,
        ROTOR..=ROTOR_LAST => SpectacleKind::Rotor { turn: kind - ROTOR },
        BRIDGE..=BRIDGE_LAST => SpectacleKind::RefuelBridge {
            turn: kind - BRIDGE,
        },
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
        assert!(decode_spectacle(pos, &[11, 0, 0, 0]).is_none());
        assert!(decode_spectacle(pos, &[]).is_none());
        assert!(decode_spectacle(pos, &[2, 13, 0xFF, 0xFF]).is_none());
    }
}
