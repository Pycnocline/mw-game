//! 触屏操作：左下角摇杆走路，其余地方拖动转视角，轻点使用或放置，按住不动挖掘。
//!
//! 这里只判断每根手指在做什么，不碰窗口和世界；接到游戏上的部分在 `play.rs`，
//! 屏幕上的按钮在 `draw.rs`。坐标都是界面点。

mod draw;
mod play;

use glam::Vec2;
use std::time::{Duration, Instant};

/// 摇杆推到底的距离。
const STICK: f32 = 56.;
/// 推过这个比例算疾跑。
const SPRINT: f32 = 0.95;
/// 手指挪动不超过它才算没动。
const STILL: f32 = 10.;
/// 按住不动这么久开始挖。
const HOLD: Duration = Duration::from_millis(280);
/// 手指挪一点相当于鼠标挪多少。没有真机手感数据，先取与常见鼠标相近的值。
const LOOK: f32 = 1.6;
/// 按钮的半径。
const RADIUS: f32 = 28.;

/// 屏幕上的按钮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    Jump,
    /// 点一下潜行，再点一下站起来。
    Sneak,
    Bag,
    Pause,
}

const BUTTONS: [Button; 4] = [Button::Jump, Button::Sneak, Button::Bag, Button::Pause];

impl Button {
    /// 按钮中心。
    fn at(self, size: Vec2) -> Vec2 {
        // 右上角是小地图，这两个排在它左边。
        let beside_map = size.x - 60. - crate::overlay::mini_side(size.y);
        match self {
            Button::Jump => size - Vec2::new(64., 84.),
            Button::Sneak => size - Vec2::new(64., 156.),
            Button::Bag => Vec2::new(beside_map, 116.),
            Button::Pause => Vec2::new(beside_map, 44.),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Stick,
    Look {
        digging: bool,
    },
    Button(Button),
    /// 点在快捷栏上，按下时就已经选中。
    Slot,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    start: Vec2,
    now: Vec2,
    since: Instant,
    moved: bool,
}

/// 手指落下或抬起时立刻要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// 用手里的东西，或点一下方块。
    Use,
    Slot(usize),
    Press(Button),
}

/// 这一帧按着的东西。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Held {
    /// 向右、向前，长度不超过 1。
    pub walk: Vec2,
    pub sprint: bool,
    pub jump: bool,
    pub sneak: bool,
    pub dig: bool,
    /// 从上次取走起视角该转多少，单位同鼠标。
    pub look: Vec2,
}

/// 全部手指的状态。
pub(super) struct Touch {
    /// 画不画按钮。手机上一直画，电脑上用过触屏才画。
    seen: bool,
    fingers: Vec<Finger>,
    sneak: bool,
    look: Vec2,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            seen: cfg!(target_os = "android"),
            fingers: Vec::new(),
            sneak: false,
            look: Vec2::ZERO,
        }
    }
}

impl Touch {
    pub(super) fn seen(&self) -> bool {
        self.seen
    }

    /// 界面打开或切到后台：忘掉全部手指，不再走也不再挖。
    pub(super) fn clear(&mut self) {
        self.fingers.clear();
        self.look = Vec2::ZERO;
        self.sneak = false;
    }

    /// 手指落下。`slots` 是快捷栏各格的左上角和边长。
    pub(super) fn down(
        &mut self,
        id: u64,
        at: Vec2,
        size: Vec2,
        slots: &[(Vec2, f32)],
        now: Instant,
    ) -> Option<Act> {
        self.seen = true;
        self.fingers.retain(|f| f.id != id);
        let button = BUTTONS
            .into_iter()
            .find(|b| b.at(size).distance(at) <= RADIUS * 1.2);
        let slot = slots
            .iter()
            .position(|(p, s)| (at - *p).min_element() >= 0. && (at - *p).max_element() < *s);
        let stick_free = !self.fingers.iter().any(|f| f.role == Role::Stick);
        let (role, act) = if let Some(b) = button {
            if b == Button::Sneak {
                self.sneak = !self.sneak;
            }
            (Role::Button(b), Some(Act::Press(b)))
        } else if let Some(i) = slot {
            (Role::Slot, Some(Act::Slot(i)))
        } else if at.x < size.x * 0.4 && at.y > size.y * 0.4 && stick_free {
            (Role::Stick, None)
        } else {
            (Role::Look { digging: false }, None)
        };
        self.fingers.push(Finger {
            id,
            role,
            start: at,
            now: at,
            since: now,
            moved: false,
        });
        act
    }

    pub(super) fn moved(&mut self, id: u64, at: Vec2) {
        let Some(f) = self.fingers.iter_mut().find(|f| f.id == id) else {
            return;
        };
        let step = at - f.now;
        f.now = at;
        f.moved |= at.distance(f.start) > STILL;
        // 还没挪出“没动”的范围时不转视角，轻点才不会把准星点歪。
        if matches!(f.role, Role::Look { .. }) && f.moved {
            self.look += step * LOOK;
        }
    }

    /// 手指抬起。短按而且没挪动算轻点。
    pub(super) fn up(&mut self, id: u64, now: Instant) -> Option<Act> {
        let i = self.fingers.iter().position(|f| f.id == id)?;
        let f = self.fingers.remove(i);
        let tap = f.role == (Role::Look { digging: false }) && !f.moved && now - f.since < HOLD;
        tap.then_some(Act::Use)
    }

    /// 被系统手势打断：当作没按过。
    pub(super) fn cancel(&mut self, id: u64) {
        self.fingers.retain(|f| f.id != id);
    }

    /// 每帧取一次。视角增量取走后清零。
    pub(super) fn take(&mut self, now: Instant) -> Held {
        let mut held = Held {
            look: std::mem::take(&mut self.look),
            sneak: self.sneak,
            ..Held::default()
        };
        for f in &mut self.fingers {
            match &mut f.role {
                Role::Stick => {
                    let push = ((f.now - f.start) / STICK).clamp_length_max(1.);
                    held.walk = Vec2::new(push.x, -push.y);
                    held.sprint = held.walk.y > 0. && push.length() >= SPRINT;
                }
                Role::Look { digging } => {
                    // 开挖之后可以边挖边转。
                    *digging |= !f.moved && now - f.since >= HOLD;
                    held.dig |= *digging;
                }
                Role::Button(Button::Jump) => held.jump = true,
                Role::Button(_) | Role::Slot => {}
            }
        }
        held
    }
}

#[cfg(test)]
mod tests;
