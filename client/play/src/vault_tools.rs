//! 库网工具在世界里的用法：线路扳手、网络检测仪、矿脉罗盘、晶体切割刀。
//!
//! 都是手持工具右键方块触发，返回要给玩家的提示。染色器、记忆卡、熵变臂、压缩炮和充能手杖
//! 的行为还没做。

use crate::production::Frame;
use crate::survival::{Mode, Survival};
use mw_vault::channels::Verdict;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

/// 矿脉罗盘的搜索半径。
const COMPASS_RADIUS: i32 = 24;

/// 晶体切割刀的循环顺序。
const CRYSTALS: [&str; 3] = [
    "base:vault_crystal_block",
    "base:vault_crystal_ribbed",
    "base:vault_crystal_chiseled",
];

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
        vault: &crate::VaultNet,
        s: &mut Survival<'_>,
        at: BlockPos,
    ) -> Option<String> {
        let key = s.items.get(s.inv.held()?.item).key.clone();
        match key.as_str() {
            "vault_tool_probe" => Some(Self::probe(vault, at)),
            "vault_tool_wrench" => self.wrench(s, at),
            "vault_tool_cutter" => self.cut(at),
            "vault_tool_compass" => Some(self.compass()),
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

    /// 拆下库网方块收进背包。背包放不下就不拆。
    fn wrench(&mut self, s: &mut Survival<'_>, at: BlockPos) -> Option<String> {
        let name = self.name_at(at)?;
        if !name.starts_with("base:vault_") || name.starts_with("base:vault_ore") {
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
        let i = CRYSTALS.iter().position(|&n| n == name)?;
        let next = self.registry.lookup(CRYSTALS[(i + 1) % CRYSTALS.len()])?;
        self.streamer
            .world_mut()
            .set_block_with(at, next, self.registry);
        self.streamer.mark_interactive(at);
        Some(crate::i18n::tr("play.vault.cutter.done"))
    }

    /// 在玩家周围找最近的共鸣矿，只看已加载的区块。
    fn compass(&self) -> String {
        let f = self.player.body.pos;
        let c = BlockPos::new(f.x.floor() as i32, f.y.floor() as i32, f.z.floor() as i32);
        let ores: Vec<_> = ["base:vault_ore_resonite", "base:vault_ore_resonite_charged"]
            .iter()
            .filter_map(|n| self.registry.lookup(n))
            .collect();
        let world = self.streamer.world();
        let mut best: Option<(i32, [i32; 3])> = None;
        let r = COMPASS_RADIUS;
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    let d = dx * dx + dy * dy + dz * dz;
                    if best.is_some_and(|(b, _)| b <= d) {
                        continue;
                    }
                    if world
                        .block(c.offset([dx, dy, dz]))
                        .is_some_and(|b| ores.contains(&b))
                    {
                        best = Some((d, [dx, dy, dz]));
                    }
                }
            }
        }
        match best {
            Some((d, o)) => {
                let (dx, dy, dz) = (
                    format!("{:+}", o[0]),
                    format!("{:+}", o[1]),
                    format!("{:+}", o[2]),
                );
                let dist = f64::from(d).sqrt().round().to_string();
                crate::i18n::tr_args(
                    "play.vault.compass.found",
                    &[("dx", &dx), ("dy", &dy), ("dz", &dz), ("dist", &dist)],
                )
            }
            None => {
                let radius = COMPASS_RADIUS.to_string();
                crate::i18n::tr_args("play.vault.compass.none", &[("radius", &radius)])
            }
        }
    }
}
