//! 把回读的数字换算成每个步骤的耗时和数量。不碰显卡，可以单独测试。

use super::Reading;

/// 一个绘制步骤的显卡耗时。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassTime {
    /// 打点时用的名字，如 `shadow`、`opaque`。
    pub name: &'static str,
    /// 毫秒。
    pub ms: f32,
    /// 只在打开数量统计时有。
    pub counts: Option<PassCounts>,
}

/// 一个绘制步骤画了多少东西。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassCounts {
    /// 顶点着色次数。
    pub vertices: u64,
    /// 裁剪之后留下的三角形数。
    pub triangles: u64,
    /// 像素着色次数。除以画面像素数就是平均每个像素画了几遍。
    pub pixels: u64,
}

/// 时间戳有可能倒退（显卡换频或换队列），这时按 0 算。
fn ms(words: &[u64], from: usize, to: usize, period_ns: f32) -> f32 {
    let at = |i: usize| words.get(i).copied().unwrap_or(0);
    (at(to).saturating_sub(at(from)) as f64 * f64::from(period_ns) / 1.0e6) as f32
}

pub(super) fn read(
    names: &[&'static str],
    counted: &[usize],
    stamps: &[u64],
    counts: &[u64],
    period_ns: f32,
    parts: bool,
) -> Reading {
    let total_ms = ms(stamps, 0, names.len(), period_ns);
    let mut passes: Vec<PassTime> = Vec::new();
    if !parts {
        return Reading { total_ms, passes };
    }
    for (i, &name) in names.iter().enumerate() {
        let time = ms(stamps, i, i + 1, period_ns);
        let mut sum: Option<PassCounts> = None;
        for (_, c) in counted
            .iter()
            .zip(counts.chunks_exact(3))
            .filter(|(&step, _)| step == i)
        {
            let s = sum.get_or_insert_default();
            s.vertices += c[0];
            s.triangles += c[1];
            s.pixels += c[2];
        }
        match passes.iter_mut().find(|p| p.name == name) {
            Some(p) => {
                p.ms += time;
                if let Some(add) = sum {
                    let c = p.counts.get_or_insert_default();
                    c.vertices += add.vertices;
                    c.triangles += add.triangles;
                    c.pixels += add.pixels;
                }
            }
            None => passes.push(PassTime {
                name,
                ms: time,
                counts: sum,
            }),
        }
    }
    Reading { total_ms, passes }
}
