//! 取窗口画面之前，先等显卡把积下的帧画到只剩一两帧。
//!
//! 图形库取画面时最多等一秒，等不到就当显卡已经丢失，之后什么都画不了。
//! 手机上第一次用到某个着色器时，一帧可能要画好几秒，所以先在这里等，这里不限时间。
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wgpu::{Device, PollType, SubmissionIndex};

/// 等一帧超过这么久，说明显卡正忙不过来，把后面那帧也等完。
const SLOW: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Backlog {
    /// 还没确认画完的最近两帧，旧的在前。
    frames: Mutex<[Option<SubmissionIndex>; 2]>,
    /// 显卡丢失的原因，只记第一次。
    lost: Arc<OnceLock<String>>,
}

impl Backlog {
    /// 从现在起记下 `device` 丢失的原因。
    pub fn watch(device: &Device) -> Self {
        let backlog = Self::default();
        let lost = backlog.lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            let _ = lost.set(format!("{reason:?} {message}"));
        });
        backlog
    }

    pub fn submitted(&self, index: SubmissionIndex) {
        let mut frames = self.frames.lock().unwrap();
        *frames = [frames[1].take(), Some(index)];
    }

    /// 等到最多只剩上一帧没画完；显卡很慢时连上一帧也等。
    pub fn settle(&self, device: &Device) {
        let [old, last] = &mut *self.frames.lock().unwrap();
        let start = Instant::now();
        wait(device, old.take());
        if start.elapsed() > SLOW {
            wait(device, last.take());
        }
    }

    pub fn lost(&self) -> Option<&str> {
        self.lost.get().map(String::as_str)
    }
}

fn wait(device: &Device, index: Option<SubmissionIndex>) {
    if index.is_some() {
        // 出错时显卡已经丢失，接下来取画面会报出来。
        let _ = device.poll(PollType::Wait {
            submission_index: index,
            timeout: None,
        });
    }
}
