//! F3+I 钉住准星指着的方块：离开视线也一直显示它的全部状态，刚变过的行标黄。
//! 停住时间（F3+H）再走一步（F3+N），就能看出这一步改了哪几行、原来是什么。

use super::hud::label;
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect};
use glam::IVec3;
use mw_play::VoxelGame;
use mw_player::Hit;
use mw_ui::i18n::{tr, tr_args};

/// 变过的行标黄多久，游戏毫秒。时间停住时不会过期，走一步就只剩这一步变的行。
const FRESH_MS: u64 = 50;

/// 一行状态，以及它上一次变化的时刻和变化前的文字。
#[derive(Clone, Debug, PartialEq)]
struct Row {
    text: String,
    changed: Option<(u64, String)>,
}

#[derive(Default)]
pub struct Pin {
    wanted: bool,
    cell: Option<IVec3>,
    now_ms: u64,
    rows: Vec<Row>,
}

impl Pin {
    /// 下一帧钉住准星指着的方块；已经钉着它，或准星没指着方块，就松开。
    pub fn toggle(&mut self) {
        self.wanted = true;
    }

    pub fn cell(&self) -> Option<IVec3> {
        self.cell
    }

    fn retarget(&mut self, target: Option<IVec3>) {
        self.cell = target.filter(|&t| self.cell != Some(t));
        self.rows.clear();
    }

    /// 每帧刷新一次。没钉东西时什么都不读。
    pub fn update(&mut self, game: &mut VoxelGame, target: Option<Hit>) {
        if std::mem::take(&mut self.wanted) {
            self.retarget(target.map(|h| h.cell));
        }
        if let Some(cell) = self.cell {
            self.observe(game.global_time_ms(), read(game, cell));
        }
    }

    /// 收下这一刻的各行，和上一次比。行会增减，所以按内容和名目配对，不按位置。
    fn observe(&mut self, now_ms: u64, texts: Vec<String>) {
        let mut old: Vec<_> = self.rows.drain(..).map(Some).collect();
        let first = old.is_empty();
        self.now_ms = now_ms;
        let same: Vec<_> = texts
            .iter()
            .map(|t| take(&mut old, |row| row.text == *t))
            .collect();
        let names: Vec<_> = texts.iter().map(|t| name(t).to_owned()).collect();
        for (i, (text, same)) in texts.into_iter().zip(same).enumerate() {
            let changed = if let Some(row) = same {
                row.changed
            } else {
                let before = take(&mut old, |row| name(&row.text) == names[i]).or_else(|| {
                    // 整行换了说法，例如“空闲”变“运行中”：同一位置的旧行没有别的去处才算它。
                    let row = old.get_mut(i)?;
                    row.take_if(|r| !names.iter().any(|n| n == name(&r.text)))
                });
                (!first).then(|| (now_ms, before.map_or_else(String::new, |r| r.text)))
            };
            self.rows.push(Row { text, changed });
        }
    }

    /// 这一行刚变过时，给出变化前的文字。
    fn fresh<'a>(&self, row: &'a Row) -> Option<&'a str> {
        let (at, before) = row.changed.as_ref()?;
        (self.now_ms.saturating_sub(*at) < FRESH_MS).then_some(before.as_str())
    }
}

/// 一行的名目：第一个空格或冒号之前的字，例如“进度 50 / 4000”里的“进度”。
fn name(text: &str) -> &str {
    text.split([' ', ':', '：']).next().unwrap_or(text)
}

/// 取走第一条符合的旧行。
fn take(old: &mut [Option<Row>], fits: impl Fn(&Row) -> bool) -> Option<Row> {
    old.iter_mut().find_map(|row| row.take_if(|r| fits(r)))
}

/// 方块的全部状态行，和准星面板展开时相同；管道另加这一格里的在途货。
fn read(game: &mut VoxelGame, cell: IVec3) -> Vec<String> {
    let hit = Hit {
        cell,
        normal: IVec3::Y,
        distance: 0.,
    };
    let Some(info) = game.look_info(Some(hit), true) else {
        return vec![tr("desk.pin.unloaded")];
    };
    #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
    let mut lines = info.lines;
    #[cfg(feature = "factory")]
    for m in game.pipe_cargo() {
        if m.cell == cell.to_array() {
            let count = m.count.to_string();
            let percent = (m.permille / 10).to_string();
            let args = [("n", count.as_str()), ("at", &percent)];
            lines.push(tr_args("desk.pin.cargo", &args));
        }
    }
    lines
}

impl Overlay {
    /// 开发者面板：F6 探针、中间画面的说明和钉住的方块。
    pub(super) fn draw_tools(&self, p: &Painter, screen: Rect) {
        if self.probe_panel {
            self.draw_probe(p, screen);
        }
        self.draw_peek(p, screen);
        let Some(cell) = self.pin.cell else {
            return;
        };
        let (x, y, z) = (cell.x.to_string(), cell.y.to_string(), cell.z.to_string());
        let head = tr_args("desk.pin.head", &[("x", &x), ("y", &y), ("z", &z)]);
        let left = 12.;
        let mut top = screen.top() + screen.height() * 0.42;
        let mut line = |text: &str, color| {
            let at = Pos2::new(left, top);
            top = label(p, at, Align2::LEFT_TOP, text, 13., color).bottom() + 4.;
        };
        line(&head, Color32::from_rgb(150, 210, 255));
        for row in &self.pin.rows {
            match self.pin.fresh(row) {
                None => line(&row.text, Color32::WHITE),
                Some(before) => {
                    let args = [("now", row.text.as_str()), ("before", before)];
                    let held = self.time_hold.held() && !before.is_empty();
                    let text = held.then(|| tr_args("desk.pin.changed", &args));
                    let text = text.as_deref().unwrap_or(&row.text);
                    line(text, Color32::from_rgb(255, 220, 90));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    fn fresh(p: &Pin) -> Vec<Option<&str>> {
        p.rows.iter().map(|r| p.fresh(r)).collect()
    }

    #[test]
    fn only_rows_changed_in_the_latest_step_are_marked_with_their_old_text() {
        let mut p = Pin::default();
        p.observe(0, texts(&["压机", "进度 1", "电 9"]));
        assert_eq!(fresh(&p), [None; 3], "刚钉住时没有变化可言");
        p.observe(50, texts(&["压机", "进度 2", "电 9"]));
        assert_eq!(fresh(&p), [None, Some("进度 1"), None]);
        p.observe(50, texts(&["压机", "进度 2", "电 9"]));
        assert_eq!(fresh(&p)[1], Some("进度 1"), "时间停住时标记留着");
        p.observe(100, texts(&["压机", "进度 2", "电 8", "停电"]));
        assert_eq!(fresh(&p), [None, None, Some("电 9"), Some("")]);
    }

    #[test]
    fn rows_are_paired_by_name_when_lines_come_and_go() {
        let mut p = Pin::default();
        p.observe(
            0,
            texts(&["压机", "空闲：满了", "耗能 9", "槽：铜 31", "槽：锡 53"]),
        );
        p.observe(
            50,
            texts(&[
                "压机",
                "运行中",
                "进度 0",
                "耗能 9",
                "槽：铜 28",
                "槽：锡 53",
            ]),
        );
        let got = [
            None,
            Some("空闲：满了"),
            Some(""),
            None,
            Some("槽：铜 31"),
            None,
        ];
        assert_eq!(fresh(&p), got);
    }

    #[test]
    fn toggling_the_same_block_or_nothing_lets_go() {
        let (a, b) = (IVec3::X, IVec3::Y);
        let mut p = Pin::default();
        p.retarget(Some(a));
        assert_eq!(p.cell(), Some(a));
        p.retarget(Some(b));
        assert_eq!(p.cell(), Some(b), "指着别的方块就换过去");
        p.retarget(Some(b));
        assert_eq!(p.cell(), None);
        p.retarget(Some(a));
        p.retarget(None);
        assert_eq!(p.cell(), None);
    }

    /// 真的世界：钉住的方块换成别的，状态行跟着变。
    #[test]
    fn a_pinned_block_is_followed_after_the_crosshair_leaves() {
        let (_, mut game, _) = super::super::tests::rig();
        let at = game.player().body.pos.floor().as_ivec3() + IVec3::new(2, 3, 0);
        let pos = mw_world::BlockPos::new(at.x, at.y, at.z);
        let stone = mw_world::BlockRegistry::lookup(&*game.registry_arc(), "base:stone").unwrap();
        for _ in 0..500 {
            game.frame(&mw_player::FrameInput::default(), 0.);
            if game.block(pos).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        game.set_block(pos, stone);
        let hit = Hit {
            cell: at,
            normal: IVec3::Y,
            distance: 2.,
        };
        let mut p = Pin::default();
        p.toggle();
        p.update(&mut game, Some(hit));
        assert_eq!(p.cell(), Some(at));
        let before = p.rows[0].text.clone();
        game.set_block(pos, mw_world::AIR);
        p.update(&mut game, None);
        assert_eq!(p.cell(), Some(at));
        assert_ne!(p.rows[0].text, before);
    }
}
