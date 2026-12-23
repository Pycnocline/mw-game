//! 代理截图状态机：支持异步窗口读回、首帧离屏同步落盘识别与超时兜底。

use super::{err_json, HUB};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

/// 在途截图的超时兜底：防止读回队列未回报导致后续截图永久阻塞。
pub(crate) const SHOT_INFLIGHT_TIMEOUT: Duration = Duration::from_secs(10);

/// PNG 文件末尾固定的 12 字节 `IEND` 块。
const PNG_IEND: [u8; 12] = [
    0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// 一条已下发到 `gpu.draw`、等待完成的截图请求。
pub(crate) struct ShotInflight {
    pub path: PathBuf,
    pub reply: mpsc::Sender<Value>,
    pub started: Instant,
}

/// 绘制前记录的目标文件快照，用于识别离屏 `save_now` 是否在本次 `gpu.draw` 中同步落盘。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotStamp {
    existed: bool,
    len: u64,
    modified: Option<SystemTime>,
}

/// 进程内共享的截图队列状态。
#[derive(Default)]
pub(crate) struct ShotState {
    inflight: Option<ShotInflight>,
    waiting: VecDeque<(PathBuf, mpsc::Sender<Value>)>,
    window_size: (u32, u32),
}

impl ShotState {
    pub(crate) fn request(&mut self, path: PathBuf, reply: mpsc::Sender<Value>) {
        self.waiting.push_back((path, reply));
    }

    pub(crate) fn set_window_size(&mut self, width: u32, height: u32) {
        self.window_size = (width, height);
    }

    pub(crate) fn expire(&mut self, now: Instant) -> bool {
        let expired = self
            .inflight
            .as_ref()
            .is_some_and(|f| now.saturating_duration_since(f.started) >= SHOT_INFLIGHT_TIMEOUT);
        if expired {
            if let Some(f) = self.inflight.take() {
                let _ = f.reply.send(err_json(format!(
                    "截图在 {} 秒内未收到完成回报，已超时取消",
                    SHOT_INFLIGHT_TIMEOUT.as_secs()
                )));
            }
        }
        expired
    }

    pub(crate) fn take_for_draw(&mut self, now: Instant) -> Option<PathBuf> {
        self.expire(now);
        if self.inflight.is_some() {
            return None;
        }
        let (path, reply) = self.waiting.pop_front()?;
        self.inflight = Some(ShotInflight {
            path: path.clone(),
            reply,
            started: now,
        });
        Some(path)
    }

    pub(crate) fn finish(&mut self, path: &Path, result: &Result<(), String>) -> bool {
        if self.inflight.as_ref().is_none_or(|f| f.path != path) {
            return false;
        }
        let f = self.inflight.take().expect("checked");
        let (w, h) = self.window_size;
        let resp = match result {
            Ok(()) => json!({
                "ok": true,
                "path": f.path.to_string_lossy(),
                "width": w,
                "height": h,
            }),
            Err(e) => err_json(format!("截图失败：{e}")),
        };
        let _ = f.reply.send(resp);
        true
    }

    pub(crate) fn after_draw(
        &mut self,
        path: &Path,
        pre: &ShotStamp,
        draw_res: &Result<(), String>,
    ) -> bool {
        if let Err(e) = draw_res {
            return self.finish(path, &Err(e.clone()));
        }
        if self.inflight.as_ref().is_none_or(|f| f.path != path) {
            return false;
        }
        if is_fresh_complete_png(path, pre) {
            return self.finish(path, &Ok(()));
        }
        false
    }
}

/// 在调用 `gpu.draw` 之前捕获目标文件状态。
pub fn stamp_shot(path: &Path) -> ShotStamp {
    match std::fs::metadata(path) {
        Ok(m) => ShotStamp {
            existed: true,
            len: m.len(),
            modified: m.modified().ok(),
        },
        Err(_) => ShotStamp {
            existed: false,
            len: 0,
            modified: None,
        },
    }
}

fn is_fresh_complete_png(path: &Path, pre: &ShotStamp) -> bool {
    let Ok(m) = std::fs::metadata(path) else {
        return false;
    };
    let len = m.len();
    if len < PNG_IEND.len() as u64 {
        return false;
    }
    let changed = !pre.existed || len != pre.len || m.modified().ok() != pre.modified;
    if !changed {
        return false;
    }
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    if f.seek(SeekFrom::End(-(PNG_IEND.len() as i64))).is_err() {
        return false;
    }
    let mut tail = [0u8; 12];
    f.read_exact(&mut tail).is_ok() && tail == PNG_IEND
}

/// 登记截图请求，等待下一帧 `gpu.draw` 执行并在写盘完成后应答。
pub fn request_screenshot(path: PathBuf, reply: mpsc::Sender<Value>) {
    let Some(hub) = HUB.get() else {
        let _ = reply.send(err_json("代理未启用"));
        return;
    };
    if let Ok(mut s) = hub.inner.lock() {
        s.shots.request(path, reply);
    }
}

/// 取出当前帧需要传递给 `gpu.draw` 的代理截图路径。
pub fn take_shot_for_draw() -> Option<PathBuf> {
    let hub = HUB.get()?;
    let mut s = hub.inner.lock().ok()?;
    s.shots.take_for_draw(Instant::now())
}

/// 检查在途截图是否超时；超时后立刻回失败应答并释放槽位。
pub fn poll_shot_timeout() {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.shots.expire(Instant::now());
    }
}

/// 记录窗口物理尺寸，供截图返回宽高。
pub fn set_window_size(width: u32, height: u32) {
    let Some(hub) = HUB.get() else { return };
    if let Ok(mut s) = hub.inner.lock() {
        s.shots.set_window_size(width, height);
    }
}

/// 尝试将完成的截图结果交给代理应答；若匹配代理截图则返回 `true`。
pub fn finish_shot(path: &Path, result: &Result<(), String>) -> bool {
    let Some(hub) = HUB.get() else { return false };
    let Ok(mut s) = hub.inner.lock() else {
        return false;
    };
    s.shots.finish(path, result)
}

/// `gpu.draw` 返回并轮询 `take_shots` 后调用：处理离屏同步 `save_now` 或绘制失败。
pub fn after_shot_draw(path: &Path, pre: &ShotStamp, draw_res: &Result<(), String>) -> bool {
    let Some(hub) = HUB.get() else { return false };
    let Ok(mut s) = hub.inner.lock() else {
        return false;
    };
    s.shots.after_draw(path, pre, draw_res)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_png() -> Vec<u8> {
        let mut buf = b"\x89PNG\r\n\x1a\n".to_vec();
        buf.extend_from_slice(&PNG_IEND);
        buf
    }

    #[test]
    fn sync_offscreen_png_finishes_inflight_and_ignores_stale_or_partial() {
        let dir = std::env::temp_dir().join(format!("mw-agent-shot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shot.png");

        let mut state = ShotState::default();
        state.set_window_size(640, 480);
        let (tx, rx) = mpsc::channel();
        let t0 = Instant::now();
        state.request(path.clone(), tx);
        assert_eq!(state.take_for_draw(t0), Some(path.clone()));
        let pre = stamp_shot(&path);

        // 文件还不存在时不提前完成。
        assert!(!state.after_draw(&path, &pre, &Ok(())));
        // 只写了一半（无 IEND）时不提前完成。
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(!state.after_draw(&path, &pre, &Ok(())));
        // 完整 PNG 落盘后立刻完成并清空 inflight。
        std::fs::write(&path, fake_png()).unwrap();
        assert!(state.after_draw(&path, &pre, &Ok(())));
        let resp = rx.try_recv().unwrap();
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["width"], 640);
        assert_eq!(resp["height"], 480);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn draw_error_and_timeout_release_inflight_slot() {
        let path1 = PathBuf::from("/tmp/mw-shot-err.png");
        let path2 = PathBuf::from("/tmp/mw-shot-next.png");
        let mut state = ShotState::default();
        let t0 = Instant::now();

        let (tx1, rx1) = mpsc::channel();
        state.request(path1.clone(), tx1);
        assert_eq!(state.take_for_draw(t0), Some(path1.clone()));
        let pre = ShotStamp {
            existed: false,
            len: 0,
            modified: None,
        };
        assert!(state.after_draw(&path1, &pre, &Err("gpu lost".into())));
        assert_eq!(rx1.try_recv().unwrap()["ok"], false);

        let (tx2, rx2) = mpsc::channel();
        state.request(path2.clone(), tx2);
        assert_eq!(state.take_for_draw(t0), Some(path2.clone()));
        // 未超时前阻止下一张进入 inflight。
        let (tx3, _rx3) = mpsc::channel();
        state.request(PathBuf::from("/tmp/mw-shot-3.png"), tx3);
        assert_eq!(state.take_for_draw(t0 + Duration::from_secs(5)), None);
        // 超过 10 秒自动释放槽位并取出下一张。
        assert_eq!(
            state.take_for_draw(t0 + SHOT_INFLIGHT_TIMEOUT),
            Some(PathBuf::from("/tmp/mw-shot-3.png"))
        );
        let timed_out = rx2.try_recv().unwrap();
        assert_eq!(timed_out["ok"], false);
        assert!(timed_out["error"].as_str().unwrap().contains("超时"));
    }
}
