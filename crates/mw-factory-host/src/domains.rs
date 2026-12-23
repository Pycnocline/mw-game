//! 工厂状态在存档里的域名与读回。

use mw_save::StateStore;

/// 工厂热力站点在存档里的域名。
pub const THERMAL: &str = "workshop_thermal";
/// 冶炼炉的物料状态域；旧存档没有它，按没有在制货物读入。
pub const SMELTER_IO: &str = "workshop_smelter_io";
/// 大型发电设备（焚烧炉等）的状态域；旧存档没有它，按没有设备读入。
pub const POWERPLANTS: &str = "workshop_powerplants";

/// 巨型工厂厂房域。
pub const PLANT_HALLS: &str = "workshop_plant_halls";
/// 港口的调度台、岸桥和航线域。
pub const SEAPORT: &str = "workshop_seaport";
/// 储能阵列的存量域；旧存档没有它，按没有阵列读入。
pub const STORAGE: &str = "workshop_storage";

/// 终局设备（微粒收集器）的状态域；旧存档没有它，按没有设备读入。
pub const ENDGAME_SITE: &str = "workshop_endgame_site";

/// 分层储能塔的存量域；旧存档没有它，按没有塔读入。
pub const VAULT_TOWER: &str = "workshop_vault_tower";

/// 天体解析炉的状态域；旧存档没有它，按没有炉读入。
pub const RESOLVER: &str = "workshop_resolver";

/// 批量钻机的状态域；旧存档没有它，按没有钻机读入。
pub const BULK_DRILL: &str = "workshop_bulk_drill";
/// 恒星熔炉的状态域；旧存档没有它，按没有炉读入。
pub const STAR_FORGE: &str = "workshop_star_forge";
pub const CATALYST_FORGE: &str = "workshop_catalyst_forge";
/// 并行熔炉的状态域；旧存档没有它，按没有炉读入。
pub const BULK_FURNACE: &str = "workshop_bulk_furnace";
/// 压板线的状态域；旧存档没有它，按没有线读入。
pub const PRESS_LINE: &str = "workshop_press_line";

/// 不进厂房的组件机器的状态域；旧存档没有它，按没有读入。
pub const RIGS: &str = "workshop_rigs";

/// 读回一个状态域；读不出或内容无效时报告并跳过，其余域照常。
pub(crate) fn load_domain(
    store: &mut dyn StateStore,
    key: &str,
    what: &str,
    load: impl FnOnce(&[u8]) -> Result<(), String>,
) {
    match store.read_state(key) {
        Ok(Some(bytes)) => {
            if let Err(e) = load(&bytes) {
                eprintln!("存档里的{what}读不出，已跳过：{e}");
            }
        }
        Ok(None) => {}
        Err(e) => eprintln!("存档里的{what}读取失败，已跳过：{e}"),
    }
}
