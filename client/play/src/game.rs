use crate::blocks::Hotbar;
use crate::industry::Industry;
use glam::{IVec3, Vec3};
use mw_machine::Dropped;
use mw_player::{Camera, FrameInput, Hit, MiningEvent, Player, PlayerConfig, UseAction, WorldView};
use mw_scene::voxel::{slots::TextureSlots, world_mesh::block_slots, ChunkMesh};
use mw_stream::{ChunkStreamer, StreamConfig, StreamStats};
use mw_world::{register_machine_blocks, BlockPos, BlockRegistry, GreedyMesher, Registry, AIR};
use mw_worldgen::guarantee::GuaranteePreset;
use mw_worldgen::{new_world, Palette, SpawnPreset};
use std::sync::Arc;

/// 一帧的结果，交给渲染器和界面。
pub struct FrameOutput {
    pub camera: Camera,
    pub meshes: Vec<ChunkMesh>,
    pub removed: Vec<[i32; 3]>,
    pub target: Option<Hit>,
    pub mining: MiningEvent,
    /// 手持的方块，快捷栏当前格。
    pub holding: String,
    /// 本帧拆掉的机器还出的物品，交给背包。
    pub drops: Vec<Dropped>,
    /// 本帧右键打开的机器位置，交给机器界面。
    pub opened: Option<BlockPos>,
}

pub struct VoxelGame {
    streamer: ChunkStreamer,
    registry: Arc<Registry>,
    player: Player,
    hotbar: Hotbar,
    slots: Arc<TextureSlots>,
    industry: Industry,
}

fn pos(c: IVec3) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

impl VoxelGame {
    /// 新开一局。出生点由生成器搜索，玩家站在出生点的地面上。
    pub fn new(seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        let mut registry = Registry::new();
        let palette = Palette::register(&mut registry)?;
        register_machine_blocks(&mut registry)?;
        let world = new_world(
            seed,
            palette,
            &SpawnPreset::default(),
            &GuaranteePreset::default(),
        )
        .map_err(|e| format!("找不到合适的出生点（试了 {} 个候选）", e.candidates))?;
        let spawn = world.spawn;
        let registry = Arc::new(registry);
        let hotbar = Hotbar::resolve(&*registry)?;
        let industry = Industry::new(&*registry)?;
        let player = Player::new(
            Vec3::new(
                spawn.x as f32 + 0.5,
                spawn.y as f32 + 1.0,
                spawn.z as f32 + 0.5,
            ),
            PlayerConfig::default(),
        );
        let slots = Arc::new(TextureSlots::from_blocks(&block_slots(&*registry))?);
        let mapper = slots.clone();
        let streamer = ChunkStreamer::new(
            Arc::new(world.gen),
            registry.clone(),
            Arc::new(GreedyMesher),
            cfg,
        )
        .with_slots(Arc::new(move |id| mapper.slot(id)));
        Ok(Self {
            streamer,
            registry,
            player,
            hotbar,
            slots,
            industry,
        })
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 可见方块和各面的驻留槽位，交给材质包生成纹理数组。
    pub fn tile_blocks(&self) -> Vec<(String, [u16; 6])> {
        self.slots.blocks(&block_slots(&*self.registry))
    }

    pub fn stats(&self) -> StreamStats {
        self.streamer.stats()
    }

    /// 世界里的机器。界面、存档借它读写机器库存。
    pub fn industry(&mut self) -> &mut Industry {
        &mut self.industry
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    /// 推进一帧：玩家按输入移动，区块按眼位流式加载，编辑写回世界。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        let mut input = *input;
        let held = self.hotbar.blocks[self.player.hotbar.selected()];
        input.holds_block = true;
        let out = {
            let view = WorldView::new(self.streamer.world(), &*self.registry);
            self.player.update(&view, &input, dt)
        };
        if let MiningEvent::Break(cell) = out.mining {
            self.streamer.world_mut().set_block(pos(cell), AIR);
        }
        if let Some(UseAction::Place(cell)) = out.action {
            self.streamer.world_mut().set_block(pos(cell), held);
        }
        let mut opened = None;
        if let Some(UseAction::Use(cell)) = out.action {
            opened = Some(pos(cell)).filter(|&p| self.industry.is_machine(p));
        }
        let eye = out.camera.eye;
        let update = self.streamer.update(BlockPos::new(
            eye.x.floor() as i32,
            eye.y.floor() as i32,
            eye.z.floor() as i32,
        ));
        let events = self.streamer.world_mut().drain_events();
        let drops = self.industry.apply(self.streamer.world(), &events);
        self.industry.tick(self.streamer.world(), dt);
        let name = self
            .registry
            .def(held)
            .map_or_else(String::new, |d| d.name.clone());
        FrameOutput {
            camera: out.camera,
            meshes: update.meshes,
            removed: update.removed,
            target: out.target,
            mining: out.mining,
            holding: name,
            drops,
            opened,
        }
    }
}
