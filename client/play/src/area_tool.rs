//! 区域建造器：手持右键对框选区域作业。规则与账本在 `mw_packs::area`，这里只接世界与提示。
//!
//! 先用 B 记两个角。副手拿方块右键填空，潜行右键替换；副手空着右键收回，潜行右键撤销。
//! 联机时只把选区和是否潜行发给服务端，由服务端按同一套规则裁决。

use crate::game::VoxelGame;
use crate::saving::Saving;
use crate::survival::{Mode, Survival};
use mw_items::ItemId;
use mw_packs::area::{builder_tier, AreaError, AreaJob, AreaStop, AreaTool, AreaWorld};
use mw_player::FrameInput;
use mw_runtime::StateStore;
use mw_world::body::cells_of;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, AIR, UNBREAKABLE};

pub(crate) use mw_packs::area::AREA_DOMAIN;

/// 读本维度的建造器账本；读不出时记一行，从空的开始。
pub(crate) fn open(saving: Option<&Saving>) -> AreaTool {
    let read = saving.map(|s| s.with_store(|st| st.read_state(AREA_DOMAIN)));
    let tool = match read {
        Some(Ok(Some(bytes))) => AreaTool::decode(&bytes),
        Some(Err(e)) => Err(e.to_string()),
        _ => Ok(AreaTool::default()),
    };
    tool.unwrap_or_else(|e| {
        eprintln!("存档里的区域建造器记录读不出：{e}，撤销记录清空");
        AreaTool::default()
    })
}

/// 写本维度的建造器账本，什么都没有就删掉这个域。
pub(crate) fn save(tool: &AreaTool, store: &mut dyn StateStore) -> Result<(), String> {
    if tool.is_empty() {
        store.remove_state(AREA_DOMAIN)
    } else {
        store.write_state(AREA_DOMAIN, &tool.encode())
    }
    .map_err(|e| e.to_string())
}

fn say(key: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::tr_args(key, args)
}

struct Reach<'a> {
    game: &'a mut VoxelGame,
    survival_items: &'a mw_items::ItemRegistry,
}

impl Reach<'_> {
    /// 整格的实心或半透明方块，且拆装它不牵涉机器、容器、液体和多格结构。
    fn plain(&self, block: BlockId) -> Option<ItemId> {
        let g = &*self.game;
        let def = g.registry.def(block)?;
        let item = g.bindings.item_of(block)?;
        let whole = def.solid && (def.opaque || def.translucent);
        let ok = block != AIR
            && whole
            && !def.usable
            && !def.liquid
            && def.break_ms != UNBREAKABLE
            && g.bindings.block_of(item) == Some(block)
            && !g.is_fill(block)
            && cells_of(&*g.registry, BlockPos::new(0, 0, 0), block)
                .next()
                .is_none()
            && mw_mod_containers::lock_slots(&def.name).is_none()
            && self.survival_items.id(&self.survival_items.get(item).key) == Some(item);
        ok.then_some(item)
    }
}

impl AreaWorld for Reach<'_> {
    fn block(&self, [x, y, z]: [i32; 3]) -> Option<BlockId> {
        self.game.dim.streamer.world().block(BlockPos::new(x, y, z))
    }

    fn set(&mut self, [x, y, z]: [i32; 3], block: BlockId) {
        let at = BlockPos::new(x, y, z);
        if self.game.set_block(at, block).is_some() {
            self.game.dim.streamer.mark_interactive(at);
        }
    }

    fn movable(&self, [x, y, z]: [i32; 3], block: BlockId) -> Option<ItemId> {
        let at = BlockPos::new(x, y, z);
        let base = &self.game.dim.simulation.state().base;
        let world = self.game.dim.streamer.world();
        let held = base.chests.is_chest(world, at) || base.furnaces.is_furnace(world, at);
        self.plain(block).filter(|_| !held)
    }

    fn placeable(&self, block: BlockId) -> Option<ItemId> {
        self.plain(block)
    }

    fn block_of(&self, item: ItemId) -> Option<BlockId> {
        self.game.bindings.block_of(item)
    }
}

/// `key` 是不是区域建造器：登记成方块，右键却是对框选的区域施工，不会放下自己。
pub fn is_area_builder(key: &str) -> bool {
    builder_tier(key).is_some()
}

fn refusal(e: AreaError) -> String {
    match e {
        AreaError::Busy(ms) => say("play.area.busy", &[("s", &ms.div_ceil(1000).to_string())]),
        AreaError::TooBig(edge) => say("play.area.too_big", &[("edge", &edge.to_string())]),
        AreaError::BadBlock => say("play.area.bad_block", &[]),
        AreaError::Fixed(n) => say("play.area.fixed", &[("count", &n.to_string())]),
        AreaError::Unloaded => say("play.area.unloaded", &[]),
        AreaError::Rule(why) => why,
    }
}

impl VoxelGame {
    /// 本帧右键且手持区域建造器时处理掉这次使用；返回是否已处理。
    pub(crate) fn use_area_builder(
        &mut self,
        input: &FrameInput,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let Some(s) = survival.filter(|_| input.use_pressed) else {
            return false;
        };
        let Some(tier) = s
            .inv
            .held()
            .and_then(|h| builder_tier(&s.items.get(h.item).key))
        else {
            return false;
        };
        let sneak = input.movement.sneak;
        if self.remote_edits.is_some() {
            let corners = self
                .selected()
                .map(|(a, b)| [[a.x, a.y, a.z], [b.x, b.y, b.z]]);
            self.push_remote_use(crate::remote::RemoteCmd::Area(corners, sneak));
        } else {
            notes.push(self.area_use(tier, sneak, s));
        }
        true
    }

    fn area_use(&mut self, tier: u8, sneak: bool, s: &mut Survival<'_>) -> String {
        let off = s.inv.off_held().map(|o| o.item);
        let job = match (off, sneak) {
            (Some(item), false) => Some(AreaJob::Fill(item)),
            (Some(item), true) => Some(AreaJob::Replace(item)),
            (None, false) => Some(AreaJob::Clear),
            (None, true) => None,
        };
        let free = s.mode != Mode::Survival;
        let mut tool = std::mem::take(&mut self.dim.area);
        let text = match job {
            None => {
                let mut world = Reach {
                    game: self,
                    survival_items: s.items,
                };
                match tool.undo(free, &mut world, s.inv, s.items) {
                    Ok(n) => say("play.area.undone", &[("count", &n.to_string())]),
                    Err(why) => why,
                }
            }
            Some(job) => self.area_job(&mut tool, tier, job, free, s),
        };
        self.dim.area = tool;
        text
    }

    fn area_job(
        &mut self,
        tool: &mut AreaTool,
        tier: u8,
        job: AreaJob,
        free: bool,
        s: &mut Survival<'_>,
    ) -> String {
        let Some((a, b)) = self.selected() else {
            return say("play.build.need_corners", &[]);
        };
        let corners = [[a.x, a.y, a.z], [b.x, b.y, b.z]];
        if let AreaJob::Fill(item) | AreaJob::Replace(item) = job {
            let body = self.player.body.aabb(&self.player.cfg);
            // 火把之类不挡身体，框里有人也能铺。
            let solid = self.bindings.block_of(item);
            let inside = corners_cells(corners)
                .any(|[x, y, z]| body.overlaps_cell(glam::IVec3::new(x, y, z)));
            if inside && solid.is_none_or(|b| self.registry.is_solid(b)) {
                return say("play.area.inside", &[]);
            }
            #[cfg(feature = "factory")]
            if let Some(block) = self.bindings.block_of(item).filter(|_| !free) {
                if let Some(why) = self.place_blocked(block) {
                    return why.to_owned();
                }
            }
            #[cfg(not(feature = "factory"))]
            let _ = item;
        }
        let now = self.clock_ms();
        let mut world = Reach {
            game: self,
            survival_items: s.items,
        };
        let report = tool.run(tier, job, corners, now, free, &mut world, s.inv, s.items);
        match report {
            Err(e) => refusal(e),
            Ok(r) => {
                let changed = r.changed.to_string();
                let args = [("count", changed.as_str())];
                match r.stop {
                    None => say("play.area.done", &args),
                    Some(AreaStop::Stock { .. }) => say("play.area.stop_stock", &args),
                    Some(AreaStop::Space { .. }) => say("play.area.stop_space", &args),
                    Some(AreaStop::Energy) => say("play.area.stop_energy", &args),
                }
            }
        }
    }
}

/// 两角之间的格；超过任何型号边长的选区不展开。
fn corners_cells([a, b]: [[i32; 3]; 2]) -> impl Iterator<Item = [i32; 3]> {
    let span = move |i: usize| {
        let (lo, hi) = (a[i].min(b[i]), a[i].max(b[i]));
        lo..=hi.min(lo.saturating_add(64))
    };
    span(0).flat_map(move |x| span(1).flat_map(move |y| span(2).map(move |z| [x, y, z])))
}
