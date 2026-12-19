//! 拓扑测试只需不同的端点和管段编号。默认登记表另在上层做对照。

use mw_world::{BlockDef, Registry};

pub(super) fn registry() -> Registry {
    let mut reg = Registry::new();
    for name in [
        "chest",
        "press",
        "tank",
        "generator",
        "pipe_t0",
        "pipe_t1",
        "pipe_t2",
        "pipe_t3",
        "fluid_pipe_t0",
    ] {
        reg.register(BlockDef::solid(&format!("base:{name}"), 1))
            .unwrap();
    }
    reg
}
