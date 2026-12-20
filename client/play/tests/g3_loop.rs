//! G3 端到端闭环验收：造熔炉 -> 冶炼铁锭/木炭 -> 合火把/床 -> 进食 -> 睡觉 ->
//! 死亡遗物箱 -> 床铺重生 -> 存读档核对。

use mw_items::{Grid, ItemStack, PlayerInv};
use mw_play::{
    DamageSource, FurnaceStack, Intensity, Mode, PackConfig, SharedFurnace, Survival, TimeOfDay,
    VoxelGame, EAT_MS, FURNACE_FUEL_SLOT,
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-g3-loop-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn sandbox(dir: Option<PathBuf>, seed: i64) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        seed,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn advance_by_ms(game: &mut VoxelGame, delta_ms: u64) {
    let target = game.base_snapshot().now_ms + delta_ms;
    while game.base_snapshot().now_ms < target {
        let left = target - game.base_snapshot().now_ms;
        let step = if left >= 500 {
            0.5
        } else if left >= 100 {
            0.1
        } else {
            0.001
        };
        game.frame(&FrameInput::default(), step);
    }
    assert_eq!(game.base_snapshot().now_ms, target);
}

fn craft_once(game: &VoxelGame, dim: usize, cells: &[(usize, &str)]) -> ItemStack {
    let mut grid = Grid::new(dim, dim);
    for &(slot, key) in cells {
        grid.cells
            .set(slot, Some(ItemStack::new(game.items().id(key).unwrap(), 1)));
    }
    grid.craft_once(game.recipes()).expect("应匹配并合成配方")
}

fn put(f: &SharedFurnace, slot: usize, item: u32, count: u32) {
    f.write().unwrap().set_slot(
        slot,
        Some(FurnaceStack::new(mw_items::ItemId(item), count)),
        64,
    );
}

fn aim_at_block(g: &mut VoxelGame, s: &mut Survival<'_>) -> BlockPos {
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, s);
    for _ in 0..400 {
        if let Some(h) = g.frame_with(&FrameInput::default(), 0.016, s).target {
            let p = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
            if g.block(p).is_some() {
                return p;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("应瞄准到方块");
}

#[test]
fn end_to_end_g3_base_building_loop_survives_save_and_reload() {
    let dir = temp_dir("base");
    let (fpos, bpos, rpos, torch_id) = {
        let mut g = sandbox(Some(dir.clone()), 42);
        let (items, _) = g.shared_catalog();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let bpos = aim_at_block(&mut g, &mut s);
        let stone = g.registry().lookup("base:stone").unwrap();
        let fpos = bpos.offset([1, 0, 0]);
        for p in [bpos, fpos] {
            g.set_block(p.offset([0, -1, 0]), stone).unwrap();
        }
        // 1. 合成并放置熔炉，冶炼木炭与铁锭。
        let f_item = craft_once(
            &g,
            3,
            &[
                (0, "cobble"),
                (1, "cobble"),
                (2, "cobble"),
                (3, "cobble"),
                (5, "cobble"),
                (6, "cobble"),
                (7, "cobble"),
                (8, "cobble"),
            ],
        );
        assert_eq!(g.items().get(f_item.item).key, "furnace");
        let fblock = g.registry().lookup("base:furnace").unwrap();
        g.set_block(fpos, fblock).unwrap();
        let f = g.furnace_at(fpos).unwrap();
        let (log, iron_ore) = (
            g.items().id("log").unwrap().0,
            g.items().id("iron_ore").unwrap().0,
        );
        let (ingot, charc) = (
            g.items().id("iron_ingot").unwrap().0,
            g.items().id("charcoal").unwrap().0,
        );
        put(&f, 0, log, 1);
        put(&f, FURNACE_FUEL_SLOT, log, 1);
        advance_by_ms(&mut g, 4_000);
        assert_eq!(f.read().unwrap().output.map(|x| x.item.0), Some(charc));
        f.write().unwrap().output = None;
        put(&f, 0, iron_ore, 1);
        advance_by_ms(&mut g, 4_000);
        assert_eq!(f.read().unwrap().output.map(|x| x.item.0), Some(ingot));

        // 2. 用木炭合成火把，在工作台合成床。
        let torches = craft_once(&g, 2, &[(0, "charcoal"), (2, "stick")]);
        assert_eq!(
            (g.items().get(torches.item).key.as_str(), torches.count),
            ("torch", 4)
        );
        let bed = craft_once(
            &g,
            3,
            &[
                (0, "fiber"),
                (1, "fiber"),
                (2, "fiber"),
                (3, "plank"),
                (4, "plank"),
                (5, "plank"),
            ],
        );
        assert_eq!(g.items().get(bed.item).key, "bed");

        // 3. 吃浆果恢复饱腹。
        assert!(g.set_diet(Intensity::Standard, true));
        g.restore_hunger("standard 5");
        s.inv
            .inv
            .set(0, Some(ItemStack::new(items.id("berry").unwrap(), 2)));
        s.inv.select(0);
        let hold = FrameInput {
            use_held: true,
            ..FrameInput::default()
        };
        let mut ate_ms = 0u32;
        while ate_ms < EAT_MS + 200 {
            g.frame_with(&hold, 0.2, &mut s);
            ate_ms += 200;
        }
        assert!(g.hunger_view().bar > 5);

        // 4. 重新瞄准地面放床、夜晚入睡绑定重生点、死亡生成遗物箱并重生。
        let bpos = aim_at_block(&mut g, &mut s);
        g.set_block(bpos.offset([0, -1, 0]), stone).unwrap();
        let bed_block = g.registry().lookup("base:bed").unwrap();
        g.set_block(bpos, bed_block).unwrap();
        g.set_time_of_day(TimeOfDay::Midnight);
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let sleep_out = g.frame_with(&click, 0.016, &mut s);
        assert!(
            sleep_out.notices.iter().any(|n| n.contains("已入睡至黎明")),
            "notices={:?} target={:?}",
            sleep_out.notices,
            sleep_out.target
        );
        assert_eq!(g.respawn_bed(), Some(bpos));
        let torch_id = items.id("torch").unwrap();
        s.inv.inv.set(1, Some(ItemStack::new(torch_id, 4)));
        g.apply_damage(DamageSource::Command, 100);
        let death = g
            .frame_with(&FrameInput::default(), 0.016, &mut s)
            .died
            .expect("应死亡");
        let rpos = death.relic.expect("应生成遗物箱");
        assert!(g.respawn());
        assert_eq!(g.vitals_view().health, g.vitals_view().max_health);
        assert_eq!(g.hunger_view().bar, g.hunger_view().max);
        g.save().unwrap();
        (fpos, bpos, rpos, torch_id.0)
    };
    let mut reopened = sandbox(Some(dir.clone()), 99);
    assert_eq!(reopened.respawn_bed(), Some(bpos));
    assert!(reopened.furnace_at(fpos).is_some());
    assert_eq!(
        reopened
            .chest_at(rpos)
            .unwrap()
            .read()
            .unwrap()
            .count_of(torch_id),
        4
    );
    let _ = std::fs::remove_dir_all(&dir);
}
