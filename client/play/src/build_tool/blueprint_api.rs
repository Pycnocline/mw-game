//! 蓝图：把一个方框里的方块和机器设置记下来，在别处照着放一份。
//!
//! 只平移，不旋转。方块按注册名记录（朝向已含在变体名里），机器设置按格记成文字：
//! 锁定的配方是 `recipe:<编号>`，改过的各面进出是 `faces:<位图>`，管件设置是 `Industry::config_of` 的原文。
//! 放的部分在 `paste`。

use crate::game::VoxelGame;
use mw_gear::tools_blueprint_projection_later::{Blueprint, Selection};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// 一次最多框多少格（64×64×64）。
pub const MAX_BLUEPRINT_CELLS: u64 = 262_144;

pub(super) fn cell_count(a: BlockPos, b: BlockPos) -> u64 {
    Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z])
        .size()
        .iter()
        .map(|&n| u64::from(n))
        .product()
}

impl VoxelGame {
    /// 记下 `a`、`b` 两角围成的方框。超过 [`MAX_BLUEPRINT_CELLS`] 或框里什么都没有返回 `None`。
    pub fn blueprint_copy(&mut self, a: BlockPos, b: BlockPos) -> Option<Blueprint> {
        if cell_count(a, b) > MAX_BLUEPRINT_CELLS {
            return None;
        }
        let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let mut bp = area.scan("", "", |[x, y, z]| {
            let id = world
                .block(BlockPos::new(x, y, z))
                .filter(|&id| id != AIR && !self.is_fill(id))?;
            Some((registry.def(id)?.name.clone(), 0))
        });
        if bp.palette.is_empty() {
            return None;
        }
        let [sx, sy, sz] = bp.size.map(|n| n as i32);
        for y in 0..sy {
            for z in 0..sz {
                for x in 0..sx {
                    let index = bp.index([x as u32, y as u32, z as u32]);
                    let Some(i) = index.filter(|&i| bp.cells[i] > 0) else {
                        continue;
                    };
                    let at = BlockPos::new(area.min[0] + x, area.min[1] + y, area.min[2] + z);
                    let lines = match self.machine_home(at) == at {
                        true => self.settings_at(at),
                        false => Vec::new(),
                    };
                    if !lines.is_empty() {
                        bp.configs.insert(i as u32, lines.join("\n"));
                    }
                }
            }
        }
        Some(bp)
    }

    /// 一格上可以照抄的设置文字。
    #[cfg(feature = "factory")]
    fn settings_at(&mut self, at: BlockPos) -> Vec<String> {
        let Some(ind) = self.industry() else {
            return Vec::new();
        };
        if let Some(faces) = ind.read_machine(at, |machine| machine.faces()) {
            let locked = ind.machine_recipe(at).map(|r| format!("recipe:{r}"));
            let sides = (faces != 0).then(|| format!("faces:{faces}"));
            return locked.into_iter().chain(sides).collect();
        }
        // 空名单是默认值，不记。
        let mut lines = ind.config_of(at);
        lines.retain(|l| !l.ends_with(':'));
        lines
    }

    #[cfg(not(feature = "factory"))]
    fn settings_at(&mut self, _at: BlockPos) -> Vec<String> {
        Vec::new()
    }

    /// 把一行设置套到 `at`；机器或管件还没被认出时返回 `false`。
    #[cfg(feature = "factory")]
    pub(crate) fn apply_setting(&mut self, at: BlockPos, line: &str) -> bool {
        let Some(ind) = self.industry() else {
            return false;
        };
        if let Some(id) = line.strip_prefix("recipe:") {
            return ind.set_machine_recipe(at, id.parse().ok()).is_ok();
        }
        if let Some(faces) = line.strip_prefix("faces:") {
            let faces = faces.parse().unwrap_or(0);
            return ind
                .with_machine(at, |machine| machine.set_faces(faces))
                .is_some();
        }
        ind.configure(at, line).is_ok()
    }

    #[cfg(not(feature = "factory"))]
    pub(crate) fn apply_setting(&mut self, _at: BlockPos, _line: &str) -> bool {
        true
    }

    /// 把扳手复制的设置（配方与各面进出）套到方框里每台机器上，返回（套上的，配方做不了的）台数。
    #[cfg(feature = "factory")]
    pub fn apply_setup_in(
        &mut self,
        a: BlockPos,
        b: BlockPos,
        (choice, faces): (Option<u32>, u16),
    ) -> (u32, u32) {
        let area = Selection::from_markers([a.x, a.y, a.z], [b.x, b.y, b.z]);
        let (mut done, mut refused) = (0, 0);
        let whole = |g: &Self, at| g.machine_home(at) == at;
        for x in area.min[0]..=area.max[0] {
            for y in area.min[1]..=area.max[1] {
                for z in area.min[2]..=area.max[2] {
                    let at = BlockPos::new(x, y, z);
                    if self.block(at).is_none_or(|b| b == AIR) {
                        continue;
                    }
                    let counted = whole(self, at);
                    let Some(ind) = self.industry().filter(|_| counted) else {
                        continue;
                    };
                    if ind
                        .with_machine(at, |machine| machine.set_faces(faces))
                        .is_none()
                    {
                        continue;
                    }
                    let cannot = !ind.shop.recipes_at(at).is_empty()
                        && ind.set_machine_recipe(at, choice).is_err();
                    match cannot {
                        false => done += 1,
                        true => refused += 1,
                    }
                }
            }
        }
        (done, refused)
    }
}
