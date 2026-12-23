//! G4 畜牧个体交互闭环测试（仅在 `--features husbandry` 下编译）：
//! 乳牛挤奶与冷却、绒羊入栏产毛与剪毛冷却、手喂繁殖幼体拒剪/25% 催熟、
//! 散养成年家禽按 `EGG_LAY_INTERVAL_MS` 产蛋与存读档。

#![cfg(feature = "husbandry")]

use glam::Vec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{
    husbandry_pack, Mode, PackConfig, Survival, VoxelGame, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND,
    ANIMAL_FOWL_KIND, EGG_ITEM, FLEECE_ITEM, FODDER_ITEM, MILK_ITEM, TROUGH_BLOCK,
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-live-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn open(dir: Option<PathBuf>, seed: i64) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![husbandry_pack()]);
    VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        seed,
        cfg,
        Default::default(),
        packs,
    )
    .unwrap()
}

fn setup_yard(
    dir: Option<PathBuf>,
    seed: i64,
) -> (VoxelGame, std::sync::Arc<ItemRegistry>, BlockPos) {
    let mut g = open(dir, seed);
    let items = g.shared_catalog().0;
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let base = BlockPos::new(f.x.floor() as i32, f.y.floor() as i32, f.z.floor() as i32);
    let stone = g.registry().lookup("base:stone").unwrap();
    for (dx, dz) in (-4_i32..=4).flat_map(|x| (-4_i32..=4).map(move |z| (x, z))) {
        let edge = dx.abs() == 4 || dz.abs() == 4;
        let _ = g.set_block(base.offset([dx, -1, dz]), stone);
        for dy in 0..2 {
            let b = if edge { stone } else { mw_world::AIR };
            let _ = g.set_block(base.offset([dx, dy, dz]), b);
        }
    }
    (g, items, base)
}

fn aim_pt(g: &mut VoxelGame, t: Vec3) {
    let eye = g.player().body.pos.as_vec3() + Vec3::Y * g.player().cfg.eye_height;
    let d = (t - eye).normalize();
    g.player_mut().look.yaw = d.x.atan2(-d.z);
    g.player_mut().look.pitch = d.y.clamp(-1.0, 1.0).asin();
}

fn aim_block(g: &mut VoxelGame, p: BlockPos) {
    aim_pt(
        g,
        Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5),
    );
}

fn actor_pt(g: &VoxelGame, id: u64) -> Vec3 {
    let p = g.actor_record(id).unwrap().pose.pos_mm;
    Vec3::new(
        p[0] as f32 / 1e3,
        p[1] as f32 / 1e3 + 0.45,
        p[2] as f32 / 1e3,
    )
}

fn aim_actor(g: &mut VoxelGame, id: u64) {
    let pt = actor_pt(g, id);
    let me = g.player().body.pos.as_vec3();
    if pt.distance(me) > 3.2 {
        let back = (me - pt).with_y(0.0).normalize_or(Vec3::Z);
        g.teleport(Vec3::new(pt.x + back.x * 1.8, me.y, pt.z + back.z * 1.8));
    }
    aim_pt(g, pt);
}

fn use_once(g: &mut VoxelGame, inv: &mut PlayerInv, items: &ItemRegistry) {
    let mut s = Survival {
        inv,
        items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, &mut s);
}

fn advance(g: &mut VoxelGame, secs: u64) {
    for _ in 0..(secs * 2) {
        g.frame(&FrameInput::default(), 0.5);
    }
}

fn look_joined(g: &VoxelGame) -> String {
    let eye = (g.player().body.pos.as_vec3() + Vec3::Y * g.player().cfg.eye_height).to_array();
    let dir = g.player().look.direction().to_array();
    g.look_actor(eye, dir, g.player().cfg.reach, true)
        .map(|i| i.lines.join(" "))
        .unwrap_or_default()
}

fn mm(p: BlockPos) -> [i32; 3] {
    [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500]
}

fn inv_of(items: &[(mw_items::ItemId, u32)]) -> PlayerInv {
    let mut inv = PlayerInv::new();
    for (slot, &(id, n)) in items.iter().enumerate() {
        inv.inv.set(slot, Some(ItemStack::new(id, n)));
    }
    inv
}

#[test]
fn direct_milk_shear_penned_fleece_and_cooldowns() {
    let (mut g, items, base) = setup_yard(None, 303);
    let trough = base.offset([2, 0, -2]);
    let trough_id = g.registry().lookup(TROUGH_BLOCK).unwrap();
    g.set_block(trough, trough_id).unwrap();

    let cow = g
        .spawn_actor_kind(ANIMAL_DAIRY_KIND, mm(base.offset([-2, 0, 0])), None)
        .unwrap();
    let sheep = g
        .spawn_actor_kind(ANIMAL_FLEECE_KIND, mm(trough.offset([0, 0, 1])), None)
        .unwrap();
    let (bucket, shears, fodder) = (
        items.id("bucket").unwrap(),
        items.id("shears").unwrap(),
        items.id(FODDER_ITEM).unwrap(),
    );
    let (milk, fleece) = (items.id(MILK_ITEM).unwrap(), items.id(FLEECE_ITEM).unwrap());
    let mut inv = inv_of(&[(bucket, 1), (shears, 1), (fodder, 8)]);
    g.frame(&FrameInput::default(), 0.016);

    // 乳牛直接挤奶（空桶保留）+ 冷却阻止二次挤奶
    g.player_mut().hotbar.select(0);
    aim_actor(&mut g, cow);
    use_once(&mut g, &mut inv, &items);
    assert_eq!((inv.inv.count(milk), inv.inv.count(bucket)), (1, 1));
    aim_actor(&mut g, cow);
    use_once(&mut g, &mut inv, &items);
    assert_eq!(inv.inv.count(milk), 1);

    // 绒羊入栏喂饲槽产出绒毛 + 剪刀直接剪毛得 2 份（保留剪刀）+ 冷却阻止
    g.player_mut().hotbar.select(2);
    aim_block(&mut g, trough);
    use_once(&mut g, &mut inv, &items);
    advance(&mut g, 14);
    g.player_mut().hotbar.select(0);
    aim_block(&mut g, trough);
    use_once(&mut g, &mut inv, &items);
    assert!(
        g.loose_items().any(|d| d.item == fleece.0),
        "penned sheep should produce fleece"
    );

    g.player_mut().hotbar.select(1);
    let spt = actor_pt(&g, sheep);
    // 移到绒羊南侧避免饲槽挡住射线。
    g.teleport(Vec3::new(spt.x, g.player().body.pos.y as f32, spt.z + 1.8));
    aim_pt(&mut g, spt);
    use_once(&mut g, &mut inv, &items);
    assert_eq!((inv.inv.count(fleece), inv.inv.count(shears)), (2, 1));
    aim_actor(&mut g, sheep);
    use_once(&mut g, &mut inv, &items);
    assert_eq!(inv.inv.count(fleece), 2);
}

#[test]
fn hand_feed_breed_juvenile_rejects_shear_and_accelerates() {
    let (mut g, items, base) = setup_yard(None, 304);
    let sa = g
        .spawn_actor_kind(ANIMAL_FLEECE_KIND, mm(base.offset([1, 0, -2])), None)
        .unwrap();
    let sb = g
        .spawn_actor_kind(ANIMAL_FLEECE_KIND, mm(base.offset([-1, 0, -2])), None)
        .unwrap();
    let (shears, fodder, fleece) = (
        items.id("shears").unwrap(),
        items.id(FODDER_ITEM).unwrap(),
        items.id(FLEECE_ITEM).unwrap(),
    );
    let mut inv = inv_of(&[(shears, 1), (fodder, 64)]);
    g.frame(&FrameInput::default(), 0.016);

    g.player_mut().hotbar.select(1);
    aim_actor(&mut g, sa);
    use_once(&mut g, &mut inv, &items);
    aim_actor(&mut g, sb);
    use_once(&mut g, &mut inv, &items);
    assert_eq!((inv.inv.count(fodder), g.active_actor_count()), (62, 3));

    let baby = g
        .actor_instances(1.0)
        .into_iter()
        .map(|a| a.id)
        .find(|id| *id != sa && *id != sb)
        .unwrap();
    aim_actor(&mut g, baby);
    assert!(
        look_joined(&g).contains("幼年"),
        "expected juvenile look status: {}",
        look_joined(&g)
    );
    g.player_mut().hotbar.select(0);
    use_once(&mut g, &mut inv, &items);
    assert_eq!(inv.inv.count(fleece), 0, "juvenile must reject shearing");

    // 喂饲料一次剩余成长期从 30s 缩短 25% 至约 22.5s
    g.player_mut().hotbar.select(1);
    aim_actor(&mut g, baby);
    use_once(&mut g, &mut inv, &items);
    let after = look_joined(&g);
    assert!(
        after.contains("23") || after.contains("22"),
        "expected ~25% speedup: {after}"
    );
    for _ in 0..60 {
        aim_actor(&mut g, baby);
        use_once(&mut g, &mut inv, &items);
        if !look_joined(&g).contains("幼年") {
            break;
        }
    }
    assert!(
        !look_joined(&g).contains("幼年"),
        "juvenile should mature after repeated feeding"
    );
}

#[test]
fn free_range_fowl_lays_egg_and_persists() {
    let dir = temp_dir("fowl-egg");
    let (fowl_id, egg_id) = {
        let (mut g, items, base) = setup_yard(Some(dir.clone()), 305);
        let fowl = g
            .spawn_actor_kind(ANIMAL_FOWL_KIND, mm(base.offset([0, 0, -3])), None)
            .unwrap();
        let egg = items.id(EGG_ITEM).unwrap();
        // 背包塞满，蛋下出来才会留在地上，读档后能核对它还在。
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let filler = items.id("stick").unwrap();
        for i in 0..inv.inv.len() {
            inv.inv.set(i, Some(ItemStack::new(filler, 1)));
        }
        for _ in 0..248 {
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&FrameInput::default(), 0.5, &mut s);
        }
        let drops: Vec<_> = g.loose_items().map(|d| (d.item, d.count, d.age)).collect();
        assert!(
            drops.iter().any(|d| d.0 == egg.0),
            "free-range fowl should lay an egg after EGG_LAY_INTERVAL_MS (sim_ms={}, drops={drops:?})",
            g.actor_sim_ms()
        );
        g.save().unwrap();
        (fowl, egg)
    };

    let reopened = open(Some(dir.clone()), 306);
    assert!(reopened.actor_record(fowl_id).is_some());
    assert!(reopened.loose_items().any(|d| d.item == egg_id.0));
    let _ = std::fs::remove_dir_all(&dir);
}
