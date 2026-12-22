//! 只用于 v1/v2 数字槽。冻结旧登记结果，增删当前物品不会改变旧编号的含义。
//! catalog.txt 前 356 项来自旧版默认表加门、床，按分段插入后的次序分组；末尾是三个可选包。
use mw_items::{ItemId, ItemRegistry};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;

const TABLE: &str = include_str!("container_legacy/catalog.txt");
const PREFIX: usize = 12;
const PACKS: [&str; 5] = ["factory", "vault", "farm", "husbandry", "combat"];

fn table(mask: usize, door: bool) -> Vec<&'static str> {
    TABLE
        .lines()
        .flat_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let pack = fields.next().unwrap();
            let enabled = pack == "base"
                || PACKS
                    .iter()
                    .position(|&s| s == pack)
                    .is_some_and(|i| mask & (1 << i) != 0);
            fields.filter(move |key| enabled && (door || !matches!(*key, "wooden_door" | "bed")))
        })
        .collect()
}

pub(crate) struct Legacy<'a> {
    meta: &'a WorldMeta,
    candidates: Vec<Vec<&'static str>>,
}

impl<'a> Legacy<'a> {
    pub fn new(meta: &'a WorldMeta) -> Self {
        Self {
            meta,
            candidates: Vec::new(),
        }
    }

    fn prepare(&mut self) -> Result<(), String> {
        let record = self
            .meta
            .records
            .get(RECORD_KEY)
            .ok_or("缺少 profile，请核对原玩法包组合并恢复配置后重试")?;
        let profile = WorldProfile::decode(record)?;
        let mut mask = 0;
        for name in &profile.packs {
            let key = name.strip_prefix("base:pack_").unwrap_or(name);
            let i = PACKS
                .iter()
                .position(|&p| p == key)
                .ok_or_else(|| format!("未知原玩法包 {name}，请恢复原物品表"))?;
            mask |= 1 << i;
        }
        if mask & 3 == 2 {
            return Err("旧配置的库网缺少工厂包".into());
        }
        // 读取原始名称表，不用当前构建补过名称的 DirStore::meta()。
        let has = |s: &str| self.meta.names.names().iter().any(|n| n == s);
        let explicit = record
            .split_ascii_whitespace()
            .any(|s| s.starts_with("packs="));
        let ambiguous = !explicit
            || (mask == 0
                && (!has("base:chest")
                    || has("base:chest_iron")
                    || has("base:warehouse")
                    || has("base:farmland")
                    || has("base:trough")));
        let doors = has(mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED);
        for m in 0..32 {
            if m & 3 == 2 || (!ambiguous && m != mask) {
                continue;
            }
            if doors || !has("base:chest") {
                self.candidates.push(table(m, true));
            }
            if !doors {
                self.candidates.push(table(m, false));
            }
        }
        Ok(())
    }

    pub fn resolve(&mut self, id: u32, items: &ItemRegistry) -> Result<ItemId, String> {
        let idx = id as usize;
        let key = if idx < PREFIX {
            TABLE
                .lines()
                .flat_map(|l| l.split_whitespace().skip(1))
                .nth(idx)
                .unwrap()
        } else {
            if self.candidates.is_empty() {
                self.prepare()?;
            }
            let mut keys = self.candidates.iter().map(|t| t.get(idx).copied());
            let first = keys.next().flatten();
            if let Some(second) = keys.find(|&k| k != first) {
                return Err(format!(
                    "原表不唯一（{first:?} / {second:?}），请核对原玩法包组合与表版本后重试"
                ));
            }
            first.ok_or("编号超出原物品表")?
        };
        items.id(key).ok_or_else(|| format!("当前表缺少物品 {key}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(
        feature = "factory",
        feature = "vault",
        feature = "farm",
        feature = "husbandry",
        feature = "combat"
    ))]
    #[test]
    fn frozen_order_matches_all_24_builtin_combinations() {
        for mask in 0..32 {
            if mask & 3 == 2 {
                continue;
            }
            let mut packs = Vec::new();
            let ids = crate::pack::PackConfig::from_flags(
                mask & 1 != 0,
                mask & 2 != 0,
                mask & 4 != 0,
                mask & 8 != 0,
                mask & 16 != 0,
            )
            .enabled_ids();
            crate::packs::append_builtin_packs(&mut packs, &ids);
            let (items, _) =
                crate::registry_setup::build_catalog(mask & 1 != 0, mask & 2 != 0, &packs).unwrap();
            // 储块加在沙盒目录末尾（正式版前不保编号兼容），比对旧顺序时先剔除。
            const STORAGE: [&str; 3] = ["copper_block", "iron_block", "coal_block"];
            // 后加的食物同样在旧表之外。
            const FOODS: [&str; 3] = ["bread", "raw_meat", "cooked_egg"];
            // 炸药也是。
            const CHARGE: &str = "charge";
            // 底座的斧、铲、木船和篝火同样在旧表之外。
            const TOOLS: &str = "wooden_axe wooden_shovel copper_axe copper_shovel \
                iron_axe iron_shovel boat campfire shears village_invite";
            // 库网五至七级组件与盘、巨库方块（共 15 项）是冻结之后新增的。
            let is_high_tier_vault = |k: &str| {
                k.starts_with("vault_bulk_")
                    || (k.starts_with("vault_disk_") || k.starts_with("vault_part_"))
                        && ["_5", "_6", "_7"].iter().any(|t| k.ends_with(t))
            };
            // 砂床和它铸出的东西也是冻结之后新增的。
            const CASTING: &str = "casting_bed bronze_pick bronze_axe bronze_shovel bronze_bell";
            // 信号电路的物品也是冻结之后新增的。
            const SIGNAL: &str = "signal_wire signal_wire_blue signal_wire_green \
                signal_wire_yellow lever button pressure_plate_wood signal_lamp signal_inverter \
                signal_delay signal_gate signal_compare signal_latch";
            // 钓鱼三件同样在旧表之外。
            const FISHING: [&str; 3] = ["fishing_rod", "raw_fish", "cooked_fish"];
            // 生态方块同样是冻结之后新增的。
            const BIOME: &str = "biome_surface_lavender biome_surface_blossom \
                biome_surface_redwood biome_surface_rain biome_surface_grove \
                biome_surface_birch biome_surface_golden log_redwood leaves_redwood \
                leaves_violet leaves_golden leaves_rain lavender bloom_red bloom_pink leaf_vine sea_grass";
            // 底座建筑方块：35 个物品，都不在旧表里。
            const BUILDING: &str = "plank_slab plank_stairs cobble_slab cobble_stairs \
                stone_slab stone_stairs fence_wood fence_gate_wood ladder_wood stool lantern \
                dye_white dye_black dye_red dye_orange dye_yellow dye_green dye_blue dye_violet \
                cloth_white cloth_black cloth_red cloth_orange cloth_yellow cloth_green \
                cloth_blue cloth_purple carpet_white carpet_black carpet_red carpet_orange \
                carpet_yellow carpet_green carpet_blue carpet_purple";
            let added = |k: &str| {
                STORAGE.contains(&k)
                    || BUILDING.split_whitespace().any(|b| b == k)
                    || FOODS.contains(&k)
                    || k == CHARGE
                    || FISHING.contains(&k)
                    || BIOME.split_whitespace().any(|b| b == k)
                    || TOOLS.split_whitespace().any(|t| t == k)
                    || is_high_tier_vault(k)
                    || k == "hopper"
                    || CASTING.split_whitespace().any(|t| t == k)
                    || SIGNAL.split_whitespace().any(|t| t == k)
                    || "compost sapling_oak sapling_birch sapling_pine sapling_steam"
                        .split_whitespace()
                        .any(|t| t == k)
            };
            let all: Vec<_> = items.ids().map(|id| items.get(id).key.as_str()).collect();
            let keys: Vec<_> = all.iter().copied().filter(|k| !added(k)).collect();
            // 农耕包另有面包、堆肥和四种树苗。
            let foods = 6 * usize::from(mask & 4 != 0) + 2 * usize::from(mask & 8 != 0);
            assert_eq!(
                all.len() - keys.len(),
                STORAGE.len()
                    + 1 // 炸药
                    + 17
                    + 10
                    + 1
                    + FISHING.len()
                    + 13
                    + 35
                    + 5
                    + 15 * usize::from(mask & 2 != 0)
                    + foods,
                "组合 {mask}"
            );
            // 冻结的旧顺序是前缀；工厂开启时其后追加 507+13 个工业分片物品（含洁净车间，减去 10 个与旧表重复而改作别名的）、225+6 个机器壳放置物品、
            // 47 个物流方块放置物品和 2 个热锭物品；机器壳里最后一个是手摇发电机。
            // 后期（-later）分组再追加：56 个分片物品、145 个机器壳放置物品、44 个物流占位方块放置物品（推导见 mw-content 的 legacy_catalog 测试）；世界类后期分组再加 45 个分片物品。
            // 工具类后期分组（31 个）再追加：107 + 46 个分片物品、49 + 91 个占位方块放置物品；战斗包（mask 第 16 位）先装入骨头，同名分片物品不再追加，少 1。
            // 生物类后期分组再追加 223 个分片物品（各组 item 条目合计），其占位方块的放置物品计入下面的 54。
            // 生物类首期 14 个分组再追加 189 个分片物品（194 减去归属玩法包的 5 个），其 91 个占位方块的放置物品计入物流项（推导见 mw-content 的 legacy_catalog 测试）。
            // 终局与魔法分组再追加：item 条目 98 + 180，block 条目的放置物品 149 + 126（魔法 block 129 减去玩法模块声明的 3 个）（推导见 mw-content 的 legacy_catalog 测试）。
            const EXTRA: usize = (98 + 180) + (149 + 126) + 2; // 末尾 2 是控制器与控制线缆
            let frozen = table(mask, true);
            let extra = if mask & 1 != 0 {
                (507 + 13 + 56 + 45 + 107 + 46 + 223 + 189 - 10)
                    + (225 + 6 + 1 + 145)
                    // 减 3：拉杆、按钮、木压力板已由底座登记，算在上面的 13 件里。
                    + (51 + 44 + 49 + 91 + 54 + 91 - 3)
                    + 2
                    // 混合粉物品：玻璃配料、硅还原混料、硫煤混粉。
                    + 3
                    // 指挥台与工程仓的放置物品（方块状态包）。
                    + 2
                    // 监控探头的放置物品（方块状态包，工厂开关带它）。
                    + 1
                    // 通用机柜与 22 种插槽部件（同在方块状态包）。
                    + 23
                    // 空电池一至三级（充电垫配方的输入）。
                    + 3
                    // 机房产出的算力单元。
                    + 1
                    // 玄武岩粉（终局配方登记的新物品）。
                    + 1
                    // 三档批量钻机；三档并行熔炉与机壳；大堆芯的控制器与格架、整机汽轮机组的控制器；终局提量中间件三个。
                    + 3 + 4 + 3 + 3
                    + EXTRA
                    // 晶圆厂房：厂房方块 22 个，去掉旧洁净舱控制器 4 个与洁净室蓝图 1 个。
                    + 22
                    - 4
                    - 1
                    // 同频箱物品在原有各包之后单独追加，不挪动旧编号。
                    + 1
                    - usize::from(mask & 16 != 0)
                    // 分片里与底座建筑方块同名的 17 个物品改由底座登记，不再追加。
                    - 17
            } else {
                0
            };
            assert_eq!(keys.len(), frozen.len() + extra, "组合 {mask}");
            if mask & 1 != 0 {
                assert_eq!(keys.last().copied(), Some("freq_chest"), "组合 {mask}");
            }
            assert_eq!(frozen, keys[..frozen.len()], "组合 {mask}");
        }
    }

    #[test]
    fn both_historical_tables_have_the_same_prefix() {
        for mask in 0..32 {
            if mask & 3 != 2 {
                assert_eq!(&table(mask, false)[..PREFIX], &table(0, true)[..PREFIX]);
            }
        }
        assert_eq!(table(0, true)[12], "glass");
        assert_eq!(table(3, true)[12], "wire");
        assert_eq!(table(3, true)[175], "wooden_door");
        assert_eq!(table(3, false)[175], "cable_t0");
    }

    #[cfg(feature = "vault")]
    #[test]
    fn use_original_catalog_and_reject_unresolved_empty_record() {
        let (items, _) = crate::default_items().unwrap();
        let mut meta = WorldMeta::default();
        meta.records
            .insert(RECORD_KEY.into(), "base:stable packs=factory,vault".into());
        meta.names =
            mw_world::NameTable::from_names(vec!["base:chest".into(), "base:chest_iron".into()]);
        let mut old = Legacy::new(&meta);
        assert_eq!(old.resolve(12, &items).unwrap(), items.id("wire").unwrap());
        assert_eq!(old.resolve(175, &items).unwrap().0, 263 + 1 + 1); // 炸药与村民邀请函
        meta.names = mw_world::NameTable::from_names(vec![
            "base:chest_iron".into(),
            mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED.into(),
        ]);
        assert_eq!(
            Legacy::new(&meta).resolve(175, &items).unwrap(),
            items.id("wooden_door").unwrap()
        );
        meta.records
            .insert(RECORD_KEY.into(), WorldProfile::stable().encode());
        assert!(Legacy::new(&meta).resolve(12, &items).is_err());
    }
}
