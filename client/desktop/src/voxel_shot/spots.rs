//! 截图机位的读取。

use std::env;

pub struct Spot {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// 读 `MW_AT`：分号隔开的机位，每个是 x,z,偏航[,俯仰]，角度按度。没设时为空。
pub fn spots() -> Result<Vec<Spot>, String> {
    let Ok(text) = env::var("MW_AT") else {
        return Ok(Vec::new());
    };
    text.split(';')
        .map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            match v[..] {
                [x, z, yaw] => Ok(Spot {
                    x,
                    z,
                    yaw,
                    pitch: -0.05,
                }),
                [x, z, yaw, pitch] => Ok(Spot {
                    x,
                    z,
                    yaw,
                    pitch: pitch.to_radians(),
                }),
                _ => Err(format!("MW_AT 的机位格式应为 x,z,偏航：{s}")),
            }
        })
        .collect()
}
