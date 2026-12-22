//! 取窗口画面之前，先看显卡积下的帧画完没有；没画完就跳过这一帧。
//!
//! 图形库取画面时最多等一秒，等不到就当显卡已经丢失，之后什么都画不了。
//! 手机上第一次用到某个着色器时，一帧可能要画好几秒，所以先在这里确认。
//! 每次只等一小会儿：一直等的话收不到操作，系统会以为程序死了。
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use wgpu::{Device, PollError, PollType, SubmissionIndex};

/// 一次最多等这么久。等满了还没画完，说明显卡忙不过来，后面那帧也要画完才继续。
const PATIENCE: Duration = Duration::from_millis(100);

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

    /// 最多只剩上一帧没画完时为真，可以接着画。为假时跳过这一帧，下次再问。
    pub fn settled(&self, device: &Device) -> bool {
        let [old, last] = &mut *self.frames.lock().unwrap();
        let Some(index) = old.take() else { return true };
        if done(device, index.clone()) {
            return true;
        }
        // 挪走上一帧、等它画完才放行，免得刚追上又积下来。
        *old = Some(last.take().unwrap_or(index));
        false
    }

    pub fn lost(&self) -> Option<&str> {
        self.lost.get().map(String::as_str)
    }
}

/// 等 `index` 画完，最多等 [`PATIENCE`]。出别的错时显卡已经丢失，接下来取画面会报出来。
fn done(device: &Device, index: SubmissionIndex) -> bool {
    let waited = device.poll(PollType::Wait {
        submission_index: Some(index),
        timeout: Some(PATIENCE),
    });
    !matches!(waited, Err(PollError::Timeout))
}
