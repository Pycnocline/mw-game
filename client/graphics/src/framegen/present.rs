//! 呈现线程：独占窗口画面，按节奏把真实帧和生成帧送出去，主线程不必等。
//!
//! 图形库只有一条命令队列，铺画面的命令排在已提交的绘制后面。显卡被后一帧占满时，
//! 生成帧会晚到；晚过下一张真实帧就直接丢掉，不让延迟越积越多。
use super::Presented;
use crate::blit::Blit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wgpu::*;

/// 等到最后这一小段改成忙等，避开系统计时的粗糙。
const SPIN: Duration = Duration::from_micros(1500);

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
    error: Mutex<Option<String>>,
}

pub struct Presenter {
    orders: Sender<Order>,
    free: Receiver<usize>,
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
            if let Err(why) = window.serve(&inbox, &done, &theirs) {
                *theirs.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
            }
            window.surface
        });
        Self {
            orders,
            free,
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
        shared: &Shared,
    ) -> Result<(), String> {
        let mut next = inbox.recv().ok();
        while let Some(order) = next.take() {
            match order {
                Order::Stop => return Ok(()),
                Order::Configure(config) => {
                    self.config = config;
                    self.surface.configure(&self.device, &self.config);
                }
                Order::Show(pair) => {
                    if self.present(&pair.real, None)? {
                        shared.real.fetch_add(1, Ordering::Relaxed);
                    }
                    let due = Instant::now();
                    if let Some((extra, after)) = &pair.extra {
                        // 下一张真实帧已经到了，再送生成帧只会让画面倒退着排队。
                        match inbox.try_recv() {
                            Ok(order) => next = Some(order),
                            Err(TryRecvError::Disconnected) => {}
                            Err(TryRecvError::Empty) => {
                                if self.present(extra, Some(due + *after))? {
                                    shared.generated.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                    let _ = done.send(pair.slot);
                }
            }
            if next.is_none() {
                next = inbox.recv().ok();
            }
        }
        Ok(())
    }

    /// 铺到窗口并送出，`due` 是最早的送出时刻。窗口暂时画不了时返回 `false`。
    fn present(&self, image: &TextureView, due: Option<Instant>) -> Result<bool, String> {
        use CurrentSurfaceTexture as Frame;
        let frame = match self.surface.get_current_texture() {
            Frame::Success(t) | Frame::Suboptimal(t) => t,
            Frame::Lost | Frame::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            Frame::Timeout | Frame::Occluded => return Ok(false),
            Frame::Validation => return Err("获取窗口帧时图形校验失败".into()),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.blit
            .draw(&self.device, &mut encoder, image, &view, false);
        self.queue.submit([encoder.finish()]);
        if let Some(due) = due {
            wait_until(due);
        }
        frame.present();
        Ok(true)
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
