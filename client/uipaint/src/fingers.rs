//! 手指操作界面：轻点是点击，上下划是滚动，横着划或按住一会儿再划是拖东西。
//!
//! 窗口层把手指同时报成触摸和鼠标左键，按下的那一刻还分不清要点还是要划，
//! 所以先扣住“按下”，分清之后再补发。真鼠标没有触摸事件，原样通过。

use egui::{Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2};

/// 手指挪动不超过它（界面点）算没动。
const STILL: f32 = 10.;
/// 按住这么久（秒）就当按下了，之后怎么划都是拖。
const HOLD: f64 = 0.25;
/// 划过这么远滚一格。
const STEP: f32 = 24.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Up,
    /// 刚碰到屏幕，对应的左键按下还没来。
    Touched,
    /// 扣着按下，等分清。
    Waiting { at: Pos2, since: f64 },
    /// 已经补发按下，之后与鼠标相同。
    Pressed { at: Pos2 },
    /// 在滚动，`from` 是上次滚到的位置。
    Scrolling { from: Pos2 },
}

#[derive(Debug, Default)]
pub(crate) struct Fingers(State);

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

impl Fingers {
    /// 改写一帧的事件。没有手指时与输入相同。
    pub(crate) fn rewrite(&mut self, events: &[Event], time: f64) -> Vec<Event> {
        let mut out = Vec::with_capacity(events.len());
        for ev in events {
            self.one(ev, time, &mut out);
        }
        if let State::Waiting { at, since } = self.0 {
            if time - since >= HOLD {
                out.push(button(at, true));
                self.0 = State::Pressed { at };
            }
        }
        out
    }

    fn one(&mut self, ev: &Event, time: f64, out: &mut Vec<Event>) {
        match (ev, self.0) {
            (
                Event::Touch {
                    phase: TouchPhase::Start,
                    ..
                },
                State::Up,
            ) => self.0 = State::Touched,
            (
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                },
                State::Touched,
            ) => {
                self.0 = State::Waiting {
                    at: *pos,
                    since: time,
                }
            }
            (
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                },
                state,
            ) => {
                self.0 = State::Up;
                match state {
                    // 滚动时从没按下过，也就不用松开。
                    State::Scrolling { .. } => {}
                    State::Waiting { at, .. } => out.extend([button(at, true), button(at, false)]),
                    _ => out.push(button(*pos, false)),
                }
            }
            (Event::PointerMoved(p), State::Waiting { at, .. }) if at.distance(*p) <= STILL => {}
            (Event::PointerMoved(p), State::Waiting { at, .. }) => {
                let d = *p - at;
                if d.y.abs() > d.x.abs() {
                    self.0 = State::Scrolling { from: at };
                    self.scroll(*p, out);
                } else {
                    out.extend([button(at, true), ev.clone()]);
                    self.0 = State::Pressed { at: *p };
                }
            }
            (Event::PointerMoved(p), State::Pressed { .. }) => {
                self.0 = State::Pressed { at: *p };
                out.push(ev.clone());
            }
            (Event::PointerMoved(p), State::Scrolling { .. }) => self.scroll(*p, out),
            // 被系统手势打断：拖着的东西要放手，扣着的按下作废。
            (Event::PointerGone, state) => {
                self.0 = State::Up;
                if let State::Pressed { at } = state {
                    out.push(button(at, false));
                }
                out.push(ev.clone());
            }
            _ => out.push(ev.clone()),
        }
    }

    /// 内容跟着手指走：往上划看下面的。
    fn scroll(&mut self, p: Pos2, out: &mut Vec<Event>) {
        let State::Scrolling { from } = &mut self.0 else {
            return;
        };
        let steps = ((p.y - from.y) / STEP).trunc();
        if steps != 0. {
            from.y += steps * STEP;
            out.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: Vec2::new(0., steps),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Translator;
    use mw_ui::{Button, UiEvent};

    fn touch(phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(0),
            phase,
            pos,
            force: None,
        }
    }

    /// 与窗口层报告手指落下的次序相同。
    fn down(t: &mut Translator, x: f32, y: f32, time: f64) -> Vec<UiEvent> {
        let p = Pos2::new(x, y);
        let list = [
            touch(TouchPhase::Start, p),
            Event::PointerMoved(p),
            button(p, true),
        ];
        t.translate(&list, time, false)
    }

    fn slide(t: &mut Translator, x: f32, y: f32, time: f64) -> Vec<UiEvent> {
        t.translate(&[Event::PointerMoved(Pos2::new(x, y))], time, false)
    }

    fn up(t: &mut Translator, x: f32, y: f32, time: f64) -> Vec<UiEvent> {
        let list = [button(Pos2::new(x, y), false), Event::PointerGone];
        t.translate(&list, time, false)
    }

    fn presses(list: &[UiEvent]) -> (usize, usize) {
        let count = |f: fn(&UiEvent) -> bool| list.iter().filter(|e| f(e)).count();
        (
            count(|e| {
                matches!(
                    e,
                    UiEvent::Press {
                        button: Button::Left,
                        ..
                    }
                )
            }),
            count(|e| matches!(e, UiEvent::Release { .. })),
        )
    }

    fn scrolled(list: &[UiEvent]) -> i32 {
        list.iter()
            .map(|e| if let UiEvent::Scroll(d) = e { *d } else { 0 })
            .sum()
    }

    #[test]
    fn a_tap_clicks_once() {
        let mut t = Translator::new(1.);
        assert_eq!(presses(&down(&mut t, 50., 50., 0.)), (0, 0));
        assert_eq!(presses(&up(&mut t, 53., 52., 0.1)), (1, 1));
    }

    #[test]
    fn sliding_up_scrolls_down_without_clicking() {
        let mut t = Translator::new(1.);
        let mut all = down(&mut t, 50., 200., 0.);
        for i in 1..=10 {
            all.extend(slide(
                &mut t,
                50.,
                200. - 10. * i as f32,
                0.02 * f64::from(i),
            ));
        }
        all.extend(up(&mut t, 50., 100., 0.3));
        assert_eq!(presses(&all), (0, 0));
        assert_eq!(scrolled(&all), 4, "100 点滚四格");
    }

    #[test]
    fn sideways_or_held_fingers_drag() {
        for (dx, dy, wait) in [(30., 0., 0.05), (0., 60., 0.4)] {
            let mut t = Translator::new(1.);
            let mut all = down(&mut t, 50., 50., 0.);
            all.extend(t.translate(&[], wait, false));
            all.extend(slide(&mut t, 50. + dx, 50. + dy, wait + 0.01));
            assert_eq!(presses(&all), (1, 0));
            assert_eq!(scrolled(&all), 0);
            assert_eq!(presses(&up(&mut t, 50. + dx, 50. + dy, 0.6)), (0, 1));
        }
    }

    #[test]
    fn a_broken_off_drag_lets_go() {
        let mut t = Translator::new(1.);
        down(&mut t, 50., 50., 0.);
        slide(&mut t, 90., 50., 0.05);
        let end = t.translate(&[Event::PointerGone], 0.1, false);
        assert_eq!(presses(&end), (0, 1));
    }

    #[test]
    fn a_mouse_is_left_alone() {
        let mut f = Fingers::default();
        let p = Pos2::new(5., 5.);
        let list = [button(p, true), Event::PointerMoved(p), button(p, false)];
        assert_eq!(f.rewrite(&list, 0.), list);
    }
}
