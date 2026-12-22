//! 帧阶段基准的样本与报告：每轮取分位数，再取各轮的中位数和离散度。

use glam::Vec3;
use mw_graphics::{DrawTimes, Renderer, VoxelStats};
use std::time::Duration;

const PHASES: [&str; 12] = [
    "准备合计",
    "剔除",
    "排序",
    "批计划",
    "写缓冲",
    "场景合计",
    "界面布局",
    "界面网格化",
    "界面上传",
    "界面记录",
    "界面合计",
    "全部",
];

/// 一轮里每个阶段的逐帧耗时，微秒。
#[derive(Default)]
pub struct Samples([Vec<f32>; PHASES.len()]);

impl Samples {
    pub fn push(&mut self, layout: Duration, t: DrawTimes) {
        let d = t.detail;
        let layout = layout.as_secs_f32() * 1000.;
        let row = [
            d.prepare(),
            d.cull,
            d.sort,
            d.batch,
            d.write,
            t.scene,
            layout,
            d.hud_mesh,
            d.hud_upload,
            d.hud_record,
            layout + t.hud,
            layout + t.scene + t.hud,
        ];
        for (list, ms) in self.0.iter_mut().zip(row) {
            list.push(ms * 1000.);
        }
    }
}

/// 升序第 `p` 千分位，口径与 `mw_play::bench` 相同（向上取整）。
fn at(sorted: &[f32], p: usize) -> f32 {
    let i = (sorted.len() * p).div_ceil(1000).saturating_sub(1);
    sorted.get(i).copied().unwrap_or(0.)
}

/// 中位数，以及最大最小之差的一半。
fn spread(mut v: Vec<f32>) -> (f32, f32) {
    v.sort_by(f32::total_cmp);
    let half = v.last().zip(v.first()).map_or(0., |(a, b)| (a - b) / 2.);
    (at(&v, 500), half)
}

pub fn header(
    gpu: &Renderer,
    (size, ratio): ([f32; 2], f32),
    eye: Vec3,
    frames: usize,
    rounds: usize,
) -> String {
    let r = gpu.gpu_report();
    format!(
        "# 帧阶段基准\n\n- 显卡：{}（{}），界面 {}×{}，像素比 {ratio}，相机 {eye}\n- 每轮 {frames} 帧，共 {rounds} 轮。数字是各轮分位数的中位数，± 是各轮极差的一半，单位微秒。\n",
        r.name, r.backend, size[0], size[1]
    )
}

pub fn rows(name: &str, stats: Option<VoxelStats>, rounds: &[Samples]) -> String {
    let s = stats.unwrap_or_default();
    let mut out = format!(
        "\n## {name}\n\n可见区块 {}，绘制调用 {}，缓冲页 {}\n\n| 阶段 | P50 | ± | P99 | ± | 最大 |\n|---|---:|---:|---:|---:|---:|\n",
        s.visible_chunks, s.draw_calls, s.arena_pages
    );
    for (i, phase) in PHASES.iter().enumerate() {
        let sorted: Vec<Vec<f32>> = rounds
            .iter()
            .map(|r| {
                let mut v = r.0[i].clone();
                v.sort_by(f32::total_cmp);
                v
            })
            .collect();
        let of = |p| spread(sorted.iter().map(|v| at(v, p)).collect());
        let ((p50, e50), (p99, e99), (max, _)) = (of(500), of(990), of(1000));
        out += &format!("| {phase} | {p50:.1} | {e50:.1} | {p99:.1} | {e99:.1} | {max:.1} |\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_round_up_and_spread_is_half_the_range() {
        let v: Vec<f32> = (1..=200).map(|n| n as f32).collect();
        assert_eq!((at(&v, 500), at(&v, 990), at(&v, 1000)), (100., 198., 200.));
        assert_eq!(at(&[], 500), 0.);
        assert_eq!(spread(vec![5., 1., 3.]), (3., 2.));
    }
}
