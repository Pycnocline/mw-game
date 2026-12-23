//! 宿主要跟踪的多方块蓝图清单。

use mw_mod_endgame_site::{BulkFurnaceSite, CatalystSite, ResolverSite, VaultSite};
use mw_mod_powerplant::PowerPlantSite;
use mw_mod_storage::StorageSite;
use mw_mod_structure::kiln_blueprint_json;
use mw_world::Registry;

/// 宿主要跟踪的全部多方块蓝图：窑体、冶炼、大型发电设备与阵列存储，方块表缺方块的不装。
///
/// 服务端、单机与联机客户端（只用它认出成形结构来画整体模型）共用这一份。
pub fn structure_blueprints(registry: &Registry) -> Vec<String> {
    let mut out = vec![kiln_blueprint_json()];
    // 冶炼结构蓝图（暂定布局）：方块表缺少它用到的方块时不装，旧宿主照常运行。
    out.extend(mw_mod_structure::smelter_blueprint(registry));
    // 大型发电设备蓝图（暂定布局）：同样只装方块表里齐全的。
    out.extend(PowerPlantSite::blueprints(registry));
    out.extend(StorageSite::blueprint(registry));
    out.extend(VaultSite::blueprint(registry));
    out.extend(ResolverSite::blueprints(registry));
    out.extend(CatalystSite::blueprints(registry));
    out.extend(BulkFurnaceSite::blueprint(registry));
    out
}
