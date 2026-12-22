//! 右键被拒时告诉玩家的原因。

use mw_mod_blocks::{refusal, InteractCtx, UseCtx};

fn ctx(has_key: bool, inside: usize, has_pickaxe: bool) -> InteractCtx {
    InteractCtx {
        open: UseCtx {
            has_key,
            signal: false,
            inside,
        },
        has_pickaxe,
    }
}

#[test]
fn only_the_blocking_condition_is_reported() {
    let bare = ctx(false, 0, false);
    assert_eq!(
        refusal("base:door_steel", bare),
        Some("需要信号或钥匙才能打开")
    );
    assert_eq!(refusal("base:door_steel", ctx(true, 0, false)), None);
    let full = ctx(false, 1, false);
    assert_eq!(
        refusal("base:door_sliding_open", full),
        Some("门洞里有东西，关不上")
    );
    assert_eq!(refusal("base:door_sliding", full), None);
    assert_eq!(
        refusal("base:vault_wall_cracked", bare),
        Some("要拿着镐才能凿开")
    );
    assert_eq!(
        refusal("base:vault_wall_cracked", ctx(false, 0, true)),
        None
    );
    assert_eq!(refusal("base:stone", bare), None);
}
