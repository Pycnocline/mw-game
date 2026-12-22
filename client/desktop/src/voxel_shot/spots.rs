//! 截图机位的读取。

use std::env;

pub struct Spot {
    pub x: f32,
    /// 从这么高落下。
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// 读 `MW_AT`：分号隔开的机位，每个是 x,z,偏航[,俯仰]，角度按度。没设时为空。
/// 每个机位从 200 格高落下，那里的区块多半是重新加载的；`MW_DROP` 换个高度，
/// 贴着地面换机位时就和走过去一样，看得到粗细网格切换留下的痕迹。
pub fn spots() -> Result<Vec<Spot>, String> {
    let Ok(text) = env::var("MW_AT") else {
        return Ok(Vec::new());
    };
    let y = env::var("MW_DROP").ok().and_then(|v| v.parse().ok());
    let y = y.unwrap_or(200.);
    text.split(';')
        .map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            match v[..] {
                [x, z, yaw] => Ok(Spot {
                    x,
                    y,
                    z,
                    yaw,
                    pitch: -0.05,
                }),
                [x, z, yaw, pitch] => Ok(Spot {
                    x,
                    y,
                    z,
                    yaw,
                    pitch: pitch.to_radians(),
                }),
                _ => Err(format!("MW_AT 的机位格式应为 x,z,偏航：{s}")),
            }
        })
        .collect()
}
