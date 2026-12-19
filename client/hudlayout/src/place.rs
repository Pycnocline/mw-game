use crate::Rect;

/// 被挡住时往哪边挪。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Up,
    Down,
    Left,
    Right,
}

const EPS: f32 = 0.01;

/// 沿 `dir` 一步步越过挡住它的矩形，直到不再重叠；越出 `screen` 返回 `None`。
pub(crate) fn slide(
    want: Rect,
    dir: Shift,
    gap: f32,
    screen: &Rect,
    blockers: &[Rect],
) -> Option<Rect> {
    let mut r = want;
    // 每次至少越过一个矩形，所以次数不会超过矩形数加一。
    for _ in 0..=blockers.len() {
        let Some(b) = blockers.iter().find(|b| r.overlaps(&b.grow(gap - EPS))) else {
            return r.inside(screen).then_some(r);
        };
        r = match dir {
            Shift::Up => Rect {
                y: b.y - gap - r.h,
                ..r
            },
            Shift::Down => Rect {
                y: b.bottom() + gap,
                ..r
            },
            Shift::Left => Rect {
                x: b.x - gap - r.w,
                ..r
            },
            Shift::Right => Rect {
                x: b.right() + gap,
                ..r
            },
        };
        if !r.inside(screen) {
            return None;
        }
    }
    None
}

impl Shift {
    pub(crate) fn opposite(self) -> Shift {
        match self {
            Shift::Up => Shift::Down,
            Shift::Down => Shift::Up,
            Shift::Left => Shift::Right,
            Shift::Right => Shift::Left,
        }
    }
}
