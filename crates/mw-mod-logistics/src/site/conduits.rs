//! 世界里的管线标签：标签表、标签外观表和手持打标器。
//!
//! 本模块只持有数据并转发给 `mw-logistics`，不画图、不读输入。界面里的标签选择器
//! 通过 [`Conduits::apply_choice`] 提交一次选择，渲染器通过 [`Conduits::tags`] 和
//! [`Conduits::looks`] 读取每格的标签与外观。

use super::nets::Scope;
use mw_logistics::arrow::Arrows;
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::labeler::Labeler;
use mw_logistics::tag::{Tag, TagMap};
use mw_logistics::tag_look::{LookError, TagLook, TagLooks};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent};

/// 手持打标器的四种操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelerAction {
    /// 只改点中的这一格。
    Cell(BlockPos),
    /// 沿一条拖出来的线改，路径上不是管线的格子跳过。
    Line(Vec<BlockPos>),
    /// 改整张相连的同类管线网络，不覆盖已有标签。
    Network(BlockPos),
}

/// 会话里的管线标签状态。
pub struct Conduits {
    blocks: ConduitBlocks,
    tags: TagMap,
    looks: TagLooks,
    arrows: Arrows,
    changed: bool,
    /// 标签或箭头变过的格子，和 `changed` 一起取走。
    touched: Scope,
}

impl Conduits {
    /// 从方块表提取本局可用的型号。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        Self {
            blocks: ConduitBlocks::from_registry(registry),
            tags: TagMap::default(),
            looks: TagLooks::default(),
            arrows: Arrows::default(),
            changed: false,
            touched: Scope::default(),
        }
    }

    /// 每格的标签，渲染器按区块读取。
    pub fn tags(&self) -> &TagMap {
        &self.tags
    }

    /// 标签的名称、图标和颜色。
    pub fn looks(&self) -> &TagLooks {
        &self.looks
    }

    /// 玩家设的流向箭头。管线网络按它定一条线的方向。
    pub fn arrows(&self) -> &Arrows {
        &self.arrows
    }

    /// 让这一格管线朝相邻的 `toward` 流。这一格不是管线、`toward` 不相邻或箭头没变时返回 `false`。
    pub fn set_arrow(&mut self, world: &World, cell: BlockPos, toward: BlockPos) -> bool {
        let is_conduit = world
            .block(cell)
            .is_some_and(|b| self.blocks.get(b).is_some());
        let changed = is_conduit && self.arrows.set(cell, toward);
        self.note(changed, cell);
        changed
    }

    /// 服务端用：调用方已经认定这一格是管线。`None` 取下箭头。
    pub fn point(&mut self, cell: BlockPos, toward: Option<BlockPos>) {
        let changed = match toward {
            Some(toward) => self.arrows.set(cell, toward),
            None => self.arrows.clear(cell),
        };
        self.note(changed, cell);
    }

    /// 取下这一格的箭头，线路回到默认方向。
    pub fn clear_arrow(&mut self, cell: BlockPos) -> bool {
        let changed = self.arrows.clear(cell);
        self.note(changed, cell);
        changed
    }

    /// 管线方块名称表，供路径与绘制判断某个方块是不是管线。
    pub fn blocks(&self) -> &ConduitBlocks {
        &self.blocks
    }

    /// 最小的、既没标过格子也没登记外观的标签号。
    pub fn free_tag(&self) -> Tag {
        let taken: std::collections::BTreeSet<Tag> = self
            .tags
            .entries()
            .map(|(_, t)| t)
            .chain(self.looks.entries().map(|(t, _)| t))
            .collect();
        (1..=Tag::MAX)
            .find(|t| !taken.contains(t))
            .unwrap_or(Tag::MAX)
    }

    /// 右键吸取：光标下管线的标签。
    pub fn pick(&self, world: &World, pos: BlockPos) -> Option<Tag> {
        self.labeler(world).pick(&self.tags, pos)
    }

    /// 用 `tag` 执行一次打标，返回被改动的格数。
    pub fn label(&mut self, world: &World, action: &LabelerAction, tag: Tag) -> usize {
        let lab = Labeler {
            world,
            blocks: &self.blocks,
        };
        let n = match action {
            LabelerAction::Cell(p) => lab.tag_cell(&mut self.tags, *p, tag),
            LabelerAction::Line(path) => lab.tag_line(&mut self.tags, path, tag),
            LabelerAction::Network(p) => lab.tag_network(&mut self.tags, *p, tag),
        };
        if n > 0 {
            self.changed = true;
            match action {
                LabelerAction::Cell(p) => self.touched.add(*p),
                LabelerAction::Line(path) => path.iter().for_each(|&p| self.touched.add(p)),
                LabelerAction::Network(_) => self.touched = Scope::everything(),
            }
        }
        n
    }

    /// 标签和箭头自上次取走以来变过的范围，没变过返回 `None`。管线网络靠它决定重扫哪里。
    pub fn take_changes(&mut self) -> Option<Scope> {
        std::mem::take(&mut self.changed).then(|| std::mem::take(&mut self.touched))
    }

    /// 整张表换过，下次重建时全部重扫。
    pub(crate) fn tables_replaced(&mut self) {
        self.changed = true;
        self.touched = Scope::everything();
    }

    fn note(&mut self, changed: bool, cell: BlockPos) {
        if changed {
            self.changed = true;
            self.touched.add(cell);
        }
    }

    /// 界面选择器提交的一次选择：先登记标签的外观，再执行打标。
    /// 外观被拒绝（名称过长、标签 0）时不打标，状态不变。
    pub fn apply_choice(
        &mut self,
        world: &World,
        tag: Tag,
        look: TagLook,
        action: &LabelerAction,
    ) -> Result<usize, LookError> {
        self.looks.set(tag, look)?;
        Ok(self.label(world, action, tag))
    }

    /// 世界事件：管线方块被拆掉或换成别的方块时清掉那一格的标签。
    /// 管内货物不在这里处理，所以不会因此丢失。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, .. } = *event {
                let still_conduit = world
                    .block(pos)
                    .is_some_and(|b| self.blocks.get(b).is_some());
                if !still_conduit {
                    self.note(self.tags.tag_at(pos) != 0, pos);
                    self.tags.remove(pos);
                    let cleared = self.arrows.clear(pos);
                    self.note(cleared, pos);
                }
            }
        }
    }

    pub(crate) fn tables_mut(&mut self) -> (&mut TagMap, &mut TagLooks, &mut Arrows) {
        (&mut self.tags, &mut self.looks, &mut self.arrows)
    }

    fn labeler<'a>(&'a self, world: &'a World) -> Labeler<'a, World> {
        Labeler {
            world,
            blocks: &self.blocks,
        }
    }
}
