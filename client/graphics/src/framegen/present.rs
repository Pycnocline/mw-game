//! 呈现线程：独占窗口画面，按节奏把真实帧和生成帧送出去，主线程不必等。
//!
//! 图形库只有一条命令队列，先提交的先画。推算的画面必须在主线程提交下一帧之前就铺到窗口贴图上，
//! 否则显卡占满时它要等下一帧画完才能送出，等于没插。所以两张画面的铺放命令一起排进队列后，
//! 主线程才能提交下一帧（[`Presenter::wait_turn`]）；录制不用等。
//! 送出的时刻从显卡真正画完那一刻算起，不从提交算起。
use super::Presented;
use crate::blit::Blit;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wgpu::*;

/// 等到最后这一小段改成忙等，避开系统计时的粗糙。
const SPIN: Duration = Duration::from_micros(1500);

/// 每隔这么久看一眼显卡画完没有。
const PEEK: Duration = Duration::from_micros(200);
/// 等这么久还没画完就不等了，直接送出。
const LOST: Duration = Duration::from_millis(500);

/// 间隔长过它就是断开过，不并进平均。
const BREAK: Duration = Duration::from_secs(1);

/// 一份待送出的画面。
pub struct Pair {
    pub slot: usize,
    pub real: TextureView,
    /// 生成帧，和真实帧送出后隔多久送它。
    pub extra: Option<(TextureView, Duration)>,
}

enum Order {
    Show(Pair),
    Configure(SurfaceConfiguration),
    Stop,
}

#[derive(Default)]
struct Shared {
    real: AtomicU64,
    generated: AtomicU64,
    /// 真实帧到生成帧、生成帧到真实帧的平均间隔，微秒；0 表示还没有。
    gaps: [AtomicU32; 2],
    error: Mutex<Option<String>>,
}

impl Shared {
    /// 把一次间隔并进平均值。断开过的不算。
    fn note(&self, which: usize, gap: Duration) {
        if gap > BREAK {
            return;
        }
        let us = gap.as_micros() as u32;
        let old = self.gaps[which].load(Ordering::Relaxed);
        let new = if old == 0 { us } else { (old * 15 + us) / 16 };
        self.gaps[which].store(new.max(1), Ordering::Relaxed);
    }
}

pub struct Presenter {
    orders: Sender<Order>,
    free: Receiver<usize>,
    turn: Receiver<()>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Surface<'static>>>,
}

impl Presenter {
    /// 接管窗口画面。`slots` 份画面一开始都空着。
    pub fn start(
        (device, queue): (Device, Queue),
        surface: Surface<'static>,
        config: SurfaceConfiguration,
        slots: usize,
    ) -> Self {
        let (orders, inbox) = channel();
        let (done, free) = channel();
        for slot in 0..slots {
            let _ = done.send(slot);
        }
        let (pass, turn) = channel();
        let _ = pass.send(());
        let shared = Arc::new(Shared::default());
        let theirs = shared.clone();
        let thread = std::thread::spawn(move || {
            let mut window = Window {
                blit: Blit::new(&device, config.format),
                device,
                queue,
                surface,
                config,
            };
            if let Err(why) = window.serve(&inbox, &done, &pass, &theirs) {
                *theirs.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
            }
            window.surface
        });
        Self {
            orders,
            free,
            turn,
            shared,
            thread: Some(thread),
        }
    }

    /// 等一份空闲的画面。呈现线程停下时返回原因。
    pub fn free_slot(&self) -> Result<usize, String> {
        self.free.recv().map_err(|_| {
            let mut error = self.shared.error.lock().unwrap_or_else(|e| e.into_inner());
            error.take().unwrap_or_else(|| "呈现线程意外停止".into())
        })
    }

    /// 等上一帧要铺的画面都排进命令队列，每帧提交前调用一次。
    pub fn wait_turn(&self) {
        // 线程停了的话，下一次 `free_slot` 会报告原因。
        let _ = self.turn.recv();
    }

    pub fn show(&self, pair: Pair) {
        // 线程停了的话，下一次 `free_slot` 会报告原因。
        let _ = self.orders.send(Order::Show(pair));
    }

    /// 用来通知线程换尺寸或呈现模式，排在已交出的画面之后生效。
    pub fn configure(&self) -> impl Fn(SurfaceConfiguration) + 'static {
        let orders = self.orders.clone();
        move |config| {
            let _ = orders.send(Order::Configure(config));
        }
    }

    pub fn presented(&self) -> Presented {
        Presented {
            real: self.shared.real.load(Ordering::Relaxed),
            generated: self.shared.generated.load(Ordering::Relaxed),
        }
    }

    /// 两种间隔各多少毫秒，见 `Renderer::presented_gaps`。
    pub fn gaps(&self) -> Option<[f32; 2]> {
        let [a, b] = [0, 1].map(|i| self.shared.gaps[i].load(Ordering::Relaxed));
        (a > 0 && b > 0).then_some([a, b].map(|us| us as f32 / 1000.))
    }

    /// 送完手里的画面后停下，交还窗口画面。
    pub fn stop(mut self) -> Option<Surface<'static>> {
        self.join()
    }

    fn join(&mut self) -> Option<Surface<'static>> {
        let _ = self.orders.send(Order::Stop);
        self.thread.take()?.join().ok()
    }
}

/// 程序退出时也要等线程停下，不能让它在图形设备关闭时还在呈现。
impl Drop for Presenter {
    fn drop(&mut self) {
        self.join();
    }
}

struct Window {
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    blit: Blit,
}

impl Window {
    fn serve(
        &mut self,
        inbox: &Receiver<Order>,
        done: &Sender<usize>,
        turn: &Sender<()>,
        shared: &Shared,
    ) -> Result<(), String> {
        // 上一张生成帧送出的时刻。
        let mut last: Option<Instant> = None;
        while let Ok(order) = inbox.recv() {
            match order {
                Order::Stop => return Ok(()),
                Order::Configure(config) => {
                    self.config = config;
                    self.surface.configure(&self.device, &self.config);
                }
                Order::Show(pair) => {
                    if self.lay(&pair.real)?.map(SurfaceTexture::present).is_some() {
                        shared.real.fetch_add(1, Ordering::Relaxed);
                    }
                    let extra = match &pair.extra {
                        Some((image, after)) => self.lay(image)?.map(|frame| (frame, *after)),
                        None => None,
                    };
                    // 要在放行主线程之前登记，不然会把下一帧也算进去。
                    let drawn = extra.is_some().then(|| self.drawn());
                    let _ = turn.send(());
                    if let (Some((frame, after)), Some(drawn)) = (extra, drawn) {
                        let at = self.wait_drawn(&drawn);
                        if let Some(last) = last {
                            shared.note(1, at.saturating_duration_since(last));
                        }
                        wait_until(at + after);
                        frame.present();
                        last = Some(Instant::now());
                        shared.note(0, at.elapsed());
                        shared.generated.fetch_add(1, Ordering::Relaxed);
                    }
                    let _ = done.send(pair.slot);
                }
            }
        }
        Ok(())
    }

    /// 把画面铺到下一张窗口贴图上，还不送出。窗口暂时画不了时返回 `None`。
    fn lay(&self, image: &TextureView) -> Result<Option<SurfaceTexture>, String> {
        use CurrentSurfaceTexture as Frame;
        let frame = match self.surface.get_current_texture() {
            Frame::Success(t) | Frame::Suboptimal(t) => t,
            Frame::Lost | Frame::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(None);
            }
            Frame::Timeout | Frame::Occluded => return Ok(None),
            Frame::Validation => return Err("获取窗口帧时图形校验失败".into()),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.blit
            .draw(&self.device, &mut encoder, image, &view, false);
        self.queue.submit([encoder.finish()]);
        Ok(Some(frame))
    }

    /// 已经提交的命令全部画完时，从返回的通道里收到那一刻。
    fn drawn(&self) -> Receiver<Instant> {
        let (tell, drawn) = channel();
        self.queue.on_submitted_work_done(move || {
            let _ = tell.send(Instant::now());
        });
        drawn
    }

    /// 等显卡画完。不用图形库的阻塞等待：它等的时候占着锁，主线程提交不了下一帧。
    fn wait_drawn(&self, drawn: &Receiver<Instant>) -> Instant {
        let start = Instant::now();
        while start.elapsed() < LOST {
            let _ = self.device.poll(PollType::Poll);
            match drawn.try_recv() {
                Ok(at) => return at,
                Err(TryRecvError::Empty) => std::thread::sleep(PEEK),
                Err(TryRecvError::Disconnected) => break,
            }
        }
        Instant::now()
    }
}

fn wait_until(due: Instant) {
    if let Some(rest) = due.checked_duration_since(Instant::now() + SPIN) {
        std::thread::sleep(rest);
    }
    while Instant::now() < due {
        std::hint::spin_loop();
    }
}
