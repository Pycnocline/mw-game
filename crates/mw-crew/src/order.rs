//! 联机时发给服务端的工程命令，以及它的线上编码。

use crate::plan::{Job, MAX_LAYERS};
use mw_command::{Area, MAX_MARKS, MAX_SIDE};
use mw_coord::{coord, delta, Coord, HORIZONTAL_LIMIT, LEN};

/// 整平目标层的合理范围；更高更低的地方没有世界。
const FAR_LAYER: Coord = 8_000_000;
/// 搭建命令的首字节，区域数到不了这么大。
const BUILD: u8 = u8::MAX;
/// 照厂房图纸搭的首字节，后接图纸编号和转向。
const RAISE: u8 = u8::MAX - 1;
/// 连厂房一起搭的首字节。
const BUILD_HALL: u8 = u8::MAX - 2;
/// 一块区域编码后的字节数。
const MARK_LEN: usize = 1 + 5 * LEN;

/// 一条工程命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// 撤销自己的全部工程任务。
    Cancel,
    /// 对若干区域施工，接在已有任务后面。填方用下令者手持的方块。
    Work(Vec<(Area, Job)>),
    /// 按图补齐下令处那个控制器的多方块，顶掉没搭完的上一座。
    Build,
    /// 同 `Build`，外面的配套厂房也一起搭；设备已经搭好时只搭厂房。
    BuildHall,
    /// 照厂房图纸补齐下令处那个终端的厂房，同样顶掉上一座。
    Raise {
        /// 图纸编号。
        print: u8,
        /// 转几个直角，0 到 3。
        turn: u8,
    },
}

impl Order {
    /// 写成字节。首字节是区域数，0 表示撤销，255 表示搭建，254 表示照厂房图纸搭，253 表示连厂房一起搭。
    pub fn encode(&self) -> Vec<u8> {
        let marks = match self {
            Self::Cancel => return vec![0],
            Self::Build => return vec![BUILD],
            Self::BuildHall => return vec![BUILD_HALL],
            Self::Raise { print, turn } => return vec![RAISE, *print, *turn],
            Self::Work(marks) => marks,
        };
        let mut out = vec![marks.len() as u8];
        for (area, job) in marks {
            let (tag, value) = match *job {
                Job::Dig(n) => (0, coord(n)),
                Job::Fill(n) => (1, coord(n)),
                Job::Level(to) => (2, to),
            };
            out.push(tag);
            let corners = area.min.into_iter().chain(area.max);
            for v in corners.chain([value]) {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    /// 读回并核对范围：区域数、边长、层数和坐标任何一项越界都拒绝。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (&count, body) = bytes.split_first().ok_or("工程命令是空的")?;
        if count == BUILD && body.is_empty() {
            return Ok(Self::Build);
        }
        if count == BUILD_HALL && body.is_empty() {
            return Ok(Self::BuildHall);
        }
        if let (RAISE, &[print, turn @ 0..=3]) = (count, body) {
            return Ok(Self::Raise { print, turn });
        }
        let count = usize::from(count);
        if count > MAX_MARKS || body.len() != count * MARK_LEN {
            return Err("工程命令的长度不对".into());
        }
        if count == 0 {
            return Ok(Self::Cancel);
        }
        let marks: Result<Vec<_>, String> = body.chunks_exact(MARK_LEN).map(mark).collect();
        Ok(Self::Work(marks?))
    }
}

fn mark(raw: &[u8]) -> Result<(Area, Job), String> {
    let v: [Coord; 5] = std::array::from_fn(|i| {
        let at = 1 + i * LEN;
        Coord::from_le_bytes(std::array::from_fn(|k| raw[at + k]))
    });
    if v.iter()
        .any(|&v| i64::from(v).unsigned_abs() > HORIZONTAL_LIMIT.unsigned_abs())
    {
        return Err("工程命令的坐标越界".into());
    }
    let area = Area {
        min: [v[0], v[1]],
        max: [v[2], v[3]],
    };
    if area.size().iter().any(|s| !(1..=MAX_SIDE).contains(s)) {
        return Err("工程区域的边长不对".into());
    }
    let count = delta(v[4], 0);
    let layers = (1..=MAX_LAYERS).contains(&count);
    let job = match raw[0] {
        0 if layers => Job::Dig(count),
        1 if layers => Job::Fill(count),
        2 if v[4].abs() <= FAR_LAYER => Job::Level(v[4]),
        _ => return Err("工程命令的种类或层数不对".into()),
    };
    Ok((area, job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(min: [Coord; 2], max: [Coord; 2]) -> Area {
        Area { min, max }
    }

    #[test]
    fn orders_survive_the_wire() {
        let work = Order::Work(vec![
            (area([-3, 4], [10, 9]), Job::Dig(2)),
            (area([0, 0], [0, 0]), Job::Fill(16)),
            (area([5, 5], [132, 6]), Job::Level(-12)),
        ]);
        let raise = Order::Raise { print: 4, turn: 3 };
        for order in [work, Order::Cancel, Order::Build, Order::BuildHall, raise] {
            assert_eq!(Order::decode(&order.encode()), Ok(order));
        }
    }

    #[test]
    fn orders_reach_the_edge_of_the_world() {
        let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap();
        for x in [-edge, edge - 4] {
            let order = Order::Work(vec![(area([x, -edge], [x + 4, 3 - edge]), Job::Dig(1))]);
            assert_eq!(Order::decode(&order.encode()), Ok(order));
        }
    }

    #[test]
    fn out_of_range_orders_are_refused() {
        let one = |a, j| Order::decode(&Order::Work(vec![(a, j)]).encode());
        let small = area([0, 0], [1, 1]);
        assert!(one(small, Job::Dig(1)).is_ok());
        assert!(one(small, Job::Dig(0)).is_err());
        assert!(one(small, Job::Fill(MAX_LAYERS + 1)).is_err());
        assert!(one(small, Job::Level(Coord::MAX)).is_err());
        assert!(one(area([0, 0], [coord(MAX_SIDE), 0]), Job::Dig(1)).is_err());
        assert!(one(area([3, 0], [0, 0]), Job::Dig(1)).is_err());
        assert!(one(area([Coord::MIN, 0], [Coord::MAX, 0]), Job::Dig(1)).is_err());
        assert!(Order::decode(&[]).is_err());
        assert!(Order::decode(&[0, 1]).is_err());
        assert!(Order::decode(&[BUILD, 1]).is_err());
        assert!(Order::decode(&[BUILD_HALL, 1]).is_err());
        assert!(Order::decode(&[RAISE, 0]).is_err());
        assert!(Order::decode(&[RAISE, 0, 4]).is_err());
        assert!(Order::decode(&[1; 10]).is_err());
        assert!(Order::decode(&[0; 1 + MARK_LEN]).is_err());
    }
}
