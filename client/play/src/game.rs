use crate::admin::Admin;
use crate::blocks::{vault_ores, Hotbar};
use crate::conduits::Conduits;
use crate::containers::Containers;
use crate::drops::take_drops;
use crate::industry::Industry;
use crate::labeler_use::label_request;
pub use crate::output::FrameOutput;
use crate::saving::{self, Saving};
use crate::survival::{Bindings, Survival};
use crate::vault::VaultNet;
use glam::IVec3;
use mw_player::{FrameInput, MiningEvent, Player, PlayerConfig, UseAction, WorldView};
use mw_scene::voxel::{models::Models, slots::TextureSlots, world_mesh::block_slots};
use mw_stream::{ChunkStreamer, StreamConfig, StreamStats};
use mw_world::{
    register_machine_blocks, register_vault_blocks, BlockAccess, BlockId, BlockPos, BlockRegistry,
    GreedyMesher, Registry, AIR,
};
use mw_worldgen::Palette;
use std::path::PathBuf;
use std::sync::Arc;

pub struct VoxelGame {
    pub(crate) streamer: ChunkStreamer,
    pub(crate) registry: Arc<Registry>,
    pub(crate) player: Player,
    hotbar: Hotbar,
    slots: Arc<TextureSlots>,
    models: Models,
    pub(crate) industry: Industry,
    pub(crate) vault: VaultNet,
    pub(crate) conduits: Conduits,
    pub(crate) containers: Containers,
    pub(crate) bindings: Bindings,
    pub(crate) falling: crate::falling::Falling,
    pub(crate) fluids: crate::fluids::Fluids,
    saving: Option<Saving>,
    pub(crate) admin: Admin,
}

fn pos(c: IVec3) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

impl VoxelGame {
    /// 新开一局，不存档。
    pub fn new(seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::open(None, seed, cfg)
    }

    /// 打开一局。`save_dir` 里已有存档就接着玩，没有就新建并写入；`None` 不存档。
    /// 出生点由生成器搜索，玩家站在出生点的地面上。
    pub fn open(save_dir: Option<PathBuf>, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::open_with(&Models::default(), save_dir, seed, cfg)
    }

    /// 同 [`Self::open`]，另带资源包的三维模型：同名方块换成多盒子形状。
    pub fn open_with(
        models: &Models,
        save_dir: Option<PathBuf>,
        seed: i64,
        cfg: StreamConfig,
    ) -> Result<Self, String> {
        let mut registry = Registry::new();
        let palette = Palette::register(&mut registry)?;
        register_machine_blocks(&mut registry)?;
        register_vault_blocks(&mut registry)?;
        for name in crate::models::apply(&mut registry, models)? {
            eprintln!("资源包有模型但方块表没有：{name}");
        }
        let palette = palette.with_rare_ores(vault_ores(&registry)?);
        let opened = saving::open(save_dir, seed, &registry, palette)?;
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let mut industry = Industry::new(&*registry)?.with_wells(opened.seed);
        if let Some(s) = opened.saving.as_ref() {
            for problem in s.with_store(|store| industry.load_state(store)) {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
        }
        let (vault, conduits, containers) =
            crate::state::load(&*registry, &industry, opened.saving.as_ref());
        let bindings = Bindings::new(&*registry, industry.items());
        let player = Player::new(opened.feet, PlayerConfig::default());
        let slots = Arc::new(crate::models::slots(&registry, models)?);
        let mapper = slots.clone();
        let streamer =
            ChunkStreamer::new(opened.source, registry.clone(), Arc::new(GreedyMesher), cfg)
                .with_slots(Arc::new(move |id| mapper.slot(id)));
        Ok(Self {
            streamer,
            registry,
            player,
            hotbar,
            slots,
            models: models.clone(),
            industry,
            vault,
            conduits,
            containers,
            bindings,
            falling: Default::default(),
            fluids: Default::default(),
            saving: opened.saving,
            admin: Admin::new(opened.seed, opened.spawn),
        })
    }

    /// 立刻存档：改过的区块、玩家位置、元数据。没有存档目录时什么也不做。
    pub fn save(&mut self) -> Result<(), String> {
        let modified = self.streamer.take_modified();
        let feet = self.player.body.pos;
        let (industry, conduits) = (&mut self.industry, &mut self.conduits);
        let containers = &mut self.containers;
        let vault = &mut self.vault;
        match self.saving.as_mut() {
            Some(s) => s.save(modified, feet, |store| {
                let mut failed = industry.save_state(store);
                failed.extend(conduits.save_state(store));
                failed.extend(containers.save_state(store));
                failed.extend(vault.save_state(store, industry.items()));
                failed
            }),
            None => Ok(()),
        }
    }

    /// 世界里一格的方块，区块未加载时为 `None`。
    pub fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.streamer.world().block(p)
    }

    /// 改一格方块。玩家挖放之外的写入（机器、命令等）走这里，和玩家编辑一样会存档。
    pub fn set_block(&mut self, p: BlockPos, id: BlockId) -> Option<BlockId> {
        self.streamer.world_mut().set_block(p, id)
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 可见方块和各面的驻留槽位，交给材质包生成纹理数组。
    pub fn tile_blocks(&self) -> Vec<(String, [u16; 6])> {
        self.slots.blocks(&block_slots(&*self.registry))
    }

    /// 模型盒子面用到的贴图：驻留槽位和资源包里的贴图名。
    pub fn tile_names(&self) -> Vec<(u16, String)> {
        let slot = |id| self.slots.slot(id);
        self.models
            .textures()
            .map(|(id, n)| (slot(id), n.to_string()))
            .collect()
    }

    pub fn stats(&self) -> StreamStats {
        self.streamer.stats()
    }

    /// 方块与物品的对应，界面生成创造背包时用。
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// 世界里的机器。界面、存档借它读写机器库存。
    pub fn industry(&mut self) -> &mut Industry {
        &mut self.industry
    }

    /// 世界里的库网。终端界面和盘架操作借它读写。
    pub fn vault(&mut self) -> &mut VaultNet {
        &mut self.vault
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    /// 推进一帧，不带背包：快捷栏是固定的方块表，放置不消耗，拆除没有掉落。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.step(input, dt, None)
    }

    /// 推进一帧，按生存规则使用 `survival` 借来的背包：快捷栏取自背包前九格，
    /// 放置消耗手持物品，拆除的方块变成物品进背包，机器拆除还出的物品也进背包。
    pub fn frame_with(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: &mut Survival<'_>,
    ) -> FrameOutput {
        let mut out = self.step(input, dt, Some(&mut *survival));
        out.label = label_request(self, input, survival, out.target);
        out
    }

    fn step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        mut survival: Option<&mut Survival<'_>>,
    ) -> FrameOutput {
        self.settle_teleport();
        let mut input = *input;
        let mut notices = Vec::new();
        let held = match survival.as_deref_mut() {
            Some(s) => {
                if let Some(slot) = input.slot_key.take() {
                    self.player.hotbar.select(slot);
                }
                self.player.hotbar.scroll(std::mem::take(&mut input.scroll));
                s.inv.select(self.player.hotbar.selected());
                s.held_block(&self.bindings)
            }
            None => Some(self.hotbar.blocks[self.player.hotbar.selected()]),
        };
        input.holds_block = held.is_some();
        let out = {
            let view = WorldView::new(self.streamer.world(), &*self.registry);
            self.player.update(&view, &input, dt)
        };
        if let MiningEvent::Break(cell) = out.mining {
            let at = pos(cell);
            let block = self.streamer.world().block(at);
            let verdict = match (survival.as_deref(), block) {
                (Some(s), Some(b)) => s.can_break(&self.bindings, b),
                _ => Ok(()),
            };
            match verdict {
                Ok(()) => {
                    self.streamer.world_mut().set_block(at, AIR);
                    if let (Some(s), Some(b)) = (survival.as_deref_mut(), block) {
                        s.collect_break(&self.bindings, b);
                    }
                }
                Err(e) => notices.push(e.to_string()),
            }
        }
        if let (Some(UseAction::Place(cell)), Some(block)) = (out.action, held) {
            self.streamer.world_mut().set_block(pos(cell), block);
            if let Some(s) = survival.as_deref_mut() {
                s.consume_placed();
            }
        }
        let (mut opened, mut chest, mut opened_vault) = (None, None, None);
        let mut bench = false;
        if let Some(UseAction::Use(cell)) = out.action {
            let p = pos(cell);
            opened = Some(p).filter(|&p| self.industry.is_machine(p));
            chest = Some(p).filter(|&p| self.containers.is_chest(self.streamer.world(), p));
            opened_vault = Some(p).filter(|&p| self.vault.is_terminal(p));
            bench = self.streamer.world().block(p) == self.registry().lookup("base:workbench");
        }
        let update = self.streamer.update(BlockPos::new(
            out.camera.eye.x.floor() as i32,
            out.camera.eye.y.floor() as i32,
            out.camera.eye.z.floor() as i32,
        ));
        // 世界事件交给工厂，也就不会在队列里累积。
        let events = self.streamer.world_mut().drain_events();
        self.conduits.on_events(self.streamer.world(), &events);
        let mut drops = self.apply_world_events(&events);
        drops.extend(self.fall(&events, dt));
        self.industry.tick(self.streamer.world(), dt);
        if let Some(s) = survival.as_deref_mut() {
            drops = take_drops(s, drops);
            notices.extend(self.disk_round(s, out.action, out.target, input.use_pressed));
        }
        if let Some(s) = self.saving.as_ref() {
            s.evicted(update.evicted);
        }
        if self.saving.as_mut().is_some_and(|s| s.due(dt)) {
            if let Err(e) = self.save() {
                eprintln!("自动存档失败：{e}");
            }
        }
        let name = match survival.as_deref() {
            Some(s) => s
                .inv
                .held()
                .map_or_else(String::new, |h| s.items.get(h.item).name.clone()),
            None => held
                .and_then(|b| self.registry.def(b))
                .map_or_else(String::new, |d| d.name.clone()),
        };
        FrameOutput {
            camera: out.camera,
            meshes: update.meshes,
            removed: update.removed,
            target: out.target,
            mining: out.mining,
            holding: name,
            drops,
            opened,
            opened_vault,
            notices,
            chest,
            label: None,
            bench,
        }
    }
}
