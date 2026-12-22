//! 时间线录制的开关：随开发者探针一起打开，卡顿时自动存下前后几秒。
//!
//! 文件在探针目录的 `trace` 子目录下，见 `docs/guides/devtools.md`。

mod away;
mod net;

pub use away::{begin, hidden, waited};

use mw_graphics::{MemoryProbe, Renderer};
use mw_net::Traffic;
use mw_telemetry::trace::{self, plot, Flight, Site};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// 超过这么多毫秒的一帧算卡顿，约等于连丢两帧。
const HITCH_MS: u32 = 50;
/// 最多留最近几份，每份几百 KB 到几 MB。
const KEEP: usize = 8;

static FLIGHT: OnceLock<Mutex<Flight>> = OnceLock::new();

/// 没编译录制时什么也不做。
pub fn start() {
    if !trace::AVAILABLE {
        return;
    }
    trace::set_recording(true);
    let dir = mw_telemetry::probe::trace_dir();
    let meta = vec![("版本".to_owned(), crate::build_tag())];
    let _ = FLIGHT.set(Mutex::new(Flight::new(dir, HITCH_MS, KEEP, meta)));
}

/// 每帧展示后调用一次。
pub fn frame() {
    let idle = away::take();
    if let Some(mut flight) = FLIGHT.get().and_then(|f| f.lock().ok()) {
        flight.frame(trace::frame().map(|ns| ns.saturating_sub(idle)));
    }
}

/// 内存、显存和区块数每隔这么久取一次样。
const EVERY: Duration = Duration::from_secs(1);

/// 主线程交给取样线程的东西。
struct Job {
    chunks: usize,
    meshes: usize,
    memory: MemoryProbe,
    net: Option<Arc<Traffic>>,
}

struct Sampler {
    last: Instant,
    jobs: SyncSender<Job>,
}

static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

/// 每帧调用，到时间才取样。没在录制时什么也不做。
///
/// 清点显存要几毫秒，放在主线程里会每秒顿一下，所以交给后台线程。那个线程只写数值，
/// 缓冲不会被密集的分段冲掉，能往回看十来分钟。
pub fn sample(chunks: usize, meshes: usize, gpu: &Renderer, net: Option<Arc<Traffic>>) {
    if !trace::recording() {
        return;
    }
    let Ok(mut slot) = SAMPLER.lock() else { return };
    if slot.as_ref().is_some_and(|s| s.last.elapsed() < EVERY) {
        return;
    }
    let sampler = slot.get_or_insert_with(|| {
        let (jobs, inbox) = sync_channel(1);
        // 开不了线程就没有曲线，不影响别的。
        let _ = std::thread::Builder::new()
            .name("数值取样".into())
            .spawn(move || work(&inbox));
        Sampler {
            last: Instant::now(),
            jobs,
        }
    });
    sampler.last = Instant::now();
    // 上一次还没做完就跳过这一次。
    let _ = sampler.jobs.try_send(Job {
        chunks,
        meshes,
        memory: gpu.memory_probe(),
        net,
    });
}

fn work(inbox: &Receiver<Job>) {
    static CHUNKS: Site = Site::new("world.chunks", "", 0);
    static MESHES: Site = Site::new("world.meshes", "", 0);
    static PROCESS: Site = Site::new("mem.process", "", 0);
    static USED: Site = Site::new("mem.gpu", "", 0);
    static RESERVED: Site = Site::new("mem.gpu.reserved", "", 0);
    let mut groups: Vec<&'static Site> = Vec::new();
    let mut net = net::Curves::default();
    for job in inbox {
        if let Some(traffic) = &job.net {
            net.sample(traffic);
        }
        plot(&CHUNKS, job.chunks as f64);
        plot(&MESHES, job.meshes as f64);
        if let Some(bytes) = mw_telemetry::process_memory() {
            plot(&PROCESS, bytes as f64);
        }
        let Some(memory) = job.memory.read() else {
            continue;
        };
        plot(&USED, memory.used as f64);
        plot(&RESERVED, memory.reserved as f64);
        if groups.is_empty() {
            // 用途只有固定的十几个，次序不变，名字留到进程结束。
            let site = |name: &str| Site::named(Box::leak(format!("mem.gpu.{name}").into()));
            groups = memory.groups.iter().map(|g| site(&g.name)).collect();
        }
        for (site, group) in groups.iter().zip(&memory.groups) {
            plot(site, group.bytes as f64);
        }
    }
}
