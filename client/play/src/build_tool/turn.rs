//! 手里的蓝图：转 90 度、左右翻面、列材料。
//!
//! 坐标换算用 `mw_gear` 的 `Transform`。朝向记在变体名里，所以方块要换成同一族转过去的变体，
//! 机器各面进出的位图也跟着转。占好几格的整机占位随主格朝向转，翻面时占位不跟着翻。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_gear::tools_blueprint_projection_later::{Blueprint, Transform};
use mw_world::{BlockRegistry, StateKind};
use std::collections::BTreeMap;

/// 顺时针转一下后各面挪到哪（面号：东、西、上、下、南、北）。
const TURNED: [usize; 6] = [4, 5, 2, 3, 1, 0];
/// 左右翻面：东西对调。
const FLIPPED: [usize; 6] = [1, 0, 2, 3, 4, 5];

fn move_faces(faces: u16, to: [usize; 6]) -> u16 {
    (0..6).fold(0, |out, f| out | (((faces >> (2 * f)) & 3) << (2 * to[f])))
}

/// 一族变体里序号 `index` 翻面、再转 `turns` 次后的序号。
fn move_index(kind: StateKind, index: u8, mirror: bool, turns: u8) -> u8 {
    // 水平朝向 0 北、1 东、2 南、3 西：翻面换东西，转一下加一。
    let heading = |h: u8| {
        let h = if mirror && h % 2 == 1 { 4 - h } else { h };
        (h + turns) % 4
    };
    match kind {
        StateKind::Facing4 => heading(index),
        StateKind::Facing6 | StateKind::Mounted if index < 4 => heading(index),
        StateKind::Stairs => (index / 4) * 4 + heading(index % 4),
        // 轴向：1 沿 x，2 沿 z，转奇数次对调。
        StateKind::Axis if index > 0 && turns % 2 == 1 => 3 - index,
        _ => index,
    }
}

/// 方块名翻面、旋转后的名字；本局不认得或没有朝向的原样返回。
fn move_block(registry: &dyn BlockRegistry, name: &str, mirror: bool, turns: u8) -> String {
    let moved = || {
        let id = registry.lookup(name)?;
        let state = registry.state(id)?;
        let index = move_index(state.kind, state.index, mirror, turns);
        Some(registry.def(registry.variant(id, index)?)?.name.clone())
    };
    moved().unwrap_or_else(|| name.to_string())
}

fn move_setting(line: &str, mirror: bool, turns: u8) -> String {
    let Some(mut faces) = line.strip_prefix("faces:").and_then(|f| f.parse().ok()) else {
        return line.to_string();
    };
    if mirror {
        faces = move_faces(faces, FLIPPED);
    }
    for _ in 0..turns {
        faces = move_faces(faces, TURNED);
    }
    format!("faces:{faces}")
}

/// 把蓝图先左右翻面（`mirror`），再顺时针转 `turns` 个直角。
pub(super) fn moved(
    bp: &Blueprint,
    registry: &dyn BlockRegistry,
    mirror: bool,
    turns: u8,
) -> Blueprint {
    let turns = turns % 4;
    let map = Transform {
        quarter_turns: turns,
        mirror,
        offset: [0; 3],
    };
    let mut out = bp.clone();
    out.size = map.out_size(bp.size);
    out.palette = bp
        .palette
        .iter()
        .map(|n| move_block(registry, n, mirror, turns))
        .collect();
    out.configs.clear();
    for y in 0..bp.size[1] {
        for z in 0..bp.size[2] {
            for x in 0..bp.size[0] {
                let Some(from) = bp.index([x, y, z]) else {
                    continue;
                };
                let (at, facing) = map.map_local(bp.size, [x, y, z], bp.facings[from]);
                let Some(to) = out.index(at) else {
                    continue;
                };
                out.cells[to] = bp.cells[from];
                out.facings[to] = facing;
                if let Some(text) = bp.configs.get(&(from as u32)) {
                    let lines: Vec<_> = text
                        .lines()
                        .map(|l| move_setting(l, mirror, turns))
                        .collect();
                    out.configs.insert(to as u32, lines.join("\n"));
                }
            }
        }
    }
    out
}

impl VoxelGame {
    /// 把手里的蓝图翻面或转一下。没有蓝图返回 `false`。
    pub fn turn_blueprint(&mut self, mirror: bool, turns: u8) -> bool {
        let Some(bp) = self.build.blueprint.take() else {
            return false;
        };
        self.build.blueprint = Some(moved(&bp, &*self.registry, mirror, turns));
        true
    }

    /// 放一份手里的蓝图要用的料：每种写需要多少，生存模式再写背包里有多少。
    pub(super) fn list_materials(&self, survival: Option<&Survival<'_>>, notes: &mut Vec<String>) {
        let Some(bp) = &self.build.blueprint else {
            return super::note(notes, "play.build.no_blueprint");
        };
        let mut need = BTreeMap::new();
        for &cell in bp.cells.iter().filter(|&&c| c > 0) {
            *need.entry(cell).or_insert(0u32) += 1;
        }
        let survival = survival.filter(|s| s.mode == Mode::Survival);
        let rows: Vec<String> = need
            .into_iter()
            .map(|(cell, count)| {
                let name = &bp.palette[usize::from(cell) - 1];
                let item = self
                    .registry
                    .lookup(name)
                    .and_then(|id| self.bindings.item_of(id));
                match (item, survival) {
                    (Some(item), Some(s)) => format!(
                        "{} {}/{count}",
                        crate::i18n::item_def_name(s.items.get(item)),
                        s.inv.inv.count(item)
                    ),
                    (Some(item), None) => {
                        let items = &self.dim.simulation.state().base.items;
                        format!("{} ×{count}", crate::i18n::item_def_name(items.get(item)))
                    }
                    (None, _) => format!("{name} ×{count}"),
                }
            })
            .collect();
        let key = match survival {
            Some(_) => "play.build.materials_have",
            None => "play.build.materials",
        };
        notes.push(crate::i18n::tr_args(key, &[("list", &rows.join(" · "))]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, Registry};
    use mw_worldgen::Palette;

    /// 第一个指定族的方块名（序号 0）。
    fn family(registry: &Registry, kind: StateKind) -> (String, BlockId) {
        (0..registry.len() as u32)
            .map(BlockId)
            .find_map(|id| {
                let s = registry.state(id).filter(|s| s.kind == kind)?;
                Some((registry.def(s.first)?.name.clone(), s.first))
            })
            .expect("有这一族")
    }

    fn bar(palette: Vec<String>) -> Blueprint {
        Blueprint {
            version: 1,
            name: String::new(),
            author: String::new(),
            size: [2, 1, 1],
            palette,
            cells: vec![1, 2],
            facings: vec![0, 0],
            configs: BTreeMap::from([(0, "recipe:7\nfaces:5".to_string())]),
        }
    }

    #[test]
    fn turning_moves_cells_variants_and_machine_faces() {
        let mut registry = Registry::new();
        Palette::register(&mut registry).unwrap();
        registry
            .register_stateful(
                mw_world::BlockDef::solid("base:probe", 0),
                StateKind::Stairs,
            )
            .unwrap();
        let (stairs, first) = family(&registry, StateKind::Stairs);
        let bp = bar(vec!["base:stone".into(), stairs.clone()]);
        let turned = moved(&bp, &registry, false, 1);
        // 东西向的一排转成南北向，原来的西头在北。
        assert_eq!(turned.size, [1, 1, 2]);
        assert_eq!(turned.cells, [1, 2]);
        let east = registry.variant(first, 1).unwrap();
        assert_eq!(turned.palette[1], registry.def(east).unwrap().name);
        // faces:5 是东、西两面只进；转一下成南（面 4）、北（面 5）。
        let south_north = (1 << 8) | (1 << 10);
        assert_eq!(turned.configs[&0], format!("recipe:7\nfaces:{south_north}"));
        // 四下转回原样，翻两次也一样。
        let mut back = bp.clone();
        for _ in 0..4 {
            back = moved(&back, &registry, false, 1);
        }
        assert_eq!(back, bp);
        let flipped = moved(&bp, &registry, true, 0);
        assert_eq!(flipped.cells, [2, 1]);
        // 朝北的台阶左右翻面还是朝北。
        assert_eq!(flipped.palette[1], stairs);
        assert_eq!(flipped.configs.keys().collect::<Vec<_>>(), [&1]);
        assert_eq!(moved(&flipped, &registry, true, 0), bp);
    }
}
