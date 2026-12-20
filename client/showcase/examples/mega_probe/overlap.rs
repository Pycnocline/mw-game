//! 用上个完整场景在调用线程模拟一次有界展示，计时包括等待工作线程退出。
use super::{Duration, FrameInput, VoxelGame};
use mw_play::FrameOutput;

#[derive(Default)]
pub(super) struct Display {
    previous: Option<FrameOutput>,
    presentation: Vec<u64>,
    wait: Vec<u64>,
    simulation: Vec<u64>,
    parallel: usize,
}

impl Display {
    pub(super) fn frame(
        &mut self,
        game: &mut VoxelGame,
        input: &FrameInput,
        dt: f32,
        micros: Option<usize>,
        sample: bool,
    ) {
        let Some(us) = micros else {
            self.previous = Some(game.frame(input, dt));
            return;
        };
        let (next, (), timing) = game.frame_overlapped(input, dt, || {
            if let Some(frame) = &self.previous {
                std::hint::black_box((&frame.camera, &frame.meshes, &frame.actors));
            }
            if us != 0 {
                std::thread::sleep(Duration::from_micros(us as u64));
            }
        });
        self.previous = Some(next);
        if sample {
            self.parallel += usize::from(timing.overlapped);
            self.presentation
                .push(timing.presentation.as_nanos() as u64);
            self.wait.push(timing.wait.as_nanos() as u64);
            self.simulation.push(timing.simulation.as_nanos() as u64);
        }
    }

    pub(super) fn report(self) {
        if !self.wait.is_empty() {
            println!("overlapped_frames={}", self.parallel);
            report("overlap.simulation", self.simulation);
            report("overlap.presentation", self.presentation);
            report("overlap.wait", self.wait);
        }
    }
}

pub(super) fn report(name: &str, mut samples: Vec<u64>) {
    samples.sort_unstable();
    let n = samples.len();
    let avg = samples.iter().sum::<u64>() as f64 / n as f64;
    let p99 = samples[(n * 99).div_ceil(100) - 1];
    println!(
        "part={name} mean_ms={:.6} p99_ms={:.6} max_ms={:.6}",
        avg / 1e6,
        p99 as f64 / 1e6,
        samples[n - 1] as f64 / 1e6
    );
}
