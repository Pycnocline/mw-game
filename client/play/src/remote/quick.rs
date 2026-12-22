//! 联机的机器快速操作：手持原料或燃料右键放入，空手潜行右键取成品，流向扳手复制粘贴
//! 配方与各面进出、点面切换；按住右键扫过的机器接着做。
//!
//! 本机没有工厂状态，所以分两步：右键时记下想做什么并照常查询机器窗口（[`VoxelGame::pick_remote_quick`]），
//! 内容到了再按权威内容翻成工厂命令（[`VoxelGame::remote_quick`]）。件数、配方与权限都由服务端裁决。

use super::open::WindowAsk;
use crate::quick_machine::face_text;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_actions::factory::Kind;
use mw_factory_host::{faces_item, recipe_item, MachineWindow};
use mw_machine::{FaceMode, FACE_STEPS};
use mw_player::{FrameInput, FrameOutput, UseAction};
use mw_world::BlockPos;

/// 要发给服务端的一条工厂命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickCmd {
    /// 操作种类的线上编码。
    pub kind: u8,
    /// 物品名或设置文本。
    pub item: String,
    /// 件数。
    pub count: u32,
}

impl QuickCmd {
    fn new(kind: Kind, item: String, count: u32) -> Self {
        Self {
            kind: kind.code(),
            item,
            count,
        }
    }
}

/// 机器窗口内容到了以后怎么办。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickReply {
    /// 不是快速操作（或这台做不了）：照常开窗。
    Open,
    /// 已经处理完，不开窗。
    Done {
        /// 按序发出的命令。
        cmds: Vec<QuickCmd>,
        /// 给玩家的提示。
        notes: Vec<String>,
    },
}

/// 右键时手里拿的东西。
#[derive(Clone, Debug)]
pub(crate) struct HandStack {
    key: String,
    name: String,
    count: u32,
}

/// 右键时记下的意图，等机器内容回来再执行。
#[derive(Clone, Debug)]
pub(crate) enum Ask {
    /// 空手潜行：取走全部成品。
    Take,
    /// 扳手潜行：复制设置。
    Copy,
    /// 右键：放料、粘贴设置或切换面。`swept` 是按住扫过来的，做不了也不开窗。
    Use {
        hand: Option<HandStack>,
        wrench: bool,
        face: Option<usize>,
        swept: bool,
    },
}

/// 把意图落到权威内容上。`window` 为 `None` 表示那里不是机器。
pub(crate) fn resolve(
    ask: Ask,
    window: Option<&MachineWindow>,
    copied: &mut Option<(Option<u32>, u16)>,
) -> QuickReply {
    let mut cmds = Vec::new();
    let mut notes = Vec::new();
    match (ask, window) {
        (Ask::Copy, None) => {
            if copied.take().is_some() {
                notes.push(crate::i18n::tr("play.quick.cleared"));
            }
        }
        (Ask::Copy, Some(w)) => {
            *copied = Some((w.choice, w.faces));
            notes.push(crate::i18n::tr("play.quick.copied"));
        }
        (Ask::Take, None) => {}
        (Ask::Take, Some(w)) => {
            let mut list = Vec::new();
            for (key, n) in &w.outputs {
                cmds.push(QuickCmd::new(Kind::Take, key.clone(), *n));
                list.push(format!("{} ×{n}", crate::i18n::item_name(key, key)));
            }
            if !list.is_empty() {
                let list = list.join(" ");
                notes.push(crate::i18n::tr_args("play.quick.take", &[("list", &list)]));
            }
        }
        (Ask::Use { swept, .. }, None) => return fallback(swept),
        (
            Ask::Use {
                wrench: true,
                face,
                swept,
                ..
            },
            Some(w),
        ) => {
            if let Some((choice, faces)) = *copied {
                paste(w, choice, faces, &mut cmds, &mut notes);
            } else if let Some(face) = face {
                turn(w, face, &mut cmds, &mut notes);
            } else {
                return fallback(swept);
            }
        }
        (Ask::Use { hand, swept, .. }, Some(w)) => {
            let Some(hand) = hand else {
                return fallback(swept);
            };
            let fuels = w.generator.iter().flat_map(|g| &g.fuel_items);
            let kind = if fuels.into_iter().any(|(k, _)| *k == hand.key) {
                Kind::Fuel
            } else if w
                .recipes
                .iter()
                .any(|r| r.inputs.iter().any(|(k, _)| *k == hand.key))
            {
                Kind::Insert
            } else {
                return fallback(swept);
            };
            cmds.push(QuickCmd::new(kind, hand.key, hand.count));
            let count = hand.count.to_string();
            notes.push(crate::i18n::tr_args(
                "play.quick.put",
                &[("name", &hand.name), ("count", &count)],
            ));
        }
    }
    QuickReply::Done { cmds, notes }
}

fn fallback(swept: bool) -> QuickReply {
    match swept {
        true => QuickReply::Done {
            cmds: Vec::new(),
            notes: Vec::new(),
        },
        false => QuickReply::Open,
    }
}

fn paste(
    w: &MachineWindow,
    choice: Option<u32>,
    faces: u16,
    cmds: &mut Vec<QuickCmd>,
    notes: &mut Vec<String>,
) {
    let mut refused = false;
    if !w.recipes.is_empty() {
        match choice.is_none_or(|id| w.recipes.iter().any(|r| r.id == id)) {
            true => cmds.push(QuickCmd::new(Kind::Choose, recipe_item(choice), 1)),
            false => refused = true,
        }
    }
    cmds.push(QuickCmd::new(Kind::Configure, faces_item(faces), 1));
    notes.push(crate::i18n::tr(match refused {
        true => "play.quick.paste_refused",
        false => "play.quick.pasted",
    }));
}

fn turn(w: &MachineWindow, face: usize, cmds: &mut Vec<QuickCmd>, notes: &mut Vec<String>) {
    let mode = FaceMode::of(w.faces, face).next();
    let shift = 2 * face;
    let faces = (w.faces & !(3 << shift)) | ((mode as u16) << shift);
    cmds.push(QuickCmd::new(Kind::Configure, faces_item(faces), 1));
    notes.push(face_text(face, mode));
}

impl VoxelGame {
    /// 本帧右键（或按住扫到新的一格）是不是一次快速操作：是就记下意图，并把要查询的机器写进 `ask`。
    pub(crate) fn pick_remote_quick(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
        ask: &mut WindowAsk,
    ) {
        if let Some(pos) = ask.opened {
            self.forget_quick(pos);
        }
        if !input.use_held {
            self.swept = None;
        }
        let Some(hit) = out.target.filter(|_| input.use_pressed || input.use_held) else {
            return;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let swept = !input.use_pressed;
        if swept && self.swept == Some(pos) {
            return;
        }
        self.swept = Some(pos);
        let Some(s) = survival else { return };
        let held = s.inv.held();
        let wrench = held.is_some_and(|h| s.items.get(h.item).key == crate::arrow_use::ARROW_ITEM);
        // 能不能算机器，与开窗用同一套判断；潜行时本机不给 `Use`，所以自己按方块问。
        let candidate = self
            .pick_remote_window(Some(UseAction::Use(hit.cell)))
            .opened;
        if candidate.is_none() || self.controller_here(pos) {
            return;
        }
        let want = if input.movement.sneak {
            match held {
                None => Ask::Take,
                Some(_) if wrench && !swept => Ask::Copy,
                Some(_) => return,
            }
        } else {
            let used = swept || matches!(out.action, Some(UseAction::Use(c)) if c == hit.cell);
            let hand = held.filter(|h| h.data.is_none()).map(|h| HandStack {
                key: s.items.get(h.item).key.clone(),
                name: crate::i18n::item_def_name(s.items.get(h.item)),
                count: h.count,
            });
            if !used || hand.is_none() {
                return;
            }
            let normal = hit.normal.to_array();
            Ask::Use {
                hand,
                wrench,
                face: FACE_STEPS.iter().position(|&step| step == normal),
                swept,
            }
        };
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.quick.insert(pos, want);
            ask.opened = Some(pos);
        }
    }

    fn forget_quick(&mut self, pos: BlockPos) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.quick.remove(&pos);
        }
    }

    /// 服务端的机器内容到了（面件前缀已去掉）。这一格记着快速操作就按内容执行。
    pub fn remote_quick(&mut self, pos: BlockPos, data: Option<&[u8]>) -> QuickReply {
        let ask = self
            .remote_edits
            .as_mut()
            .and_then(|e| e.sync.quick.remove(&pos));
        let Some(ask) = ask else {
            return QuickReply::Open;
        };
        let window = data
            .and_then(|d| crate::LockWindow::window(d).ok())
            .and_then(|(_, d)| MachineWindow::decode(d).ok());
        resolve(ask, window.as_ref(), &mut self.copied_recipe)
    }
}

#[cfg(all(test, feature = "farm"))]
mod pick_tests;
#[cfg(test)]
mod tests;
