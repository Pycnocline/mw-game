//! 区域封存盘在世界里的用法：手持盘右键区域封存口，空盘封存、满盘放回。
//!
//! 区域是封存口正上方的立方体，水平居中、底面紧贴封存口上沿，边长由盘的级别定。
//! 封存的内容放在物品附加数据的 [`REGION_ENTRY`] 键下，整体成败，见 `mw-vault-site::spatial`。

use crate::survival::Survival;
use mw_items::ItemStack;
use mw_machine::machine_block_names;
use mw_vault_site::{edge_of, Capsule, SpatialError};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 封存内容在物品附加数据里的键名。
pub const REGION_ENTRY: &str = "vault.region";

const PORT: &str = "base:vault_spatial_io";

/// 区域封存盘的级别，从物品标识读出。
fn tier_of(key: &str) -> Option<u8> {
    key.strip_prefix("vault_disk_region_")?.parse().ok()
}

/// 带自己状态的方块不能封存：机器、库网设备、箱子。库网矿石是普通方块，可以。
fn stateful(name: &str) -> bool {
    name.starts_with("base:chest")
        || (name.starts_with("base:vault_") && !name.starts_with("base:vault_ore"))
        || machine_block_names().any(|n| n == name)
}

fn explain(e: &SpatialError, placing: bool) -> String {
    let at = |p: BlockPos| format!("({}, {}, {})", p.x, p.y, p.z);
    match e {
        SpatialError::NoSuchTier => "这张盘的级别不能封存区域".into(),
        SpatialError::NotLoaded(p) => format!("{} 处还没加载，站近一点再试", at(*p)),
        SpatialError::Empty => "区域里没有方块，没有可封存的内容".into(),
        SpatialError::Forbidden(p) => {
            format!(
                "{} 处的方块不能封存（机器、设备、箱子、流体和基岩都不行）",
                at(*p)
            )
        }
        SpatialError::Occupied(p) => {
            let what = if placing { "放回" } else { "封存" };
            format!("{what}失败：{} 处已被占用", at(*p))
        }
    }
}

/// 手持区域封存盘右键 `port`。返回要给玩家的提示，不相干时返回 `None`。
pub(crate) fn region_use(
    world: &mut World,
    reg: &dyn BlockRegistry,
    s: &mut Survival<'_>,
    port: BlockPos,
) -> Option<String> {
    let id = world.block(port)?;
    if reg.def(id)?.name != PORT {
        return None;
    }
    let held = s.inv.held()?;
    let tier = tier_of(&s.items.get(held.item).key)?;
    let edge = edge_of(tier)? as i32;
    let origin = port.offset([-(edge / 2), 1, -(edge / 2)]);
    let replace = |s: &mut Survival<'_>, stack: ItemStack| {
        let at = s.inv.selected;
        s.inv.inv.set(at, Some(stack));
    };
    let Some(bytes) = s.items.entry(held, REGION_ENTRY) else {
        let forbid = |b| reg.def(b).is_none_or(|d| stateful(&d.name));
        return Some(match Capsule::seal(world, reg, origin, tier, &forbid) {
            Ok(c) => {
                let n = c.blocks();
                replace(
                    s,
                    s.items.with_entry(held, REGION_ENTRY, Some(c.to_bytes())),
                );
                format!("已封存 {n} 个方块")
            }
            Err(e) => explain(&e, false),
        });
    };
    let capsule = match Capsule::from_bytes(&bytes) {
        Ok(c) => c,
        Err(e) => return Some(format!("盘里的封存内容读不出：{e}")),
    };
    Some(match capsule.unseal(world, reg, origin) {
        Ok(skipped) => {
            replace(s, s.items.with_entry(held, REGION_ENTRY, None));
            match skipped {
                0 => format!("已放回 {} 个方块", capsule.blocks()),
                n => format!("已放回，其中 {n} 个方块当前不存在，已丢弃"),
            }
        }
        Err(e) => explain(&e, true),
    })
}
