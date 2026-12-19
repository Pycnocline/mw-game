//! 无头流式加载基准（用于 #1076 对比）：
//! `cargo test --release --manifest-path client/Cargo.toml -p mw-stream --test bench_stream -- --ignored --nocapture`

mod common;

use common::{settle, streamer, Shown};
use mw_world::{BlockPos, AIR};
use std::time::Instant;

const START: BlockPos = BlockPos::new(8, 70, 8);
const SEED: i64 = 1076;
const RH: i32 = 6;
const RV: i32 = 3;

fn run_case(threads: usize) {
    let mut s = streamer(SEED, threads, RH, RV);
    let mut shown = Shown::default();
    let t0 = Instant::now();
    let mut frames = 0u32;
    loop {
        shown.apply(s.update(START));
        frames += 1;
        if s.is_idle() {
            shown.apply(s.update(START));
            frames += 1;
            if s.is_idle() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let settle_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let st = s.timings();
    let peaks = st.queue_peaks;

    // 连续敲 10 次方块测量编辑到网格重建的延迟。
    let base = BlockPos::new(8, 60, 8);
    let mut edit_total_ms = 0.0;
    let mut edit_max_ms = 0.0f64;
    for i in 0..10 {
        let p = base.offset([i, 0, 0]);
        let old = s.world().block_or_air(p);
        let next = if old == AIR {
            mw_world::BlockId(1)
        } else {
            AIR
        };
        let te = Instant::now();
        s.world_mut().set_block(p, next);
        s.mark_interactive(p);
        settle(&mut s, START, &mut shown);
        let ms = te.elapsed().as_secs_f64() * 1000.0;
        edit_total_ms += ms;
        edit_max_ms = edit_max_ms.max(ms);
    }

    eprintln!(
        "BENCH_STREAM threads={threads} r={RH}/{RV} loaded={} frames={frames} settle_ms={settle_ms:.2} \
wtm_peak={} light_peak={} mesh_peak={} gen_peak={} \
w_gen={}ms/{}j w_light={}ms/{}j w_mesh={}ms/{}j \
plan_ms={:.2} light_ms={:.2} meshes_ms={:.2} \
edit_mean_ms={:.2} edit_max_ms={:.2}",
        s.stats().loaded,
        peaks.waiting_to_mesh,
        peaks.lighting,
        peaks.meshing,
        peaks.generating,
        st.worker_ms[0],
        st.worker_jobs[0],
        st.worker_ms[1],
        st.worker_jobs[1],
        st.worker_ms[2],
        st.worker_jobs[2],
        st.plan.as_secs_f64() * 1000.0,
        st.light.as_secs_f64() * 1000.0,
        st.meshes.as_secs_f64() * 1000.0,
        edit_total_ms / 10.0,
        edit_max_ms,
    );
}

#[test]
#[ignore]
fn bench_stream_pipeline() {
    for threads in [1, 2, 4] {
        run_case(threads);
    }
}
