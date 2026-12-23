//! 干式贮存场（暂定布局）：露天的一块台子，上面立着四排储运桶，桶之间留一格走道。
//!
//! 控制器在台子前沿正中，`y` 相对控制器：
//! - 台面：9×9 一整片外壳，`y = −1`；
//! - 储运桶：`y` 从 0 到 2，四排四列共 16 根柱子，48 格；一根柱子对应四件组件；
//! - 台面上的口（壳格兼作口位）：左前角物料入口，右前角出料口，后沿两个能量口。

use super::parts;
use super::plan::{tiers, Plan};
use super::{ENERGY_PORT_PREFIX, ITEM_IN_BLOCK, ITEM_OUT_BLOCK, SHELL_PREFIX};

/// 蓝图编号。
pub const DRY_STORE_ID: &str = "base:dry_store";
/// 储运桶方块。
pub const CASK_BLOCK: &str = "base:spent_rod_cask";
const CONTROLLER: &str = "base:dry_store_controller_t6";

/// 台面左右各离中线几格。
const HALF_X: i32 = 4;
/// 台面后沿在控制器后面几格。
const BACK_Z: i32 = 8;
/// 储运桶的层。
const CASK_Y: [i32; 3] = [0, 1, 2];
/// 储运桶的列与排。
const CASK_X: [i32; 4] = [-3, -1, 1, 3];
const CASK_Z: [i32; 4] = [1, 3, 5, 7];

pub(super) fn block_names() -> Vec<String> {
    let mut out: Vec<String> = [CONTROLLER, CASK_BLOCK, ITEM_IN_BLOCK, ITEM_OUT_BLOCK]
        .map(str::to_owned)
        .into();
    out.extend(tiers(SHELL_PREFIX));
    out.extend(parts::blocks_of(DRY_STORE_ID));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 干式贮存场蓝图 JSON。
pub fn dry_store_blueprint_json() -> String {
    let shell = tiers(SHELL_PREFIX);
    let mut plan = Plan::new(DRY_STORE_ID, &[CONTROLLER.to_owned()]);
    let cooled = [ITEM_IN_BLOCK.to_owned()];
    let aged = [ITEM_OUT_BLOCK.to_owned()];
    plan.port([-HALF_X, 0, 0], &cooled, &shell, "item_in", false);
    plan.port([HALF_X, 0, 0], &aged, &shell, "item_out", false);
    for x in [-2, 2] {
        let power = tiers(ENERGY_PORT_PREFIX);
        plan.port([x, 0, BACK_Z], &power, &shell, "power", false);
    }
    parts::place(&mut plan, DRY_STORE_ID, &shell);
    for x in -HALF_X..=HALF_X {
        for z in 0..=BACK_Z {
            plan.shell([x, -1, z], &shell);
        }
    }
    let cask = [CASK_BLOCK.to_owned()];
    for x in CASK_X {
        for z in CASK_Z {
            for y in CASK_Y {
                plan.shell([x, y, z], &cask);
            }
        }
    }
    plan.json()
}
