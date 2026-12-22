//! 熔星炉成形后会转的部分：炉心外的两道斜环。
//!
//! 它们不在蓝图里，玩家不用搭；成形时由宿主按这里的数据建出来，拆散时消失。格子数据在
//! `data/star_forge_rotors.txt`，由 `tools/gen_star_forge.py` 和蓝图一起生成，挡在转动路上的
//! 静止方块也在那里挖掉，所以倾角要和脚本一致。每行是一段沿 x 的连续格：
//! `名称 y z 起点 长度 键`，以炉心为原点，原点在格角上。

use crate::star_forge_blueprint::block_name;
use mw_world::{BlockId, BlockRegistry};

const DATA: &str = include_str!("../data/star_forge_rotors.txt");

/// 一个会转的部分。朝向都按控制器朝默认方向时算，随整机一起转。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotor {
    /// 名称，也是数据里的键。
    pub id: &'static str,
    /// 先绕 `tilt_axis` 歪多少度，再绕自己的轴转。
    pub tilt_degrees: f64,
    /// 歪向哪边。
    pub tilt_axis: [f64; 3],
    /// 自己格子里的转轴。
    pub axis: [f64; 3],
    /// 多少秒转一圈，负数反着转。暂定值，没有请玩家试过。
    pub lap_seconds: f64,
}

/// 全部会转的部分，次序固定。
pub const STAR_FORGE_ROTORS: [Rotor; 2] = [
    Rotor {
        id: "outer",
        tilt_degrees: 26.0,
        tilt_axis: [0.0, 0.0, 1.0],
        axis: [0.0, 1.0, 0.0],
        lap_seconds: -120.0,
    },
    Rotor {
        id: "inner",
        tilt_degrees: 72.0,
        tilt_axis: [1.0, 0.0, 0.0],
        axis: [0.0, 1.0, 0.0],
        lap_seconds: 60.0,
    },
];

impl Rotor {
    /// 它的全部方块。方块表缺任何一种时返回 `None`。
    #[must_use]
    pub fn cells(&self, registry: &dyn BlockRegistry) -> Option<Vec<([i32; 3], BlockId)>> {
        let mut out = Vec::new();
        for line in DATA.lines() {
            let mut fields = line.split(' ');
            if fields.next()? != self.id {
                continue;
            }
            let mut number = || fields.next()?.parse::<i32>().ok();
            let (y, z, start, len) = (number()?, number()?, number()?, number()?);
            let block = registry.lookup(block_name(fields.next()?)?)?;
            out.extend((start..start + len).map(|x| ([x, y, z], block)));
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 转起来时各部分占据离炉心不同远近的球壳，互相碰不到。
    #[test]
    fn rotors_never_reach_each_other() {
        let mut shells = STAR_FORGE_ROTORS.map(|rotor| {
            let (mut near, mut far) = (f64::MAX, 0.0_f64);
            for line in DATA.lines().filter(|l| l.starts_with(rotor.id)) {
                let v: Vec<i32> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
                for x in v[2]..v[2] + v[3] {
                    let lengths = (0..8).map(|k| {
                        let corner = [x + (k & 1), v[0] + (k >> 1 & 1), v[1] + (k >> 2)];
                        corner.map(|n| f64::from(n * n)).iter().sum::<f64>().sqrt()
                    });
                    for length in lengths {
                        near = near.min(length);
                        far = far.max(length);
                    }
                }
            }
            assert!(near < far, "{}", rotor.id);
            (near, far)
        });
        shells.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(shells.windows(2).all(|w| w[0].1 < w[1].0), "{shells:?}");
    }

    #[test]
    fn every_line_belongs_to_a_known_rotor_and_block() {
        for line in DATA.lines() {
            let (id, _) = line.split_once(' ').unwrap();
            assert!(STAR_FORGE_ROTORS.iter().any(|r| r.id == id), "{line}");
            let key = line.rsplit(' ').next().unwrap();
            assert!(block_name(key).is_some(), "{line}");
        }
    }
}
