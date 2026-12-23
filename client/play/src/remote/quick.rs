//! 联机的机器快速操作：手持原料或燃料右键放入，空手潜行右键取成品，流向扳手复制粘贴
//! 配方与各面进出、点面切换；按住右键扫过的机器接着做。
//!
//! 本机没有工厂状态，所以分两步：右键时记下想做什么并照常查询机器窗口（见 `pick`），
//! 内容到了再按权威内容翻成工厂命令（`remote_quick`）。件数、配方与权限都由服务端裁决。

use crate::quick_machine::face_text;
use mw_actions::factory::Kind;
use mw_factory_host::{faces_item, recipe_item, MachineWindow};
use mw_machine::FaceMode;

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
    /// 蓝图或批量套配方：把这几行设置套上。
    Setup { lines: Vec<String>, tries: u8 },
    /// 流向扳手点管线：发这条设置。
    Arrow { spec: String, note: String },
    /// 复制蓝图：把这台的设置记进第 `index` 格。
    Read { index: u32 },
    /// 右键：放料、粘贴设置或切换面。`swept` 是按住扫过来的，做不了也不开窗。
    Use {
        hand: Option<HandStack>,
        wrench: bool,
        face: Option<usize>,
        swept: bool,
        /// 手里是指着那台机器的更高档。
        upgrade: bool,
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
        // 这两种要改游戏里的状态，`remote_quick` 先处理掉。
        (Ask::Setup { .. } | Ask::Read { .. }, _) => {}
        (Ask::Arrow { spec, note }, _) => {
            cmds.push(QuickCmd::new(Kind::Configure, spec, 1));
            notes.push(note);
        }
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
        (
            Ask::Use {
                hand,
                swept,
                upgrade,
                ..
            },
            Some(w),
        ) => {
            let Some(hand) = hand else {
                return fallback(swept);
            };
            if upgrade {
                cmds.push(QuickCmd::new(Kind::Upgrade, hand.key, 1));
                notes.push(crate::i18n::tr("play.quick.upgraded"));
                return QuickReply::Done { cmds, notes };
            }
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

/// 设置文字翻成命令：配方行选配方，其余设置管件或各面进出。
fn apply_lines(lines: &[String]) -> QuickReply {
    let cmd = |line: &String| {
        let kind = match line.starts_with("recipe:") {
            true => Kind::Choose,
            false => Kind::Configure,
        };
        QuickCmd::new(kind, line.clone(), 1)
    };
    QuickReply::Done {
        cmds: lines.iter().map(cmd).collect(),
        notes: Vec::new(),
    }
}

/// 一台机器值得抄走的设置：锁定的配方与改过的各面进出。
fn setting_lines(w: &MachineWindow) -> Vec<String> {
    let recipe = w.choice.map(|id| recipe_item(Some(id)));
    let faces = (w.faces != 0).then(|| faces_item(w.faces));
    recipe.into_iter().chain(faces).collect()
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

mod pick;

#[cfg(all(test, feature = "farm"))]
mod pick_tests;
#[cfg(test)]
mod tests;
