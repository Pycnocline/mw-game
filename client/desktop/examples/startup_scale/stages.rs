//! 各启动分段，尽量走和游戏相同的公开入口。

use crate::meter::stage;
use crate::synth::{write_pack, Base, Synth};
use mw_graphics::voxel::{
    layers::{dedupe, PAGES},
    pack_load,
    textures::TileArray,
    textures::TileSet,
};
use mw_items::{Catalog, PlayerInv};
use mw_play::{PackConfig, ThreadBudget, VoxelGame, WorldProfile};
use mw_scene::voxel::{models::Models, parts_spec::Templates, slots::TextureSlots, world_mesh};
use mw_ui::{Data, DrawList, Key, Settings, Ui, UiEvent};
use mw_world::{BlockRegistry, Registry};
use std::path::{Path, PathBuf};

fn read_models(dir: &Path) -> Result<Models, String> {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
    let templates = Templates::parse(&read("models/templates.json")?)?;
    let mut models = Models::from_pack(&templates, &read("blocks.json")?, &mw_play::conduit_group)?;
    models.add_icons(&read("models/icons.json")?)?;
    Ok(models)
}

pub fn run(mult: usize) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let default_pack = root.join("assets/packs/default");
    let (items, recipes) = mw_play::default_items().map_err(|e| e.to_string())?;
    let probe = VoxelGame::open_with_packs_and_budget(
        &read_models(&default_pack)?,
        None,
        1,
        Default::default(),
        WorldProfile::default(),
        PackConfig::default(),
        ThreadBudget::auto(4),
    )?;
    let base = Base {
        items: items.len(),
        recipes: recipes.all().len(),
        blocks: probe.registry().len(),
    };
    drop((probe, items, recipes));

    let work: PathBuf = root.join(format!("client/target/startup-scale/pack-{mult}x"));
    write_pack(&default_pack, &work, base, mult);
    let synth = Synth::new(base, mult);

    stage("内容声明解析与登记（仅合成部分）", || {
        let mut c = Catalog::default();
        synth.append(&mut c).map_err(|e| e.to_string())?;
        c.build().map_err(|e| e.to_string()).map(|_| ())
    })?;
    stage("方块登记（仅合成部分）", || {
        synth.register(&mut Registry::new())
    })?;
    let models = stage("模型读取", || read_models(&work))?;
    let config = PackConfig {
        packs: vec![Box::new(synth.clone())],
        ..Default::default()
    };
    let opened = stage(
        "进世界装配（内容表、方块表、存档域）",
        || {
            VoxelGame::open_with_packs_and_budget(
                &models,
                None,
                1,
                Default::default(),
                WorldProfile::default(),
                config,
                ThreadBudget::auto(4),
            )
        },
    );
    let game = match opened {
        Ok(game) => game,
        Err(e) => {
            println!("limit\t进不了世界：{e}");
            return beyond_open(&work, &synth);
        }
    };
    let (items, recipes) = game.shared_catalog();
    println!(
        "count\t{mult}\titems={}\trecipes={}\tblocks={}",
        items.len(),
        recipes.all().len(),
        game.registry().len()
    );
    let slots = stage("贴图槽位分配", || {
        TextureSlots::from_blocks_and(
            &world_mesh::block_slots(game.registry()),
            models.textures().map(|t| t.0),
        )
    });
    // 超出一页的编号会显示缺失贴图，不会报错，这里单独标出来：这一档往后的贴图数字偏小。
    if slots?.len() >= usize::from(u16::MAX) {
        println!("limit\t贴图编号超过一页槽位上限，多出来的显示缺失贴图");
    }
    let (blocks, named) = (game.tile_blocks(), game.tile_names());
    let pack = stage("贴图读盘与 PNG 解码", || pack_load::load_dir(&work))?;
    let set: TileSet = stage("贴图拼层", || {
        pack_load::PackStack::new(vec![pack])
            .build_tiles_named(&blocks, &named, (0.6, 0.5))
            .0
    });
    // 和游戏一样，相同图像只占一层。
    let layers = dedupe(&set, usize::MAX).set;
    println!(
        "count\t{mult}\tslots={}\tlayers={}\tsize={}",
        set.layers.len(),
        layers.layers.len(),
        layers.size
    );
    upload(layers)?;
    ui(&work, items.as_ref(), recipes.as_ref())
}

/// 进世界失败时，仍量不依赖世界的分段。
fn beyond_open(work: &Path, synth: &Synth) -> Result<(), String> {
    stage("贴图读盘与 PNG 解码", || pack_load::load_dir(work))?;
    let mut c = Catalog::default();
    synth.append(&mut c).map_err(|e| e.to_string())?;
    let (items, recipes) = c.build().map_err(|e| e.to_string())?;
    ui(work, &items, &recipes)
}

/// 软件渲染器上传。超过单个纹理数组上限时分页传，只用来估算，游戏本身做不到。
fn upload(mut set: TileSet) -> Result<(), String> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .map_err(|e| e.to_string())?;
    let limit = adapter.limits().max_texture_array_layers.min(2048) as usize;
    let required = wgpu::Limits {
        max_texture_array_layers: limit as u32,
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: required,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    // 和游戏一样分页装；超过全部页的部分游戏装不下，这里分批传只为估算。
    let room = limit * PAGES;
    if set.layers.len() > room {
        println!(
            "limit\t贴图 {} 层超过游戏能装的 {room} 层",
            set.layers.len()
        );
    }
    stage(
        "贴图上传显存（软件渲染，分页估算）",
        || {
            let mut arrays = Vec::new();
            while !set.layers.is_empty() {
                let take = set.layers.len().min(room);
                let batch = TileSet {
                    size: set.size,
                    layers: set.layers.drain(..take).collect(),
                    surfaces: Vec::new(),
                };
                arrays.push(TileArray::new(&device, &queue, &batch, limit));
                queue.submit([]);
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
        },
    );
    Ok(())
}

const SCREEN_ICONS: usize = 100;

/// 界面首帧：读图标、开背包和配方页、画出来。
fn ui(
    work: &Path,
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    // 图标用到才读：记开局登记加第一屏（约一百个图标）。
    stage("界面图标登记与第一屏读取", || {
        let icons = mw_uipaint::PackIcons::load(&ctx, &[work.to_path_buf()], items);
        items
            .ids()
            .take(SCREEN_ICONS)
            .filter(|&id| icons.has(id))
            .count()
    });
    let data = Data { items, recipes };
    let mut inv = PlayerInv::new();
    inv.sync(items);
    let mut ui = Ui::new((640., 360.), Settings::default());
    ui.enable_recipes();
    stage("配方查询机器资料", || {
        mw_play::station_book().map(|b| ui.set_station_book(b))
    })?;
    let frame = |ui: &mut Ui| {
        let mut list = DrawList::default();
        ui.draw_screen(&data, &inv, None, &mut list);
        list.cmds.len()
    };
    stage("背包首帧（含查询栏索引）", || {
        ui.open_inventory(false);
        frame(&mut ui)
    });
    stage("背包后续一帧", || frame(&mut ui));
    stage("创造物品栏首帧", || {
        ui.open_creative(items);
        frame(&mut ui)
    });
    stage("物品搜索一次", || {
        mw_items::lookup::search(items, "1").len()
    });
    stage("配方页首帧", || {
        ui.event(&UiEvent::Key(Key::Escape), &data, &mut inv.clone(), None);
        ui.open_recipes(&data);
        let mut list = DrawList::default();
        ui.draw_screen(&data, &inv, None, &mut list);
        list.cmds.len()
    });
    Ok(())
}
