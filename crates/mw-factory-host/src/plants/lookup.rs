//! 按方块名查对照表：这种方块有没有自己的页面，哪座厂房用得上它。

use super::{shared, Plant, Step, PLANTS};
use mw_mod_plant::Module;

/// 这种方块是不是厂房里的设备、配套组件、大机器的工序段或要配套的变压器，也就是右键有没有自己的页面。`block` 带 `base:`，朝向后缀可有可无。
pub fn is_plant_piece(block: &str) -> bool {
    let name = block.strip_prefix("base:").unwrap_or(block);
    let name = name.split(':').next().unwrap_or(name);
    let device = |p: &&Plant| p.steps.iter().any(|s| s.block == name);
    PLANTS.iter().any(device)
        || shared::MODULES.iter().any(|(m, _)| *m == name)
        || crate::rigs::has_page(name)
}

/// 用得上 `name`（设备或工序段）的厂房，给出终端方块；都不带 `base:`。
pub(crate) fn halls_for(name: &str) -> impl Iterator<Item = &'static str> + '_ {
    let uses = move |s: &Step| {
        s.block == name
            || s.modules
                .iter()
                .any(|m| matches!(m, Module::Stage(n) if *n == name))
    };
    let halls = PLANTS.iter().filter(move |p| p.steps.iter().any(uses));
    halls.map(|p| p.terminal)
}
