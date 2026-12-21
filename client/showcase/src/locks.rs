//! 用生存动作放置并上锁，保存和重开之后核对箱、罐及各自的授权。

use crate::{ctx, ZoneReport};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{lock_ops::*, Action, ContainerOp, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, LOOK_NONE};

const CENTER: [i32; 3] = [380, 65, -24];
const CELLS: [(i32, &str); 2] = [(379, "chest"), (381, "tank")];

/// 分别给箱和罐安装一把锁。使用同一玩家和接口号，以便核对两种路径。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let [x, y, z] = CENTER;
    ctx::revive(game);
    ctx::goto(game, BlockPos::new(x, y, z))?;
    game.teleport(glam::Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 2.5));
    ctx::settle(game, 10);
    let items = game.shared_catalog().0;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone = game.registry().lookup("base:stone").ok_or("缺少石头")?;
    game.take_action_results();
    for (x, key) in CELLS {
        ctx::put(game, BlockPos::new(x, y - 1, z), stone)?;
        inv.inv.set(
            0,
            Some(ItemStack::new(
                items.id(key).ok_or(format!("缺少 {key}"))?,
                1,
            )),
        );
        inv.inv.set(
            1,
            Some(ItemStack::new(
                items.id("container_lock").ok_or("缺少容器锁")?,
                1,
            )),
        );
        let use_block = Action::UseBlock {
            pos: [x, y - 1, z],
            face: 2,
            hand: 0,
            look: LOOK_NONE,
        };
        let change = |kind, count| Action::Container {
            pos: [x, y, z],
            op: ContainerOp {
                kind,
                slot: 0,
                count,
            },
        };
        for action in [
            use_block,
            change(INSTALL, 1),
            change(GRANT_PLAYER, 2),
            change(GRANT_DEVICE, 1),
        ] {
            game.queue_action(action);
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            game.frame_with(&FrameInput::default(), 0.016, &mut s);
            let result = game.take_action_results().pop().ok_or("容器锁动作未执行")?;
            result
                .outcome
                .map_err(|e| format!("容器锁 {key} {action:?}：{e:?}"))?;
        }
    }
    Ok(ZoneReport {
        id: "container_locks".into(),
        center: CENTER,
        title: "容器锁：左侧箱子、右侧储罐。玩家 2 和 +X 管线获准访问".into(),
        lines: verify(game)?,
    })
}

/// 查看真实窗口和放置者名单，不修改任何授权。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    let [_, y, z] = CENTER;
    for (x, key) in CELLS {
        let pos = BlockPos::new(x, y, z);
        ctx::goto(game, pos)?;
        let visible = if key == "chest" {
            game.chest_at(pos).is_some()
        } else {
            game.tank_window_at(pos).is_some()
        };
        let valid = game.lock_window(pos).is_some_and(|a| {
            a.locked() && a.allows(2) && !a.allows(3) && a.device(1) && !a.device(2)
        });
        let result = if visible && valid { "ok" } else { "FAIL" };
        lines.push(format!(
            "{result} {key} ({x},{y},{z}) 所有者、玩家和设备授权"
        ));
    }
    Ok(lines)
}

#[test]
fn lock_windows_survive_save_reload() {
    let dir = std::env::temp_dir().join(format!("mw-lock-window-{}", std::process::id()));
    let open = || {
        let mut game = VoxelGame::open_with_preset(
            &mw_scene::voxel::models::Models::default(),
            Some(dir.clone()),
            1,
            mw_stream::StreamConfig {
                radius_h: 2,
                radius_v: 1,
                threads: 2,
                ..Default::default()
            },
            mw_play::WorldProfile::stable(),
            mw_play::PackConfig::default(),
            mw_worldgen::FLAT_PRESET,
        )
        .unwrap();
        ctx::hover(&mut game);
        game
    };
    let mut game = open();
    let report = build(&mut game).unwrap();
    assert!(!report.failed(), "{:?}", report.lines);
    game.save().unwrap();
    drop(game);
    let mut game = open();
    ctx::goto(&mut game, BlockPos::new(CENTER[0], CENTER[1], CENTER[2])).unwrap();
    let lines = verify(&mut game).unwrap();
    let p = BlockPos::new(CELLS[0].0, CENTER[1], CENTER[2]);
    assert!(game.set_block(p, mw_world::AIR).is_none());
    assert!(game.lock_window(p).unwrap().locked());
    assert!(lines.iter().all(|s| s.starts_with("ok")), "{lines:?}");
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}
