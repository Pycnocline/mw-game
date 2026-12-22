//! 游戏里按 F3+P：在玩家现在的位置采样，导出和 `--gpu-bench` 同样格式的报告，另加一张截图。
//!
//! 每画完一帧调一次 [`Export::after_draw`]，不额外画帧，也不等显卡，所以量到的就是玩的时候的样子。

use super::case::Case;
use super::report::{self, Counts, Head, Series};
use super::stats::Sample;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// 开始时跳过几帧：计时结果晚两三帧才取回。
const SKIP: usize = 8;
const FRAMES: usize = 240;
/// 帧率很低时采够这么久、且不少于这么多帧就停，不让人干等。
const LONG_ENOUGH: Duration = Duration::from_secs(10);
const FEWEST: usize = 24;
/// 数量统计拖慢画面，所以放在采样之后，等它的结果取回来就停。
const COUNTING: usize = 8;

/// 导出时要记下的游戏状态。
pub struct Scene {
    /// 窗口大小，像素。
    pub size: [u32; 2],
    /// 渲染比例，1 为原尺寸。
    pub scale: f32,
    pub glow: bool,
    /// 视距，单位区块。
    pub radius: i32,
    /// 写进报告的位置、朝向和时间。
    pub place: String,
}

/// 调用方要做的事。
#[derive(Debug, PartialEq)]
pub enum Event {
    Started,
    /// 报告写好了，在这个目录里；下一帧把截图存到 [`Export::take_shot`]。
    Saved(PathBuf),
    Failed(String),
}

/// 一次导出的进度。没在导出时每帧只判断一次。
#[derive(Default)]
pub struct Export {
    asked: bool,
    run: Option<Run>,
    shot: Option<PathBuf>,
}

struct Run {
    since: Instant,
    drawn: usize,
    /// 采样结束时画到第几帧。
    sampled: Option<usize>,
    samples: Vec<Sample>,
    redraws: usize,
}

impl Export {
    /// 开始一次导出；正在导出时忽略。
    pub fn request(&mut self) {
        self.asked |= self.run.is_none();
    }

    /// 有截图等着存。延后展示的画面不能带截图，调用方这一帧要直接画。
    pub fn wants_shot(&self) -> bool {
        self.shot.is_some()
    }

    /// 报告写完后要存的截图。
    pub fn take_shot(&mut self) -> Option<PathBuf> {
        self.shot.take()
    }

    /// 画完一帧后调用。`scene` 只在写报告时才取。
    pub fn after_draw(
        &mut self,
        gpu: &mut Renderer,
        scene: impl FnOnce() -> Scene,
    ) -> Option<Event> {
        if std::mem::take(&mut self.asked) {
            self.run = Some(Run {
                since: Instant::now(),
                drawn: 0,
                sampled: None,
                samples: Vec::with_capacity(FRAMES),
                redraws: 0,
            });
            return Some(Event::Started);
        }
        let run = self.run.as_mut()?;
        run.drawn += 1;
        if run.drawn <= SKIP {
            run.redraws = redraws(gpu);
            return None;
        }
        let Some(sampled) = run.sampled else {
            let now = redraws(gpu);
            let redrew = now > std::mem::replace(&mut run.redraws, now);
            run.samples.push(sample(gpu, redrew));
            if enough(run.samples.len(), run.since.elapsed()) {
                run.sampled = Some(run.drawn);
                gpu.set_gpu_counting(true);
            }
            return None;
        };
        if run.drawn < sampled + COUNTING {
            return None;
        }
        let samples = std::mem::take(&mut run.samples);
        self.run = None;
        let saved = save(gpu, &scene(), samples);
        gpu.set_gpu_counting(false);
        Some(match saved {
            Ok(dir) => {
                self.shot = Some(dir.join("live.png"));
                Event::Saved(dir)
            }
            Err(e) => Event::Failed(e),
        })
    }
}

fn enough(frames: usize, spent: Duration) -> bool {
    frames >= FRAMES || (frames >= FEWEST && spent >= LONG_ENOUGH)
}

fn redraws(gpu: &Renderer) -> usize {
    gpu.voxel_stats().map_or(0, |v| v.shadow_redraws as usize)
}

fn sample(gpu: &Renderer, redrew_shadow: bool) -> Sample {
    let t = gpu.draw_times();
    Sample {
        // 不算等垂直同步的那两段。
        cpu_ms: t.scene + t.hud + t.submit,
        gpu_ms: gpu.gpu_ms(),
        passes: gpu.gpu_passes().iter().map(|p| (p.name, p.ms)).collect(),
        redrew_shadow,
    }
}

fn save(gpu: &mut Renderer, scene: &Scene, samples: Vec<Sample>) -> Result<PathBuf, String> {
    let tier = gpu.voxels().map_or(Tier::Baseline, |(v, _)| v.tier());
    let case = Case::new(scene.size, tier, scene.scale, scene.glow);
    let stats = gpu.voxel_stats().unwrap_or_default();
    let series = Series {
        station: "live",
        title: "玩家当前位置",
        drawn_chunks: stats.drawn_chunks,
        draw_calls: stats.draw_calls,
        samples_per_pixel: gpu.samples(),
        counts: Counts::of(gpu, &case),
        memory: gpu.gpu_memory().unwrap_or_default(),
        pages: gpu.chunk_pages().unwrap_or_default(),
        rounds: vec![samples],
        case,
    };
    let notes = vec![
        format!("在游戏里导出：{}。", scene.place),
        "只有一遍，适合看时间花在哪；要判断改动快了没有，用固定机位的 `--gpu-bench`。".into(),
    ];
    let head = Head::new(gpu.gpu_report(), 1, scene.radius, notes);
    let stamp = crate::storage::unix_now().to_string();
    let dir = crate::storage::directory()?.join("gpu-live").join(stamp);
    report::write(&dir, &head, &[series])?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_machines_stop_by_time_but_never_with_too_few_frames() {
        let s = Duration::from_secs;
        assert!(enough(FRAMES, s(1)) && !enough(FRAMES - 1, s(1)));
        assert!(enough(FEWEST, s(11)) && !enough(FEWEST - 1, s(99)));
    }

    #[test]
    fn a_pending_shot_is_announced_until_it_is_taken() {
        let mut export = Export::default();
        assert!(!export.wants_shot());
        export.shot = Some("live.png".into());
        assert!(export.wants_shot());
        assert_eq!(export.take_shot(), Some("live.png".into()));
        assert!(!export.wants_shot());
    }
}
