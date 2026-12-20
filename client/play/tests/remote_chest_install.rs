//! 联机箱子：服务端 `chests` v3 内容装进本机箱子，窗口读这一份。
mod actions_kit;

use actions_kit::Rig;
use mw_mod_containers::{Chest, Containers};
use mw_play::Mode;

fn encode(
    rig: &Rig,
    at: mw_world::BlockPos,
    slots: usize,
    fill: Option<(usize, &str, u32)>,
) -> Vec<u8> {
    let items = rig.game.chests().items().clone();
    let mut chest = Chest::new(slots, items.clone());
    if let Some((i, key, n)) = fill {
        chest.set_slot(i, Some(rig.stack(key, n)));
    }
    let mut all = Containers::new(items);
    all.insert([at.x, at.y, at.z], chest);
    all.encode().unwrap()
}

#[test]
fn server_contents_replace_the_local_chest_and_bad_input_leaves_it_alone() {
    let mut rig = Rig::new(Mode::Survival);
    let chest = rig.block("base:chest");
    let at = rig.floor.offset([1, 1, 0]);
    rig.game.set_block(at, chest);
    let local = rig.game.chest_at(at).unwrap();
    local
        .write()
        .unwrap()
        .set_slot(5, Some(rig.stack("dirt", 2)));

    let bytes = encode(&rig, at, 27, Some((0, "cobble", 8)));
    rig.game.install_remote_chest(at, &bytes).unwrap();
    let got = local.read().unwrap().slots().to_vec();
    assert_eq!(got[0], Some(rig.stack("cobble", 8)));
    assert_eq!(got[5], None, "本机的预测内容被服务端内容整个换掉");

    // 该处没有容器、格数不符、编码损坏：都报错，本机箱子不动。
    let other = rig.floor.offset([2, 1, 0]);
    assert!(rig.game.install_remote_chest(other, &bytes).is_err());
    let wrong = encode(&rig, at, 9, None);
    assert!(rig.game.install_remote_chest(at, &wrong).is_err());
    assert!(rig
        .game
        .install_remote_chest(at, &bytes[..bytes.len() - 1])
        .is_err());
    assert_eq!(
        local.read().unwrap().slots()[0],
        Some(rig.stack("cobble", 8))
    );
}
