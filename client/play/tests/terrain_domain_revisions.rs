//! 农耕与水桶经地形域提交后的区块修订序列与重放一致性测试。
//! 期望修订号由每次提交规则独立推导（每次实际写入使涉及区块修订加一，无操作不加）。

use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_mod_terrain::{TerrainStage, TerrainState, TerrainWrite};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

struct NoopWriter;

impl TerrainWrite for NoopWriter {
    fn set(&mut self, _pos: [i32; 3], _block: BlockId) {}
}

fn chunk_key(pos: BlockPos) -> [i32; 3] {
    let c = pos.chunk();
    [c.x, c.y, c.z]
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn settle(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn right_click(game: &mut VoxelGame, s: &mut Survival) {
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&click, 0.0, s);
}

fn cell_ahead(game: &mut VoxelGame, s: &mut Survival, t: f32) -> BlockPos {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    let out = game.frame_with(&look, 0.0, s);
    let (eye, dir) = (out.camera.eye, game.player().look.direction());
    let p = eye + dir * t;
    BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

fn run_bucket_sequence() -> Vec<(Option<String>, u64)> {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let (bucket, water) = (
        items.id("bucket").unwrap(),
        items.id("bucket_water").unwrap(),
    );
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(bucket, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    let spot = cell_ahead(&mut game, &mut s, 1.2);
    let chunk = chunk_key(spot);
    let source = game.registry().lookup("base:water").expect("water");
    game.set_block(spot, source);

    let snap = |g: &VoxelGame| {
        let name = g
            .block(spot)
            .and_then(|id| g.registry().def(id))
            .map(|d| d.name.clone());
        (name, g.terrain_chunk_rev(chunk))
    };

    let mut trace = vec![snap(&game)];
    // 舀起水源 -> AIR，修订 +1。
    right_click(&mut game, &mut s);
    trace.push(snap(&game));
    // 放下水源 -> base:water，修订 +1。
    assert_eq!(s.inv.inv.get(0).map(|x| x.item), Some(water));
    right_click(&mut game, &mut s);
    trace.push(snap(&game));
    // 空桶对着已空或不可舀的格再点一次，不改地形也不推进修订。
    assert_eq!(s.inv.inv.get(0).map(|x| x.item), Some(bucket));
    game.set_block(spot, AIR);
    right_click(&mut game, &mut s);
    trace.push(snap(&game));
    trace
}

#[test]
fn bucket_scoop_and_pour_advance_terrain_revisions_deterministically() {
    let first = run_bucket_sequence();
    let second = run_bucket_sequence();
    assert_eq!(first, second, "两次独立重放应得到完全一致的方块与修订序列");

    // 对照服务端共用的 `mw_mod_terrain::commit` 修订推进规则。
    let mut ref_state = TerrainState::default();
    let mut noop = NoopWriter;
    let base_rev = first[0].1;
    assert_eq!(first[0].0.as_deref(), Some("base:water"));
    assert_eq!(first[1].0.as_deref(), Some("base:air"));
    assert_eq!(first[2].0.as_deref(), Some("base:water"));
    assert_eq!(first[3].0.as_deref(), Some("base:air"));
    assert_eq!(first[1].1, base_rev + 1, "舀起水源应推进区块修订 1");
    assert_eq!(first[2].1, base_rev + 2, "倒出水源应再推进区块修订 1");
    assert_eq!(first[3].1, base_rev + 2, "无效果右键不应推进区块修订");

    let mut stage = TerrainStage::default();
    stage.set([0, 0, 0], AIR);
    mw_mod_terrain::commit(&mut noop, &mut ref_state, &stage, 100);
    mw_mod_terrain::commit(&mut noop, &mut ref_state, &stage, 200);
    assert_eq!(ref_state.rev([0, 0, 0]), 2);
}

#[cfg(feature = "farm")]
mod farm_revisions {
    use super::*;
    use mw_play::{
        farm_pack, PackConfig, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, SEED_WHEAT, WOODEN_HOE,
    };

    fn aim_at(game: &mut VoxelGame, target: BlockPos) {
        let eye = game.player().body.pos + glam::Vec3::Y * game.player().cfg.eye_height;
        let top = glam::Vec3::new(
            target.x as f32 + 0.5,
            target.y as f32 + 0.95,
            target.z as f32 + 0.5,
        );
        let dir = (top - eye).normalize();
        game.player_mut().look.yaw = dir.x.atan2(-dir.z);
        game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
    }

    fn run_farm_sequence() -> (Vec<(Option<String>, u64)>, u64, u64) {
        let mut cat = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut cat).unwrap();
        cat.append(mw_mod_farm::host::FARM_ITEMS_JSON, r#"{"recipes":[]}"#)
            .unwrap();
        let items = cat.build().unwrap().0;
        let mut g = VoxelGame::open_with_packs(
            &Default::default(),
            None,
            101,
            cfg(),
            Default::default(),
            PackConfig::with_packs(vec![farm_pack()]),
        )
        .unwrap();
        for _ in 0..200 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let feet = g.player().body.pos;
        let target = BlockPos::new(
            feet.x.floor() as i32 + 2,
            feet.y.floor() as i32 - 1,
            feet.z.floor() as i32,
        );
        let above = target.offset([0, 1, 0]);
        let dirt = g.registry().lookup("base:dirt").unwrap();
        let water = g.registry().lookup("base:water").unwrap();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let p = target.offset([dx, 0, dz]);
                g.set_block(p, dirt).unwrap();
                g.set_block(p.offset([0, 1, 0]), AIR).unwrap();
                g.set_block(p.offset([0, 2, 0]), AIR).unwrap();
            }
        }
        // 在邻格放水源以便持续灌溉至成熟。
        g.set_block(target.offset([1, 0, 0]), water).unwrap();
        let chunk = chunk_key(target);
        assert_eq!(
            chunk_key(above),
            chunk,
            "测试格与作物位于同一区块便于核对修订"
        );

        let mut inv = PlayerInv::new();
        inv.inv
            .set(0, Some(ItemStack::new(items.id(WOODEN_HOE).unwrap(), 1)));
        inv.inv
            .set(1, Some(ItemStack::new(items.id(SEED_WHEAT).unwrap(), 4)));
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let block_name = |g: &VoxelGame, p: BlockPos| {
            g.block(p)
                .and_then(|id| g.registry().def(id))
                .map(|d| d.name.clone())
        };
        let base_rev = g.terrain_chunk_rev(chunk);
        let mut trace = vec![(block_name(&g, target), base_rev)];

        // 1. 开垦耕地：修订 +1。
        aim_at(&mut g, target);
        let press = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        g.frame_with(&press, 0.016, &mut s);
        trace.push((block_name(&g, target), g.terrain_chunk_rev(chunk)));

        // 2. 播种小麦：修订 +1。
        g.player_mut().hotbar.select(1);
        g.frame_with(&press, 0.016, &mut s);
        trace.push((block_name(&g, above), g.terrain_chunk_rev(chunk)));

        // 3. 推进游戏时间直到小麦成熟（阶段 4）。
        let mut growth_steps = 0u64;
        let mut last_stage = block_name(&g, above);
        for _ in 0..160 {
            g.frame_with(&FrameInput::default(), 0.5, &mut s);
            let cur = block_name(&g, above);
            if cur != last_stage {
                growth_steps += 1;
                trace.push((cur.clone(), g.terrain_chunk_rev(chunk)));
                last_stage = cur;
            }
            if last_stage.as_deref() == Some(CROP_STAGE_BLOCKS[3]) {
                break;
            }
        }
        assert_eq!(
            last_stage.as_deref(),
            Some(CROP_STAGE_BLOCKS[3]),
            "小麦应生长至阶段 4"
        );
        // 阶段 4 进入后再推进若干秒确保到达成熟态（Ripe）。
        for _ in 0..30 {
            g.frame_with(&FrameInput::default(), 0.5, &mut s);
        }

        // 4. 收获并重置到阶段 1：修订 +1。
        aim_at(&mut g, above);
        g.frame_with(&press, 0.016, &mut s);
        trace.push((block_name(&g, above), g.terrain_chunk_rev(chunk)));

        (trace, base_rev, growth_steps)
    }

    #[test]
    fn farm_till_plant_grow_and_harvest_advance_terrain_revisions_deterministically() {
        let (first, base_rev, growth_steps) = run_farm_sequence();
        let (second, _, _) = run_farm_sequence();
        assert_eq!(
            first, second,
            "两次独立农耕重放应产生完全一致的方块与修订序列"
        );
        assert_eq!(first[0].0.as_deref(), Some("base:dirt"));
        assert_eq!(first[1].0.as_deref(), Some(FARMLAND_BLOCK));
        assert_eq!(first[2].0.as_deref(), Some(CROP_STAGE_BLOCKS[0]));
        assert!(growth_steps >= 1, "生长阶段应至少推进一次");
        assert_eq!(first[1].1, base_rev + 1, "开垦耕地推进修订 1");
        assert_eq!(first[2].1, base_rev + 2, "播种小麦推进修订 1");
        let last = first.last().unwrap();
        assert_eq!(
            last.0.as_deref(),
            Some(CROP_STAGE_BLOCKS[0]),
            "收获后重置为阶段 1"
        );
        // 每个实际变更的生长步骤推进一次修订，收获重置再推进一次。
        let before_harvest = first[first.len() - 2].1;
        assert_eq!(last.1, before_harvest + 1, "收获重置应推进区块修订 1");
        assert_eq!(
            before_harvest,
            base_rev + 2 + growth_steps,
            "生长期间应仅在阶段实际变化时推进修订"
        );
    }
}
