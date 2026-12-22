//! 不开窗口的机器操作：手持原料或燃料右键直接放入，空手潜行右键取出成品，
//! 流向扳手潜行右键复制配方和各面进出、右键粘贴；
//! 没复制过时扳手右键切换点到的那个面。
//! 手持更高档的同种机器右键是原地换档（见 `upgrade`）。

#[cfg(feature = "factory")]
mod upgrade;

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput};

#[cfg(feature = "factory")]
use crate::survival::Mode;
#[cfg(feature = "factory")]
use mw_items::{ItemId, ItemStack};
#[cfg(feature = "factory")]
use mw_machine::{FaceMode, FACE_STEPS};
#[cfg(feature = "factory")]
use mw_player::UseAction;
#[cfg(feature = "factory")]
use mw_world::BlockPos;

#[cfg(feature = "factory")]
fn name(survival: &Survival<'_>, id: ItemId) -> String {
    crate::i18n::item_def_name(survival.items.get(id))
}

impl VoxelGame {
    /// 本帧右键是不是一次快速放取：是就做掉并返回 `true`，不再开窗口或放方块。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables, clippy::ptr_arg))]
    pub(crate) fn quick_machine(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))] mut survival: Option<
            &mut Survival<'_>,
        >,
        notes: &mut Vec<String>,
    ) -> bool {
        #[cfg(feature = "factory")]
        if let Some(hit) = out.target.filter(|_| input.use_pressed) {
            let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            let wrench = survival.as_deref().is_some_and(|s| {
                let held = s.inv.held().map(|h| s.items.get(h.item));
                held.is_some_and(|i| i.key == crate::arrow_use::ARROW_ITEM)
            });
            let used = matches!(out.action, Some(UseAction::Use(c)) if c == hit.cell);
            if input.movement.sneak {
                return if wrench {
                    self.copy_setup(pos, notes)
                } else {
                    self.quick_take(pos, survival, notes)
                };
            }
            if used && wrench {
                let normal = hit.normal.to_array();
                return self.paste_setup(pos, notes) || self.turn_face(pos, normal, notes);
            }
            if used && self.upgrade_machine(pos, survival.as_deref_mut(), notes) {
                return true;
            }
            if used {
                return self.quick_insert(pos, survival, notes);
            }
        }
        false
    }
}

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 把手里这叠放进机器。只收这台机器某条配方用得上的料和发电机能烧的燃料，
    /// 别的东西返回 `false`，右键照旧开窗口。
    fn quick_insert(
        &mut self,
        pos: BlockPos,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let Some(s) = survival else { return false };
        let Some(held) = s.inv.held().filter(|h| h.data.is_none()) else {
            return false;
        };
        let key = s.items.get(held.item).key.clone();
        let id = held.item.0;
        let Some(ind) = self.industry() else {
            return false;
        };
        let moved = if ind.is_generator(pos) {
            ind.add_fuel(pos, &key, held.count)
        } else {
            let used = ind
                .shop
                .recipes_at(pos)
                .iter()
                .any(|r| r.inputs.iter().any(|&(i, _)| i == id));
            if !used {
                return false;
            }
            ind.with_machine(pos, |m| m.input.insert(id, held.count))
                .unwrap_or(0)
        };
        if moved == 0 {
            return false;
        }
        if s.mode == Mode::Survival {
            let left = held.count - moved;
            let slot = s.inv.selected;
            let rest = (left > 0).then(|| ItemStack::new(held.item, left));
            s.inv.inv.set(slot, rest);
        }
        let (name, count) = (name(s, held.item), moved.to_string());
        notes.push(crate::i18n::tr_args(
            "play.quick.put",
            &[("name", &name), ("count", &count)],
        ));
        true
    }

    /// 把机器输出格里的东西收进背包。背包放不下的留在机器里。指着的不是机器返回 `false`。
    fn quick_take(
        &mut self,
        pos: BlockPos,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let Some(s) = survival.filter(|s| s.inv.held().is_none()) else {
            return false;
        };
        let Some(ind) = self.industry() else {
            return false;
        };
        let Some(ready) = ind.read_machine(pos, |m| m.output.items()) else {
            return false;
        };
        let mut got = Vec::new();
        let mut full = false;
        for (id, n) in ready {
            let item = ItemId(id);
            let taken = ind
                .with_machine(pos, |m| m.output.extract(id, n))
                .unwrap_or(0);
            let left = s
                .inv
                .give(s.items, ItemStack::new(item, taken))
                .map_or(0, |r| r.count);
            if left > 0 {
                full = true;
                ind.with_machine(pos, |m| m.output.insert(id, left));
            }
            if taken > left {
                got.push(format!("{} ×{}", name(s, item), taken - left));
            }
        }
        if !got.is_empty() {
            let list = got.join(" ");
            notes.push(crate::i18n::tr_args("play.quick.take", &[("list", &list)]));
        }
        if full {
            notes.push(crate::i18n::tr("play.quick.full"));
        }
        true
    }

    /// 记下这台机器的配方选择和各面进出。指着的不是机器时清掉记着的设置。
    fn copy_setup(&mut self, pos: BlockPos, notes: &mut Vec<String>) -> bool {
        let read = self
            .industry()
            .and_then(|ind| ind.read_machine(pos, |m| (m.recipe_choice(), m.faces())));
        let Some(setup) = read else {
            if self.copied_recipe.take().is_some() {
                notes.push(crate::i18n::tr("play.quick.cleared"));
            }
            return false;
        };
        self.copied_recipe = Some(setup);
        notes.push(crate::i18n::tr("play.quick.copied"));
        true
    }

    /// 把记下的设置用到这台机器上。没复制过或指着的不是机器返回 `false`。
    fn paste_setup(&mut self, pos: BlockPos, notes: &mut Vec<String>) -> bool {
        let Some((choice, faces)) = self.copied_recipe else {
            return false;
        };
        let Some(ind) = self.industry() else {
            return false;
        };
        if ind.with_machine(pos, |m| m.set_faces(faces)).is_none() {
            return false;
        }
        let refused =
            !ind.shop.recipes_at(pos).is_empty() && ind.set_machine_recipe(pos, choice).is_err();
        notes.push(crate::i18n::tr(match refused {
            true => "play.quick.paste_refused",
            false => "play.quick.pasted",
        }));
        true
    }

    /// 扳手点哪个面，哪个面换下一种进出设置。
    fn turn_face(&mut self, pos: BlockPos, normal: [i32; 3], notes: &mut Vec<String>) -> bool {
        let Some(face) = FACE_STEPS.iter().position(|&s| s == normal) else {
            return false;
        };
        let turned = self.industry().and_then(|ind| {
            ind.with_machine(pos, |m| {
                let mode = m.face_mode(face).next();
                m.set_face_mode(face, mode);
                mode
            })
        });
        let Some(mode) = turned else { return false };
        notes.push(face_text(face, mode));
        true
    }
}

#[cfg(feature = "factory")]
pub(crate) fn face_text(face: usize, mode: FaceMode) -> String {
    const SIDES: [&str; 6] = ["east", "west", "up", "down", "south", "north"];
    let side = crate::i18n::tr(&format!("play.face.{}", SIDES[face]));
    let key = match mode {
        FaceMode::Both => "play.face.both",
        FaceMode::In => "play.face.in",
        FaceMode::Out => "play.face.out",
        FaceMode::Closed => "play.face.closed",
    };
    let mode = crate::i18n::tr(key);
    crate::i18n::tr_args("play.face.line", &[("side", &side), ("mode", &mode)])
}

/// 改过进出的面列成一行，全通时为 `None`。
#[cfg(feature = "factory")]
pub(crate) fn face_summary(machine: &mw_machine::Machine) -> Option<String> {
    let list: Vec<String> = (0..FACE_STEPS.len())
        .map(|face| (face, machine.face_mode(face)))
        .filter(|&(_, mode)| mode != FaceMode::Both)
        .map(|(face, mode)| face_text(face, mode))
        .collect();
    (!list.is_empty()).then(|| list.join("  "))
}
