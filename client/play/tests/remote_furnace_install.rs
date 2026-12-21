//! 联机熔炉：服务端 `furnaces` v2 内容与燃烧状态装进本机熔炉，窗口读这一份。
mod actions_kit;

use actions_kit::Rig;
use mw_mod_containers::{Burn, Chest, Containers, FURNACE_SLOTS};
use mw_play::Mode;

fn encode(rig: &Rig, at: mw_world::BlockPos, fill: &[(usize, &str, u32)], burn: Burn) -> Vec<u8> {
    let items = rig.game.chests().items().clone();
    let mut slots = vec![None; FURNACE_SLOTS];
    for &(i, key, n) in fill {
        slots[i] = Some(rig.stack(key, n));
    }
    let mut all = Containers::new(items.clone());
    all.insert([at.x, at.y, at.z], Chest::furnace(slots, burn, items));
    all.encode_furnaces().unwrap()
}

#[test]
fn server_furnace_replaces_the_local_one_including_the_burn_and_bad_input_leaves_it_alone() {
    let mut rig = Rig::new(Mode::Survival);
    let furnace = rig.block("base:furnace");
    let at = rig.floor.offset([1, 1, 0]);
    rig.game.set_block(at, furnace);
    let local = rig.game.furnace_at(at).unwrap();
    local
        .write()
        .unwrap()
        .set_slot(1, Some(rig.stack("dirt", 2)), 64);

    let burn = Burn {
        fuel_left_ms: 20_000,
        fuel_max_ms: 32_000,
        progress_ms: 1_000,
        duration_ms: 4_000,
        recipe: Some("smelt_iron".into()),
    };
    let bytes = encode(
        &rig,
        at,
        &[(0, "iron_ore", 2), (3, "iron_ingot", 1)],
        burn.clone(),
    );
    rig.game.install_remote_furnace(at, &bytes).unwrap();
    {
        let f = local.read().unwrap();
        assert_eq!(f.slot(0), Some(rig.stack("iron_ore", 2)));
        assert_eq!(f.slot(1), None, "本机的预测内容被服务端内容整个换掉");
        assert_eq!(f.slot(3), Some(rig.stack("iron_ingot", 1)));
        assert_eq!(
            (f.fuel_left_ms, f.fuel_max_ms, f.progress_ms, f.duration_ms),
            (20_000, 32_000, 1_000, 4_000)
        );
        assert_eq!(f.active_recipe.as_deref(), Some("smelt_iron"));
    }

    // 该处不是熔炉、编码损坏：都报错，本机熔炉不动。
    let other = rig.floor.offset([2, 1, 0]);
    assert!(rig.game.install_remote_furnace(other, &bytes).is_err());
    assert!(rig
        .game
        .install_remote_furnace(at, &bytes[..bytes.len() - 1])
        .is_err());
    // 箱子的编码不能当熔炉装。
    let chest_bytes = {
        let items = rig.game.chests().items().clone();
        let mut all = Containers::new(items.clone());
        all.insert([at.x, at.y, at.z], Chest::new(27, items));
        all.encode().unwrap()
    };
    assert!(rig.game.install_remote_furnace(at, &chest_bytes).is_err());
    assert_eq!(
        local.read().unwrap().slot(0),
        Some(rig.stack("iron_ore", 2))
    );
}
