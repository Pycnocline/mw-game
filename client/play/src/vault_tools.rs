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
        Verdict::Online { path } => format!("在线，经过 {} 段线缆或控制核", path.len()),
        Verdict::LineFull { cell } => format!(
            "离线：线缆 ({}, {}, {}) 的通道已占满",
            cell[0], cell[1], cell[2]
        ),
        Verdict::NoChannel => "离线：控制核的通道总额用完".into(),
        Verdict::NeedsController => "离线：小网设备超过 6 台，需要控制核".into(),
        Verdict::Unreachable => "离线：没有挨着任何线缆或控制核".into(),
        Verdict::Conflict => "离线：网络里有两个互不相连的控制核结构".into(),
        Verdict::TooManyCores => "离线：控制核超过 4 块".into(),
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
        let Some(role) = vault.site().role_at(at) else {
            return "这里不是库网的线缆、控制核或设备".into();
        };
        match vault.verdict(at) {
            Some(v) => verdict_text(&v),
            None => format!("{role:?}：线缆或控制核，本身不占通道"),
        }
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
            return Some("背包已满".into());
        }
        self.streamer
            .world_mut()
            .set_block_with(at, AIR, self.registry);
        self.streamer.mark_interactive(at);
        if s.mode == Mode::Survival {
            s.inv.give(s.items, stack);
        }
        Some("已拆下".into())
    }

    fn cut(&mut self, at: BlockPos) -> Option<String> {
        let name = self.name_at(at)?;
        let i = CRYSTALS.iter().position(|&n| n == name)?;
        let next = self.registry.lookup(CRYSTALS[(i + 1) % CRYSTALS.len()])?;
        self.streamer
            .world_mut()
            .set_block_with(at, next, self.registry);
        self.streamer.mark_interactive(at);
        Some("已切割".into())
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
            Some((d, o)) => format!(
                "最近的共鸣矿：x{:+} y{:+} z{:+}，约 {} 格",
                o[0],
                o[1],
                o[2],
                f64::from(d).sqrt().round()
            ),
            None => format!("半径 {COMPASS_RADIUS} 格内没有共鸣矿（只查已加载的区域）"),
        }
    }
}
