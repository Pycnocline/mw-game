//! 框选与蓝图的玩家操作：记两个角，复制、粘贴、批量套配方。
//!
//! 界面层只发 [`BuildCommand`]，下一帧在拿得到准星和背包的地方执行。

mod blueprint_api;
mod paste;
mod turn;

use crate::game::VoxelGame;
use crate::survival::Survival;
pub use blueprint_api::MAX_BLUEPRINT_CELLS;
use mw_gear::tools_blueprint_projection_later::{Blueprint, Selection};
use mw_player::FrameOutput;
use mw_world::BlockPos;
use paste::PasteJob;
pub use paste::PasteReport;

/// 设置最多重试几帧；过了还认不出就放弃。
const MAX_TRIES: u8 = 120;

/// 玩家按键发出的一条操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildCommand {
    /// 把准星指着的格记为一个角。已有两个角时重新开始。
    Corner,
    /// 丢掉选区和蓝图。
    Clear,
    /// 把选区记成蓝图。
    Copy,
    /// 在准星指着的面外侧按蓝图放一份。
    Paste,
    /// 把扳手复制的配方套给选区里的机器。
    ApplyRecipe,
    /// 把手里的蓝图顺时针转 90 度。
    Rotate,
    /// 把手里的蓝图左右翻面。
    Mirror,
    /// 列出放一份蓝图要用的料。
    Materials,
}

/// 框选工具的状态。
#[derive(Default)]
pub(crate) struct BuildTool {
    queued: Option<BuildCommand>,
    corners: Vec<BlockPos>,
    pub(crate) blueprint: Option<Blueprint>,
    /// 准星指着的面外侧那一格。
    place_at: Option<BlockPos>,
    /// 单机里正在分帧放的那一份。
    pasting: Option<PasteJob>,
    /// 还没套上的设置：格、文字、已试帧数。
    pub(crate) pending: Vec<(BlockPos, String, u8)>,
}

#[cfg(test)]
impl BuildTool {
    pub(crate) fn select(&mut self, a: BlockPos, b: BlockPos) {
        self.corners = vec![a, b];
    }
}

fn note(notes: &mut Vec<String>, key: &str) {
    notes.push(crate::i18n::tr(key));
}

fn missing_note(missing: &std::collections::BTreeMap<String, u32>, notes: &mut Vec<String>) {
    if missing.is_empty() {
        return;
    }
    let list: Vec<String> = missing.iter().map(|(n, c)| format!("{n} ×{c}")).collect();
    notes.push(crate::i18n::tr_args(
        "play.build.missing",
        &[("list", &list.join(" "))],
    ));
}

impl VoxelGame {
    /// 直接选定两个角（不经准星）。
    pub fn select_area(&mut self, a: BlockPos, b: BlockPos) {
        self.build.corners = vec![a, b];
    }

    /// 排下一条框选操作，下一帧执行。
    pub fn request_build(&mut self, command: BuildCommand) {
        self.build.queued = Some(command);
    }

    /// 要画出来的框（最小角、最大角）：当前选区；没有选区而手里有蓝图时，是粘贴会占的范围。
    pub fn build_outline(&self) -> Option<([i32; 3], [i32; 3])> {
        if let Some(outline) = self.sculpt_outline() {
            return Some(outline);
        }
        let tool = &self.build;
        if let Some(&a) = tool.corners.first() {
            let b = tool.corners.get(1).copied().unwrap_or(a);
            let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
            return Some((area.min, area.max));
        }
        let (bp, at) = (tool.blueprint.as_ref()?, tool.place_at?);
        let min = [at.x, at.y, at.z];
        let max = [0, 1, 2].map(|i| min[i] + bp.size[i] as i32 - 1);
        Some((min, max))
    }

    pub(crate) fn run_build(
        &mut self,
        out: &FrameOutput,
        mut survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        for (at, line, tries) in std::mem::take(&mut self.build.pending) {
            if !self.apply_setting(at, &line) && tries < MAX_TRIES {
                self.build.pending.push((at, line, tries + 1));
            }
        }
        let cell = out
            .target
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        self.build.place_at = out.target.map(|h| {
            let n = h.normal.to_array();
            BlockPos::new(h.cell.x + n[0], h.cell.y + n[1], h.cell.z + n[2])
        });
        self.step_paste(survival.as_deref_mut(), notes);
        let Some(command) = self.build.queued.take() else {
            return;
        };
        match command {
            BuildCommand::Corner => {
                let Some(cell) = cell else {
                    return note(notes, "play.build.no_target");
                };
                if self.build.corners.len() >= 2 {
                    self.build.corners.clear();
                }
                self.build.corners.push(cell);
                note(notes, "play.build.corner");
            }
            BuildCommand::Clear => {
                self.build.corners.clear();
                self.build.blueprint = None;
                self.build.pasting = None;
                #[cfg(feature = "factory")]
                self.clear_remote_jobs();
                note(notes, "play.build.cleared");
            }
            BuildCommand::Copy => self.copy_selection(notes),
            BuildCommand::Paste => self.paste_here(survival, notes),
            BuildCommand::ApplyRecipe => self.apply_to_selection(notes),
            BuildCommand::Rotate | BuildCommand::Mirror => {
                let mirror = command == BuildCommand::Mirror;
                let key = match self.turn_blueprint(mirror, u8::from(!mirror)) {
                    true => "play.build.turned",
                    false => "play.build.no_blueprint",
                };
                note(notes, key);
            }
            BuildCommand::Materials => self.list_materials(survival.as_deref(), notes),
        }
    }

    /// 换了维度，旧维度里选的角和没放完的粘贴作废。
    pub(crate) fn drop_selection(&mut self) {
        self.build.corners.clear();
        self.build.pasting = None;
        self.sculpt.clear_selection();
        self.sculpt.clear_history();
    }

    /// 选好的两个角，取走后选区清空；没选全时留着不动。
    pub(crate) fn take_selection(&mut self) -> Option<(BlockPos, BlockPos)> {
        let area = self.selected()?;
        self.build.corners.clear();
        Some(area)
    }

    pub(crate) fn selected(&self) -> Option<(BlockPos, BlockPos)> {
        match self.build.corners[..] {
            [a, b] => Some((a, b)),
            _ => None,
        }
    }

    fn copy_selection(&mut self, notes: &mut Vec<String>) {
        let Some((a, b)) = self.selected() else {
            return note(notes, "play.build.need_corners");
        };
        if blueprint_api::cell_count(a, b) > blueprint_api::MAX_BLUEPRINT_CELLS {
            return note(notes, "play.build.too_big");
        }
        let Some(bp) = self.blueprint_copy(a, b) else {
            return note(notes, "play.build.empty");
        };
        let count = bp.cells.iter().filter(|&&c| c > 0).count().to_string();
        notes.push(crate::i18n::tr_args(
            "play.build.copied",
            &[("count", &count)],
        ));
        #[cfg(feature = "factory")]
        if self.remote_edits.is_some() {
            self.read_remote_settings(a, b, &bp);
        }
        self.build.blueprint = Some(bp);
        self.build.corners.clear();
    }

    fn paste_here(&mut self, survival: Option<&mut Survival<'_>>, notes: &mut Vec<String>) {
        if self.build.pasting.is_some() {
            return note(notes, "play.build.still_pasting");
        }
        let Some(bp) = self.build.blueprint.take() else {
            return note(notes, "play.build.no_blueprint");
        };
        #[cfg(feature = "factory")]
        if self.remote_edits.is_some() {
            self.paste_remote(bp, survival, notes);
            return;
        }
        match self.build.place_at {
            Some(at) => {
                self.build.pasting = Some(PasteJob::new(&bp, at, &*self.registry));
                // 小的当帧就放完，大的第一批放出去后提示正在放。
                self.step_paste(survival, notes);
                if self.build.pasting.is_some() {
                    note(notes, "play.build.pasting");
                }
            }
            None => note(notes, "play.build.no_target"),
        }
        self.build.blueprint = Some(bp);
    }

    #[cfg(feature = "factory")]
    fn apply_to_selection(&mut self, notes: &mut Vec<String>) {
        let Some((a, b)) = self.selected() else {
            return note(notes, "play.build.need_corners");
        };
        let Some(setup) = self.copied_recipe else {
            return note(notes, "play.build.no_recipe");
        };
        if blueprint_api::cell_count(a, b) > blueprint_api::MAX_BLUEPRINT_CELLS {
            return note(notes, "play.build.too_big");
        }
        if self.remote_edits.is_some() {
            let (choice, faces) = setup;
            let lines = [
                mw_factory_host::recipe_item(choice),
                mw_factory_host::faces_item(faces),
            ];
            let count = self.queue_remote_setup(a, b, &lines).to_string();
            notes.push(crate::i18n::tr_args(
                "play.build.queued_setup",
                &[("count", &count)],
            ));
            return;
        }
        let (done, refused) = self.apply_setup_in(a, b, setup);
        notes.push(crate::i18n::tr_args(
            "play.build.applied",
            &[
                ("done", &done.to_string()),
                ("refused", &refused.to_string()),
            ],
        ));
    }

    #[cfg(feature = "factory")]
    fn paste_remote(
        &mut self,
        bp: Blueprint,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        if self.still_reading() {
            note(notes, "play.build.reading");
        } else if let Some(at) = self.build.place_at {
            let (queued, skipped, missing) = self.queue_remote_paste(&bp, at, survival.as_deref());
            notes.push(crate::i18n::tr_args(
                "play.build.queued",
                &[
                    ("count", &queued.to_string()),
                    ("skipped", &skipped.to_string()),
                ],
            ));
            missing_note(&missing, notes);
        } else {
            note(notes, "play.build.no_target");
        }
        self.build.blueprint = Some(bp);
    }

    #[cfg(not(feature = "factory"))]
    fn apply_to_selection(&mut self, notes: &mut Vec<String>) {
        note(notes, "play.build.no_recipe");
    }
}
