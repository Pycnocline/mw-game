//! 手持请求器：绑定在物品附加数据里的请求台位置，以及同区内下单的判定。
//!
//! 绑定存在这件物品自己的附加数据里，键 [`BIND_KEY`]，值是请求台方块坐标的
//! 三个坐标（见 [`mw_runtime::Writer::coords`]，32 位下是三个小端 `i32`，共 12 字节），所以换存档位置、被别人捡走都不会串到别的台。
//! 下单本身不另走一套：判定通过后，发给请求台所在节点的仍是 `route:order:` 设置行
//! （见 [`crate::route_op`]），预留量和在途量都由正常的调度规划去守。

use crate::route_op::ROUTE_PREFIX;
use mw_runtime::{Coord, Reader, Writer};

/// 附加数据里绑定的键名。
pub const BIND_KEY: &str = "route.desk";
/// 同区的水平半径（格）：区域边长 64 格，请求器在台所在区或相邻一圈内即算同区。
pub const ZONE_RADIUS: f64 = 64.0;

/// 编码绑定：请求台方块坐标。
pub fn encode_bind(pos: [Coord; 3]) -> Vec<u8> {
    Writer::new().coords(pos).finish()
}

/// 读出绑定，读不出三个坐标或后面还有字节为 `None`。
pub fn decode_bind(bytes: &[u8]) -> Option<[Coord; 3]> {
    let mut r = Reader::new(bytes);
    let pos = r.coords().ok()?;
    r.is_empty().then_some(pos)
}

/// 为什么不能下单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteError {
    /// 请求器没有绑定。
    NotBound,
    /// 绑定的台不是这次要下单的台。
    OtherDesk,
    /// 人在台所在区之外。
    OutOfZone,
    /// 件数为 0。
    BadCount,
}

/// 判定一次手持下单，通过则给出要发给请求台节点的设置行。
///
/// `bound` 是请求器里读出的绑定，`desk` 是这次要下单的台，`player` 是玩家脚底位置，
/// `item` 是物品登记键（不含 `:`）。水平距离按圆算，高度不限。
pub fn remote_order(
    bound: Option<[Coord; 3]>,
    desk: [Coord; 3],
    player: [f64; 3],
    item: &str,
    count: u32,
) -> Result<String, RemoteError> {
    let bound = bound.ok_or(RemoteError::NotBound)?;
    if bound != desk {
        return Err(RemoteError::OtherDesk);
    }
    let dx = player[0] - desk[0] as f64 - 0.5;
    let dz = player[2] - desk[2] as f64 - 0.5;
    if dx * dx + dz * dz > ZONE_RADIUS * ZONE_RADIUS {
        return Err(RemoteError::OutOfZone);
    }
    if count == 0 || item.is_empty() || item.contains(':') {
        return Err(RemoteError::BadCount);
    }
    Ok(format!("{ROUTE_PREFIX}order:{item}:{count}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_round_trips_and_has_fixed_bytes() {
        // 手算：1 → 01 00 00 00，-2 → fe ff ff ff，256 → 00 01 00 00。
        let bytes = encode_bind([1, -2, 256]);
        // 上面是 32 位的固定字节；64 位下是变长写法，只核对读回。
        if std::mem::size_of::<Coord>() == 4 {
            assert_eq!(bytes, [1, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0, 1, 0, 0]);
        }
        assert_eq!(decode_bind(&bytes), Some([1, -2, 256]));
        assert_eq!(decode_bind(&bytes[..bytes.len() - 1]), None);
        assert_eq!(decode_bind(&[bytes.as_slice(), &[0]].concat()), None);
        let far = [Coord::MAX, -3, Coord::MIN];
        assert_eq!(decode_bind(&encode_bind(far)), Some(far));
        assert_eq!(decode_bind(&[]), None);
    }

    #[test]
    fn order_inside_zone_gives_the_normal_order_line() {
        let line = remote_order(Some([10, 5, 10]), [10, 5, 10], [50.0, 5.0, 10.5], "iron", 8);
        assert_eq!(line.as_deref(), Ok("route:order:iron:8"));
    }

    #[test]
    fn zone_edge_is_inclusive_and_beyond_is_refused() {
        // 台中心 (10.5, 10.5)：x=74.5 刚好 64 格，通过；x=74.6 超出。
        let d = [10, 5, 10];
        assert!(remote_order(Some(d), d, [74.5, 0.0, 10.5], "iron", 1).is_ok());
        assert_eq!(
            remote_order(Some(d), d, [74.6, 0.0, 10.5], "iron", 1),
            Err(RemoteError::OutOfZone)
        );
        // 高度不计。
        assert!(remote_order(Some(d), d, [10.5, 200.0, 10.5], "iron", 1).is_ok());
    }

    #[test]
    fn binding_and_input_are_checked() {
        let d = [0, 0, 0];
        assert_eq!(
            remote_order(None, d, [0.0; 3], "iron", 1),
            Err(RemoteError::NotBound)
        );
        assert_eq!(
            remote_order(Some([1, 0, 0]), d, [0.0; 3], "iron", 1),
            Err(RemoteError::OtherDesk)
        );
        assert_eq!(
            remote_order(Some(d), d, [0.0; 3], "iron", 0),
            Err(RemoteError::BadCount)
        );
        assert_eq!(
            remote_order(Some(d), d, [0.0; 3], "base:iron", 1),
            Err(RemoteError::BadCount)
        );
    }
}
