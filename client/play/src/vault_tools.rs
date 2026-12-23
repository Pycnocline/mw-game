//! 库网工具在世界里的用法：线路扳手、染色器、网络检测仪、矿脉罗盘、晶体切割刀。
//!
//! 都是手持工具右键方块触发，返回要给玩家的提示。记忆卡、熵变臂、压缩炮和充能手杖
//! 的行为还没做。

use crate::production::Frame;
use crate::survival::{Mode, Survival};
use mw_vault::channels::Verdict;
use mw_vault_host::tools;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Face, Registry, World, AIR};

/// 矿脉罗盘的搜索半径。
/// 点中处相对方块中心偏得最多的方向。点在连接臂的侧面时也能认出是哪一臂。
fn side_of(d: glam::Vec3) -> Face {
    let a = d.abs();
    if a.x >= a.y && a.x >= a.z {
        if d.x >= 0.0 {
            Face::PosX
        } else {
            Face::NegX
        }
    } else if a.y >= a.z {
        if d.y >= 0.0 {
            Face::PosY
        } else {
            Face::NegY
        }
    } else if d.z >= 0.0 {
        Face::PosZ
    } else {
        Face::NegZ
    }
}

fn verdict_text(v: &Verdict) -> String {
    match v {
        Verdict::Online { hops } => {
            let count = hops.to_string();
            crate::i18n::tr_args("play.vault.probe.online", &[("count", &count)])
        }
        Verdict::NoChannel => crate::i18n::tr("play.vault.probe.no_channel"),
        Verdict::NeedsController => crate::i18n::tr("play.vault.probe.needs_ctrl"),
        Verdict::Unreachable => crate::i18n::tr("play.vault.probe.unreachable"),
    }
}

impl Frame<'_> {
    /// 手持库网工具右键 `at`。不相干时返回 `None`。
    pub(crate) fn tool_round(
        &mut self,
        vault: &mut crate::VaultNet,
        s: &mut Survival<'_>,
        at: BlockPos,
    ) -> Option<String> {
        let key = s.items.get(s.inv.held()?.item).key.clone();
        match key.as_str() {
            tools::PROBE => Some(Self::probe(vault, at)),
            tools::WRENCH => self.toggle_face(vault, at).or_else(|| self.wrench(s, at)),
            tools::CUTTER => self.cut(at),
            tools::PAINTER => self.paint(at),
            tools::ORE_COMPASS => Some(self.compass()),
            _ => None,
        }
    }

    fn name_at(&self, p: BlockPos) -> Option<String> {
        let id = self.streamer.world().block(p)?;
        Some(self.registry.def(id)?.name.clone())
    }

    fn probe(vault: &crate::VaultNet, at: BlockPos) -> String {
        if vault.site().role_at(at).is_none() {
            return crate::i18n::tr("play.vault.probe.not_vault");
        }
        let mut lines: Vec<String> = vault.verdict(at).iter().map(verdict_text).collect();
        if let Some(usage) = vault.site().usage_at(at) {
            let (used, total) = (usage.used.to_string(), usage.total.to_string());
            lines.push(crate::i18n::tr_args(
                "play.vault.probe.usage",
                &[("used", &used), ("total", &total)],
            ));
            lines.extend(Self::offline_list(vault, &usage.offline));
        }
        lines.join(" · ")
    }

    /// 没接上通道的设备位置，最多列出几台，其余只给数量。
    fn offline_list(vault: &crate::VaultNet, offline: &[u32]) -> Option<String> {
        const SHOWN: usize = 4;
        if offline.is_empty() {
            return None;
        }
        let places: Vec<String> = offline
            .iter()
            .take(SHOWN)
            .filter_map(|&id| vault.site().device_pos(id))
            .map(|p| format!("({}, {}, {})", p.x, p.y, p.z))
            .collect();
        let count = offline.len().to_string();
        Some(crate::i18n::tr_args(
            "play.vault.probe.offline",
            &[("count", &count), ("places", &places.join(" "))],
        ))
    }

    /// 扳手右键线缆：断开或接回点到的那一面。潜行时不处理，照常拆下。
    fn toggle_face(&mut self, vault: &mut crate::VaultNet, at: BlockPos) -> Option<String> {
        if self.player.body.crouching {
            return None;
        }
        let hit = self.target?;
        let point = self.eye + self.player.look.direction() * hit.distance;
        let centre = glam::Vec3::new(at.x as f32, at.y as f32, at.z as f32) + 0.5;
        let cut = vault.toggle_cut(at, side_of(point - centre))?;
        vault.sync_cuts(self.streamer.world_mut());
        self.streamer.mark_interactive(at);
        let key = if cut {
            "play.vault.wrench.cut"
        } else {
            "play.vault.wrench.joined"
        };
        Some(crate::i18n::tr(key))
    }

    /// 拆下库网方块收进背包。背包放不下就不拆。
    fn wrench(&mut self, s: &mut Survival<'_>, at: BlockPos) -> Option<String> {
        let name = self.name_at(at)?;
        if !tools::wrench_removes(&name) {
            return None;
        }
        let id = self.streamer.world().block(at)?;
        let item = self.bindings.item_of(id)?;
        let stack = mw_items::ItemStack::new(item, 1);
        if s.mode == Mode::Survival && !s.inv.can_take(s.items, stack) {
            return Some(crate::i18n::tr("play.inv.full"));
        }
        self.streamer
            .world_mut()
            .set_block_with(at, AIR, self.registry);
        self.streamer.mark_interactive(at);
        if s.mode == Mode::Survival {
            s.inv.give(s.items, stack);
        }
        Some(crate::i18n::tr("play.vault.wrench.removed"))
    }

    fn cut(&mut self, at: BlockPos) -> Option<String> {
        let name = self.name_at(at)?;
        let next = self.registry.lookup(tools::recut(&name)?)?;
        self.streamer
            .world_mut()
            .set_block_with(at, next, self.registry);
        self.streamer.mark_interactive(at);
        Some(crate::i18n::tr("play.vault.cutter.done"))
    }

    /// 染色器右键线缆：换成下一种颜色，最后一种之后回到没染色。
    fn paint(&mut self, at: BlockPos) -> Option<String> {
        let name = self.name_at(at)?;
        let (block, shade) = tools::repaint(&name)?;
        let block = self.registry.lookup(&block)?;
        self.streamer
            .world_mut()
            .set_block_with(at, block, self.registry);
        self.streamer.mark_interactive(at);
        Some(crate::i18n::tr(&format!("play.vault.paint.{shade}")))
    }

    /// 在玩家周围找最近的共鸣矿，只看已加载的区块。
    fn compass(&self) -> String {
        ore_compass(self.registry, self.streamer.world(), self.player.body.pos)
    }
}

impl crate::game::VoxelGame {
    /// 联机：扳手不潜行右键线缆，把点到的那一面发给服务端开关。返回右键是否已有去处。
    pub(crate) fn pick_remote_cut(
        &mut self,
        target: Option<mw_player::Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        let wrench = held.is_some_and(|i| i.key == tools::WRENCH);
        let Some(hit) = target.filter(|_| wrench && !self.player.body.crouching) else {
            return false;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let name = self.block(at).and_then(|id| self.registry.def(id));
        if name.and_then(|d| tools::repaint(&d.name)).is_none() {
            return false;
        }
        let body = &self.player.body;
        let eye = body.pos + glam::DVec3::Y * f64::from(body.eye_height);
        let look = self.player.look.direction() * hit.distance;
        let centre = hit.cell.as_dvec3() + 0.5;
        let face = side_of((eye - centre).as_vec3() + look);
        let face = Face::ALL.iter().position(|&f| f == face).unwrap_or(0) as u8;
        let pos = hit.cell.to_array();
        self.push_remote_use(crate::remote::RemoteCmd::CutFace { pos, face });
        true
    }
}

/// 罗盘的读数。联机也在本机读，看的是已经收到的区块。
pub(crate) fn ore_compass(registry: &Registry, world: &World, feet: glam::DVec3) -> String {
    let f = feet.floor().as_ivec3();
    let ores: Vec<_> = tools::ORES
        .iter()
        .filter_map(|n| registry.lookup(n))
        .collect();
    let found = tools::nearest_ore(BlockPos::new(f.x, f.y, f.z), |p| {
        world.block(p).is_some_and(|b| ores.contains(&b))
    });
    match found {
        Some(o) => {
            let (dx, dy, dz) = (
                format!("{:+}", o[0]),
                format!("{:+}", o[1]),
                format!("{:+}", o[2]),
            );
            let dist = f64::from(o.iter().map(|v| v * v).sum::<i32>()).sqrt();
            crate::i18n::tr_args(
                "play.vault.compass.found",
                &[
                    ("dx", &dx),
                    ("dy", &dy),
                    ("dz", &dz),
                    ("dist", &dist.round().to_string()),
                ],
            )
        }
        None => {
            let radius = tools::ORE_COMPASS_RADIUS.to_string();
            crate::i18n::tr_args("play.vault.compass.none", &[("radius", &radius)])
        }
    }
}
