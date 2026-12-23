//! 权威端移动碰撞用的形状与连接表。权威端不读资源包，连接臂与接受连接的组位图由
//! 客户端测试 `client/play/tests/walk_shapes.rs` 从默认资源包生成到 `walk_links.txt` 并核对。

use mw_world::state::{Aabb, Shape};
use mw_world::{
    Arms, BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, PartBox, PartsShape, Tilt,
};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

/// 连接表：带臂的形状按组号与模板下标登记，接受连接的方块按位掩码登记。
struct WalkLinks {
    arms: Vec<[Vec<Aabb>; 6]>,
    parts: BTreeMap<&'static str, (u8, usize)>,
    links: BTreeMap<&'static str, u32>,
}

static LINKS: LazyLock<WalkLinks> = LazyLock::new(|| parse_links(include_str!("walk_links.txt")));

fn parse_box(text: &str) -> Option<Aabb> {
    let mut n = text.split(' ').map(str::parse::<u8>);
    let mut next = || n.next()?.ok();
    let min = [next()?, next()?, next()?];
    let max = [next()?, next()?, next()?];
    Some(Aabb::new(min, max))
}

fn parse_links(text: &'static str) -> WalkLinks {
    let mut arms = Vec::new();
    let mut parts = BTreeMap::new();
    let mut links = BTreeMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        match cols.as_slice() {
            ["arm", id, dirs] => {
                let idx: usize = match id.parse() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if idx != arms.len() {
                    continue;
                }
                let parsed: Vec<Vec<Aabb>> = dirs
                    .split('|')
                    .map(|d| d.split(';').filter_map(parse_box).collect())
                    .collect();
                if let Ok(six) = parsed.try_into() {
                    arms.push(six);
                }
            }
            ["part", name, group, arm_id] => {
                if let (Ok(g), Ok(a)) = (group.parse(), arm_id.parse()) {
                    parts.insert(*name, (g, a));
                }
            }
            ["link", name, mask] => {
                if let Ok(m) = u32::from_str_radix(mask, 16) {
                    links.insert(*name, m);
                }
            }
            _ => {}
        }
    }
    WalkLinks { arms, parts, links }
}

/// 方块接哪几类连接臂。转向的几种写法（`base:x:east`）和朝北的一样时，清单里只列朝北的。
fn link_groups(name: &str) -> u32 {
    let listed = |name: &str| LINKS.links.get(name).copied();
    let turned = || listed(name.rsplit_once(':')?.0);
    listed(name).or_else(turned).unwrap_or(0)
}

fn part_box(aabb: Aabb) -> PartBox {
    PartBox {
        aabb,
        textures: [0; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    }
}

fn part_shape(name: &str, core: &[Aabb]) -> Option<PartsShape> {
    let &(group, arm_id) = LINKS.parts.get(name)?;
    let raw = LINKS.arms.get(arm_id)?;
    if core.is_empty() {
        return None;
    }
    let body = core.iter().copied().map(part_box).collect();
    let arms = Arms {
        group,
        boxes: std::array::from_fn(|d| raw[d].iter().copied().map(part_box).collect()),
    };
    PartsShape::new(body, Some(arms)).ok()
}

/// 某一格实际阻挡身体的盒子。整格与空处不分配内存。
pub(in crate::authority) enum WalkBoxes {
    /// 按整格阻挡。
    Full,
    /// 完全不阻挡。
    Empty,
    /// 不满一格或含连接臂的具体盒子，单位 1/32 格。
    Parts(Vec<Aabb>),
}

impl WalkBoxes {
    /// 取出阻挡盒子切片。
    pub(in crate::authority) fn as_slice(&self) -> &[Aabb] {
        match self {
            Self::Full => &[Aabb::FULL],
            Self::Empty => &[],
            Self::Parts(boxes) => boxes.as_slice(),
        }
    }

    /// 是否没有任何阻挡盒子。
    pub(in crate::authority) fn is_empty(&self) -> bool {
        match self {
            Self::Full => false,
            Self::Empty => true,
            Self::Parts(boxes) => boxes.is_empty(),
        }
    }
}

/// 按方块编号保存移动碰撞所需的最小定义，直接交给 `mw_world::walk::walk_boxes`。
pub(super) struct WalkDefs {
    defs: Vec<BlockDef>,
}

impl WalkDefs {
    pub(super) fn with_capacity(cap: usize) -> Self {
        Self {
            defs: Vec::with_capacity(cap),
        }
    }

    pub(super) fn push(&mut self, name: &str, solid: bool, boxes: &[Aabb]) {
        let mut def = BlockDef::solid(name, 0);
        def.solid = solid;
        def.link_groups = link_groups(name);
        let shape_boxes = super::shapes::partial_boxes(name).unwrap_or(boxes);
        def.shape = if let Some(part) = part_shape(name, shape_boxes) {
            Shape::Parts(Arc::new(part))
        } else if boxes == [Aabb::FULL] || boxes.is_empty() {
            Shape::Full
        } else {
            Shape::Boxes(boxes.into())
        };
        self.defs.push(def);
    }

    /// 最近登记的方块在整机里的角色和外形，取自完整注册表。
    pub(super) fn wear(&mut self, known: Option<&BlockDef>) {
        if let (Some(def), Some(known)) = (self.defs.last_mut(), known) {
            def.body.clone_from(&known.body);
            def.hull.clone_from(&known.hull);
        }
    }

    pub(super) fn set_override(&mut self, id: BlockId, solid: bool, keep_shape: bool) {
        if let Some(def) = self.defs.get_mut(id.0 as usize) {
            def.solid = solid;
            if !keep_shape {
                def.shape = Shape::Full;
            }
        }
    }

    pub(super) fn boxes(&self, world: &dyn BlockAccess, pos: BlockPos, id: BlockId) -> WalkBoxes {
        let def = self.defs.get(id.0 as usize);
        if def.is_some_and(|d| matches!(d.shape, Shape::Full) && d.body.is_none()) {
            return WalkBoxes::Full;
        }
        match mw_world::walk::walk_boxes(world, self, pos) {
            None => WalkBoxes::Full,
            Some(boxes) if boxes.is_empty() => WalkBoxes::Empty,
            Some(boxes) => WalkBoxes::Parts(boxes),
        }
    }
}

impl BlockRegistry for WalkDefs {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.defs
            .iter()
            .position(|d| d.name == name)
            .map(|i| BlockId(i as u32))
    }

    fn len(&self) -> usize {
        self.defs.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_links_parse_cleanly_and_cover_fences_and_conduits() {
        let text = include_str!("walk_links.txt");
        let parsed = parse_links(text);
        let expect_arms = text.lines().filter(|l| l.starts_with("arm\t")).count();
        let expect_parts = text.lines().filter(|l| l.starts_with("part\t")).count();
        let expect_links = text.lines().filter(|l| l.starts_with("link\t")).count();
        assert_eq!(parsed.arms.len(), expect_arms);
        assert_eq!(parsed.parts.len(), expect_parts);
        assert_eq!(parsed.links.len(), expect_links);
        assert!(parsed.parts.contains_key("base:fence_wood"));
        assert!(parsed.parts.contains_key("base:pen_fence"));
        assert!(parsed.parts.contains_key("base:pipe"));
        assert!(parsed.parts.contains_key("base:cable"));
        assert!(parsed.parts.contains_key("base:vault_line_light"));
        assert!(parsed.links.contains_key("base:stone"));
        assert!(parsed.links.contains_key("base:fence_gate_wood"));
        assert_ne!(link_groups("base:press"), 0);
        assert_eq!(link_groups("base:press:east"), link_groups("base:press"));
        assert_eq!(link_groups("base:nothing"), 0);
    }
}
