//! 准星信息：看着一个方块或掉落物时给界面的几行字。
//!
//! 只读，不推进任何结算。工厂包的机器与储罐摘要由 `look_factory` 注入，
//! 别的模块可通过 [`crate::VoxelGame::add_look_provider`] 追加行。

use crate::dropped::item_def;
use crate::game::VoxelGame;
use crate::look_extra::{module_of, LookLine, LookTarget};
use mw_player::Hit;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 要显示的几行字，第一行是标题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookInfo {
    /// 面板左边的图标：对应的物品编号，纯地形方块没有。
    pub icon: Option<u32>,
    pub lines: Vec<String>,
}

impl VoxelGame {
    /// 准星指着的方块的信息；没有目标或区块没加载返回 `None`。
    /// `expand` 为真（按住 Shift）时多给详细行。只读，不影响任何结算。
    pub fn look_info(&mut self, hit: Option<Hit>, expand: bool) -> Option<LookInfo> {
        self.look_info_held(hit, expand, None)
    }

    /// 同 [`Self::look_info`]，另给手持的挖掘工具，用来显示采集需求是否满足。
    pub fn look_info_held(
        &mut self,
        hit: Option<Hit>,
        expand: bool,
        held: Option<mw_world::MiningTool>,
    ) -> Option<LookInfo> {
        let hit = hit?;
        let pos = self.machine_home(BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z));
        let block = self.block(pos)?;
        let (title, id, item, mut rows) = self.block_rows(block, held)?;
        self.want_looked(pos, block);
        #[cfg(feature = "factory")]
        let items = &self.dim.simulation.state().base.items;
        #[cfg(feature = "factory")]
        rows.extend(self.factory_machine_lines(pos, items));
        #[cfg(feature = "factory")]
        rows.extend(self.factory_power_lines(pos));
        rows.extend(self.chest_lines(pos));
        rows.extend(self.furnace_lines(pos));
        #[cfg(feature = "factory")]
        rows.extend(self.factory_tank_lines(pos));
        #[cfg(feature = "factory")]
        rows.extend(self.factory_readout_line(pos));
        rows.extend(self.look_pack_block(pos, &id));
        rows.extend(self.look.lines(&LookTarget { pos, id: &id }));
        Some(compose(title, item, &id, rows, expand))
    }

    /// 只由方块种类决定的部分：标题、id、图标和通用行。主世界与附着空间共用。
    fn block_rows(
        &self,
        block: BlockId,
        held: Option<mw_world::MiningTool>,
    ) -> Option<(String, String, Option<u32>, Vec<LookLine>)> {
        let reg = self.registry();
        let def = reg.def(block)?;
        let flags = block_flags(
            reg.is_solid(block),
            reg.is_opaque(block),
            reg.is_usable(block),
            reg.is_liquid(block),
        );
        let item = self.bindings().item_of(block).map(|i| i.0);
        let items = &self.dim.simulation.state().base.items;
        let title = item
            .and_then(|i| item_def(items, i))
            .map_or_else(|| readable_name(&def.name), crate::i18n::item_def_name);
        let mut rows = vec![
            LookLine::detail(mining_line(def.break_ms)),
            LookLine::detail(flags),
        ];
        rows.extend(crate::look_harvest::harvest_line(def.harvest, held));
        Some((title, def.name.clone(), item, rows))
    }

    /// 不在主世界里的一个方块（载具、转动结构上的）：没有机器和容器状态可读。
    pub(crate) fn look_block(
        &self,
        block: BlockId,
        expand: bool,
        held: Option<mw_world::MiningTool>,
    ) -> Option<LookInfo> {
        let (title, id, item, rows) = self.block_rows(block, held)?;
        Some(compose(title, item, &id, rows, expand))
    }

    /// 准星指着的掉落物；射线 `eye` + `dir` 在 `reach` 格内擦过掉落物时返回。
    pub fn look_drop(
        &self,
        eye: [f32; 3],
        dir: [f32; 3],
        reach: f32,
        expand: bool,
    ) -> Option<LookInfo> {
        let d = self
            .loose_items()
            .filter_map(|d| {
                let to = [
                    d.pos[0] - eye[0],
                    d.pos[1] + 0.15 - eye[1],
                    d.pos[2] - eye[2],
                ];
                let t = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
                let off = (0..3)
                    .map(|k| (to[k] - dir[k] * t).powi(2))
                    .sum::<f32>()
                    .sqrt();
                (t > 0.0 && t <= reach && off <= 0.35).then_some((t, d))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        let def = item_def(&self.dim.simulation.state().base.items, d.item)?;
        let id = format!("base:{}", def.key);
        let count_s = d.count.to_string();
        let despawn_s = (300.0 - d.age).max(0.0).round().to_string();
        let pickup = if d.delay > 0.0 {
            let secs = format!("{:.1}", d.delay);
            crate::i18n::tr_args("play.look.drop_pickup_wait", &[("secs", &secs)])
        } else {
            crate::i18n::tr("play.look.drop_pickup_ready")
        };
        let rows = vec![
            LookLine::brief(crate::i18n::tr_args(
                "play.look.drop_count",
                &[("count", &count_s)],
            )),
            LookLine::detail(crate::i18n::tr_args(
                "play.look.drop_despawn",
                &[("secs", &despawn_s)],
            )),
            LookLine::detail(pickup),
        ];
        Some(compose(
            crate::i18n::item_def_name(def),
            Some(d.item),
            &id,
            rows,
            expand,
        ))
    }

    /// 准星指着的生物信息；射线 `eye` + `dir` 在 `reach` 格内命中生物时返回。
    pub fn look_actor(
        &self,
        eye: [f32; 3],
        dir: [f32; 3],
        reach: f32,
        expand: bool,
    ) -> Option<LookInfo> {
        let hit = self.hit_actor(eye, dir, reach)?;
        let mut rows = self.look_pack_actor(hit.id, &hit.kind_name);
        let title = self.actor_title(&hit.kind_name).unwrap_or_else(|| {
            // 战斗包第一行就是名字，提上来当标题。
            if rows.is_empty() {
                readable_name(&hit.kind_name)
            } else {
                rows.remove(0).text
            }
        });
        Some(compose(title, None, &hit.kind_name, rows, expand))
    }
}

/// 把标题、id 和各行拼成面板的行：标题，“id · 来源”，简要行，展开时再加详细行。
pub(crate) fn compose(
    title: String,
    icon: Option<u32>,
    id: &str,
    rows: Vec<LookLine>,
    expand: bool,
) -> LookInfo {
    let mut lines = vec![
        title,
        crate::i18n::tr_args("play.look.source", &[("id", id), ("module", module_of(id))]),
    ];
    lines.extend(
        rows.into_iter()
            .filter(|r| expand || !r.detail)
            .map(|r| r.text),
    );
    LookInfo { icon, lines }
}

/// 方块的物理状态，一行字。
fn block_flags(solid: bool, opaque: bool, usable: bool, liquid: bool) -> String {
    let mut parts = vec![crate::i18n::tr(if liquid {
        "play.look.flag.liquid"
    } else if solid {
        "play.look.flag.solid"
    } else {
        "play.look.flag.passable"
    })];
    if opaque {
        parts.push(crate::i18n::tr("play.look.flag.opaque"));
    }
    if usable {
        parts.push(crate::i18n::tr("play.look.flag.usable"));
    }
    let flags = parts.join(&crate::i18n::tr("play.look.flag.sep"));
    crate::i18n::tr_args("play.look.flags", &[("flags", &flags)])
}

/// 挖掘需要的时间，毫秒数换成“x.x 秒”。0 为一下就破。
pub(crate) fn mining_line(break_ms: u32) -> String {
    match break_ms {
        mw_world::UNBREAKABLE => crate::i18n::tr("play.look.break.unbreakable"),
        0 => crate::i18n::tr("play.look.break.instant"),
        ms => {
            let secs = format!("{:.1}", ms as f32 / 1000.0);
            crate::i18n::tr_args("play.look.break.time", &[("secs", &secs)])
        }
    }
}

/// 没有物品绑定的方块没有译名：由 id 生成可读名，并把缺译名的 id 记到标准错误。
pub(crate) fn readable_name(id: &str) -> String {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let first = SEEN
        .get_or_init(Mutex::default)
        .lock()
        .is_ok_and(|mut s| s.insert(id.to_string()));
    if first {
        eprintln!("缺少译名：{id}");
    }
    id.split(':').next_back().unwrap_or(id).replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_time_reads_naturally() {
        assert_eq!(mining_line(0), "瞬间破坏");
        assert_eq!(mining_line(1500), "挖掘 1.5 秒");
        assert_eq!(mining_line(mw_world::UNBREAKABLE), "无法破坏");
    }

    #[cfg(feature = "factory")]
    #[test]
    fn look_info_does_not_panic_when_machine_module_is_disabled() {
        let mut g = VoxelGame::new(7, mw_stream::StreamConfig::default()).unwrap();
        g.dim
            .simulation
            .disable(mw_mod_machine::MACHINE_ID)
            .unwrap();
        let f = g.player().body.pos.floor().as_ivec3();
        let (at, mut n) = (BlockPos::new(f.x, f.y, f.z), 0);
        while g.block(at).is_none() && n < 300 {
            n += 1;
            g.frame(&Default::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g.set_block(at, g.registry().lookup("base:stone").unwrap());
        let hit = Hit {
            cell: f,
            normal: glam::IVec3::Y,
            distance: 1.0,
        };
        let info = g.look_info(Some(hit), true).unwrap();
        assert_eq!(info.lines[1], "base:stone · 来源 base");
        // 石头要镐：空手时提示缺工具，拿着镐则满足。
        let need = g
            .registry()
            .harvest(g.registry().lookup("base:stone").unwrap());
        let need = need.expect("石头有采集门槛");
        let tool = |tier| mw_world::MiningTool {
            kind: need.kind,
            tier,
            speed_pct: 100,
        };
        let bare = g.look_info_held(Some(hit), true, None).unwrap();
        assert!(bare.lines.iter().any(|l| l.contains("当前没拿工具")));
        let armed = g
            .look_info_held(Some(hit), true, Some(tool(need.min_tier)))
            .unwrap();
        assert!(armed.lines.iter().any(|l| l.contains("采集：已满足")));
    }
}
