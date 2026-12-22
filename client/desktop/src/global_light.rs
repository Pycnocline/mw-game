//! 光追全局光照的装卸：最高档按设置装上，别的档撤掉。体素网格由 [`crate::voxel_grid`] 送进渲染器。

use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_radiance::{Detail, Radiance, ID};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Off,
    On(Detail),
    /// 装不上，换档或重开世界前不再试。
    Failed,
}

/// F3+J 的临时开关，只管这一次游玩，不写进设置。
#[derive(Clone, Copy)]
struct Flip {
    /// 和设置反着来。
    now: bool,
    /// 刚按过，还没告诉玩家。
    asked: bool,
}

thread_local! {
    static STATE: Cell<State> = const { Cell::new(State::Off) };
    static FLIP: Cell<Flip> = const { Cell::new(Flip { now: false, asked: false }) };
    static WANT: Cell<Option<Detail>> = Cell::new(Some(Detail::default()));
}

/// 要不要、算多细。下一次 [`sync`] 生效。
pub fn set(want: Option<Detail>) {
    WANT.set(want);
}

/// 临时开关一次。
pub fn flip() {
    let now = !FLIP.get().now;
    FLIP.set(Flip { now, asked: true });
}

/// 离开世界，忘掉临时开关。
pub fn forget_flip() {
    FLIP.set(Flip {
        now: false,
        asked: false,
    });
}

/// 刚按过开关时给出要显示的语言包键。
pub fn take_notice(gpu: &mut Renderer, setting: bool) -> Option<&'static str> {
    let Flip { now, asked } = FLIP.get();
    FLIP.set(Flip { now, asked: false });
    let top = gpu.voxels().is_some_and(|(v, _)| v.tier() == Tier::Top);
    asked.then_some(match (top, setting != now) {
        (false, _) => "desk.global_light.no_top",
        (true, true) => "desk.global_light.on",
        (true, false) => "desk.global_light.off",
    })
}

/// 重建渲染器后从头来。
pub fn reset(gpu: &mut Renderer) {
    gpu.remove_scene_effect(ID);
    STATE.set(State::Off);
}

/// 每帧画之前调用，已经合适时什么也不做。
pub fn sync(gpu: &mut Renderer) {
    let top = gpu.voxels().is_some_and(|(v, _)| v.tier() == Tier::Top);
    let want = match (WANT.get(), FLIP.get().now) {
        (want, false) => want,
        (Some(_), true) => None,
        (None, true) => Some(Detail::default()),
    };
    let want = want.filter(|_| top);
    match (STATE.get(), want) {
        (State::Off, None) => {}
        (_, None) => reset(gpu),
        (State::Failed, Some(_)) => {}
        (State::On(now), Some(want)) if now == want => {}
        (_, Some(want)) => {
            let make = |device: &_| Box::new(Radiance::new(device, want)) as _;
            STATE.set(match gpu.set_scene_effect(ID, make) {
                Ok(()) => State::On(want),
                Err(why) => {
                    eprintln!("全局光照用不了：{why}");
                    State::Failed
                }
            });
        }
    }
}
