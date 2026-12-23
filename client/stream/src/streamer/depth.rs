//! 各种后台任务的在途数量。结果每帧只收一次，新任务也每帧只派一次：在途太少，工作线程很快做完，
//! 剩下的时间都在等下一帧。所以按帧间隔和任务的平均耗时，派够大约一帧的活。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// 任务种类，次序与 `worker_ns` 相同。
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Generate,
    Light,
    Mesh,
}

/// 帧间隔按这个上限算。偶尔停顿很久之后，不必补派那么久的活。
const LONGEST_FRAME: Duration = Duration::from_millis(50);
/// 在途数量最多放大到基数的多少倍。
pub(super) const MOST: usize = 16;

/// 主线程每帧的工作量基数是按这么长的一帧定的，帧更长时按比例放宽。
const BASE_FRAME: Duration = Duration::from_millis(8);

/// 最近的帧间隔和各种任务的平均耗时。
#[derive(Default)]
pub(super) struct Depth {
    last: Option<Instant>,
    /// 平滑后的帧间隔。
    frame: Duration,
    /// 各种任务的平均耗时，还没做过时为零。
    job: [Duration; 3],
}

impl Depth {
    /// 每次 `update` 开头调用一次。
    pub(super) fn tick(&mut self, now: Instant, worker_ns: &[AtomicU64; 6]) {
        if let Some(last) = self.last.replace(now) {
            let frame = now.duration_since(last).min(LONGEST_FRAME);
            self.frame = (self.frame * 3 + frame) / 4;
        }
        for (kind, job) in self.job.iter_mut().enumerate() {
            let [ns, jobs] = [kind, kind + 3].map(|i| worker_ns[i].load(Ordering::Relaxed));
            *job = Duration::from_nanos(ns.checked_div(jobs).unwrap_or(0));
        }
    }

    /// 主线程一帧做多少件事：帧长不超过 [`BASE_FRAME`] 时是 `base`，更长时按比例增加。
    pub(super) fn per_frame(&self, base: usize) -> usize {
        let scaled = self.frame.as_nanos() * base as u128 / BASE_FRAME.as_nanos();
        usize::try_from(scaled).unwrap_or(base).max(base)
    }

    /// 主线程一帧花多久：同样按帧长放宽，占一帧的比例不变。
    pub(super) fn time_per_frame(&self, base: Duration) -> Duration {
        base.max(base.mul_f64(self.frame.div_duration_f64(BASE_FRAME)))
    }

    /// `threads` 个线程、基数为 `base` 时，这种任务同时最多派多少个。不少于 `base`。
    pub(super) fn limit(&self, kind: Kind, threads: usize, base: usize) -> usize {
        let job = self.job[kind as usize].as_nanos();
        let per_frame = (self.frame.as_nanos() * threads as u128).checked_div(job);
        let wanted = usize::try_from(per_frame.unwrap_or(0)).unwrap_or(usize::MAX);
        wanted.clamp(base, base * MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 帧间隔稳定在 `frame_ms`、网格任务平均 `job_us` 时，4 线程基数 16 的在途上限。
    fn mesh_limit(frame_ms: u64, job_us: u64) -> usize {
        let ns: [AtomicU64; 6] = Default::default();
        ns[2].store(job_us * 1000 * 10, Ordering::Relaxed);
        ns[5].store(10, Ordering::Relaxed);
        let (mut depth, start) = (Depth::default(), Instant::now());
        for i in 0..60 {
            depth.tick(start + Duration::from_millis(frame_ms * i), &ns);
        }
        depth.limit(Kind::Mesh, 4, 16)
    }

    #[test]
    fn longer_frames_and_shorter_jobs_get_more_in_flight() {
        assert!((60..=64).contains(&mesh_limit(16, 1000)), "一帧能做 64 个");
        assert!((120..=128).contains(&mesh_limit(32, 1000)));
        assert_eq!(mesh_limit(1, 1000), 16, "帧很短时就是基数");
        assert_eq!(mesh_limit(16, 10), 256, "不超过上限");
        assert_eq!(mesh_limit(5000, 1000), mesh_limit(50, 1000), "停顿不算");
    }

    #[test]
    fn main_thread_work_grows_only_with_long_frames() {
        let work = |frame| {
            let depth = Depth {
                frame: Duration::from_millis(frame),
                ..Depth::default()
            };
            depth.per_frame(24)
        };
        assert_eq!([0, 4, 8, 16, 32].map(work), [24, 24, 24, 48, 96]);
    }

    #[test]
    fn nothing_measured_yet_means_the_base() {
        assert_eq!(Depth::default().limit(Kind::Generate, 4, 16), 16);
    }
}
