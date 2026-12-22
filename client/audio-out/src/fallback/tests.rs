//! 音频热回退后端的假后端单元测试：模拟断开、退避限频重试、恢复出声与设备切换。

use super::*;
use mw_audio::{Channel, Sound};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Default)]
struct FakeState {
    open_calls: Vec<Option<String>>,
    open_results: VecDeque<Result<usize, String>>,
    played: Vec<(usize, String)>,
    pending_errors: VecDeque<String>,
}

#[derive(Clone)]
struct FakeOpener {
    state: Rc<RefCell<FakeState>>,
}

struct FakeStream {
    id: usize,
    state: Rc<RefCell<FakeState>>,
}

impl OutputStreamPort for FakeStream {
    fn play(&mut self, play: &Play) {
        self.state
            .borrow_mut()
            .played
            .push((self.id, play.key.clone()));
    }

    fn take_stream_error(&self) -> Option<String> {
        self.state.borrow_mut().pending_errors.pop_front()
    }
}

impl OutputOpener for FakeOpener {
    type Stream = FakeStream;

    fn open(
        &mut self,
        device: Option<&str>,
        _pack: Option<PathBuf>,
    ) -> Result<Self::Stream, String> {
        let mut st = self.state.borrow_mut();
        st.open_calls.push(device.map(str::to_owned));
        let res = st
            .open_results
            .pop_front()
            .unwrap_or_else(|| Ok(st.open_calls.len()));
        res.map(|id| FakeStream {
            id,
            state: Rc::clone(&self.state),
        })
    }
}

fn click_play() -> Play {
    Play {
        sound: Some(Sound::Click),
        space: Default::default(),
        id: "base:click".to_string(),
        key: "click".to_string(),
        channel: Channel::Ui,
        file: None,
        at: None,
        volume: 0.5,
        pitch: 1.0,
    }
}

#[test]
fn silent_mode_accepts_plays_without_panicking() {
    let mut backend = FallbackSpeaker::silent(None);
    assert!(backend.is_silent());
    assert_eq!(backend.current_device(), None);
    assert!(backend.take_notice().is_none());
    backend.play(&click_play());
    assert!(backend.is_silent());
    assert!(!backend.poll_reconnect());
}

#[test]
fn explicit_silent_core_never_auto_reconnects() {
    let state = Rc::new(RefCell::new(FakeState::default()));
    let mut core = FallbackCore::silent(
        FakeOpener {
            state: Rc::clone(&state),
        },
        None,
    );
    let t0 = Instant::now();
    assert!(!core.poll_reconnect_at(t0));
    assert!(!core.poll_reconnect_at(t0 + Duration::from_secs(600)));
    assert!(state.borrow().open_calls.is_empty());
    assert!(core.is_silent());
}

#[test]
fn disconnect_rate_limits_reconnect_and_recovers_playback() {
    let state = Rc::new(RefCell::new(FakeState::default()));
    {
        let mut st = state.borrow_mut();
        st.open_results.push_back(Ok(10));
        st.open_results.push_back(Err("设备未就绪".to_string()));
        st.open_results.push_back(Ok(20));
    }
    let t0 = Instant::now();
    let mut core = FallbackCore::open(
        FakeOpener {
            state: Rc::clone(&state),
        },
        None,
        None,
        t0,
    );
    assert!(!core.is_silent());
    assert!(core.take_notice().is_none());

    // 断线前正常出声。
    core.play_at(&click_play(), t0);
    assert_eq!(state.borrow().played, vec![(10, "click".to_string())]);

    // 模拟运行时断开：下一次播放触发回退与提示，并进入 2 秒冷却。
    state
        .borrow_mut()
        .pending_errors
        .push_back("流已断开".to_string());
    core.play_at(&click_play(), t0);
    assert!(core.is_silent());
    let disconnect_msg = core.take_notice().expect("应产生断线提示");
    assert!(disconnect_msg.contains("断开"), "{disconnect_msg}");
    assert_eq!(state.borrow().played.len(), 1);

    // 冷却期未到：不会发起重连。
    assert!(!core.poll_reconnect_at(t0 + Duration::from_millis(1900)));
    assert_eq!(state.borrow().open_calls.len(), 1);

    // 首次冷却到期但重连失败：退避加倍到 4 秒，不覆盖提示。
    assert!(core.poll_reconnect_at(t0 + RECONNECT_BASE_COOLDOWN));
    assert!(core.is_silent());
    assert!(core.take_notice().is_none());
    assert_eq!(state.borrow().open_calls.len(), 2);

    // 退避未到 4 秒前仍限频跳过。
    assert!(!core.poll_reconnect_at(t0 + Duration::from_secs(5)));
    assert_eq!(state.borrow().open_calls.len(), 2);

    // 第二次退避到期后恢复连接，产出恢复提示，后续播放恢复出声。
    assert!(core.poll_reconnect_at(t0 + Duration::from_secs(6)));
    assert!(!core.is_silent());
    let recover_msg = core.take_notice().expect("应产生恢复提示");
    assert!(recover_msg.contains("恢复"), "{recover_msg}");
    core.play_at(&click_play(), t0 + Duration::from_secs(6));
    assert_eq!(
        state.borrow().played,
        vec![(10, "click".to_string()), (20, "click".to_string())]
    );
}

#[test]
fn switch_device_updates_target_and_failure_falls_back_with_notice() {
    let state = Rc::new(RefCell::new(FakeState::default()));
    {
        let mut st = state.borrow_mut();
        st.open_results.push_back(Ok(1));
        st.open_results.push_back(Ok(2));
        st.open_results.push_back(Err("找不到设备".to_string()));
        st.open_results.push_back(Ok(3));
    }
    let t0 = Instant::now();
    let mut core = FallbackCore::open(
        FakeOpener {
            state: Rc::clone(&state),
        },
        None,
        None,
        t0,
    );

    assert!(core.switch_device_at(Some("Headphones"), t0).is_ok());
    assert_eq!(core.current_device(), Some("Headphones"));
    let ok_msg = core.take_notice().expect("应产生切换成功提示");
    assert!(ok_msg.contains("Headphones"), "{ok_msg}");
    core.play_at(&click_play(), t0);
    assert_eq!(state.borrow().played, vec![(2, "click".to_string())]);

    let err = core
        .switch_device_at(Some("Missing"), t0)
        .expect_err("缺失设备应返回错误");
    assert!(err.contains("找不到设备"), "{err}");
    assert!(core.is_silent());
    assert_eq!(core.current_device(), Some("Missing"));
    let fail_msg = core.take_notice().expect("应产生切换失败提示");
    assert!(
        fail_msg.contains("失败") && fail_msg.contains("无声"),
        "{fail_msg}"
    );

    assert!(core.try_reconnect_at(t0 + Duration::from_secs(1)).is_ok());
    assert!(!core.is_silent());
    assert_eq!(core.current_device(), Some("Missing"));
    assert!(core
        .take_notice()
        .expect("应产生恢复提示")
        .contains("Missing"));
    core.play_at(&click_play(), t0 + Duration::from_secs(1));
    assert_eq!(
        state.borrow().played,
        vec![(2, "click".to_string()), (3, "click".to_string())]
    );
}
