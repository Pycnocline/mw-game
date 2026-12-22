//! 世界里每帧都在动的东西交给渲染器：掉落物、生物、载具，和机器的立体造型。

use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::{Crowd, Viewpoint};
use mw_scene::voxel::{actor_mesh, drops};

/// 一局里会动的东西。
#[derive(Default)]
pub struct Moving {
    /// 机器造型的形状库，头一帧建好；材质包没有造型时为空。
    crowd: Option<Crowd>,
    built: bool,
    parts: PartFrame,
    revision: u64,
}

impl Moving {
    /// 每帧调用一次，没有东西时清空上一帧的。
    pub fn draw(
        &mut self,
        gpu: &mut Renderer,
        game: &mut VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        self.drops(gpu, game, actors);
        self.machines(gpu, game, frame);
    }

    /// 掉落物：方块用真实贴图的小方块，其他物品是图标做的薄片。生物是简单的盒子模型。
    fn drops(&mut self, gpu: &mut Renderer, game: &VoxelGame, actors: &[ActorRenderInstance]) {
        self.revision += 1;
        let meshes = actor_mesh::merge_dynamic(
            drops::drop_meshes(&game.drop_instances(), self.revision),
            actor_mesh::actor_meshes(&game.actor_draws(actors), self.revision),
        );
        let meshes = actor_mesh::merge_dynamic(meshes, game.vehicle_pieces(self.revision));
        if let Some((voxels, device)) = gpu.voxels() {
            voxels.set_dynamic(device, &meshes);
        }
    }

    fn machines(&mut self, gpu: &mut Renderer, game: &mut VoxelGame, frame: &Frame<'_>) {
        if !self.built {
            (self.crowd, self.built) = (game.rig_crowd(), true);
        }
        let Some(crowd) = &mut self.crowd else {
            return;
        };
        let view = Viewpoint {
            eye: frame.eye,
            frustum: gpu.frustum(frame),
        };
        crowd.pose(&game.rig_stands_seen(&view), &view, &mut self.parts);
        if let Some((voxels, device)) = gpu.voxels() {
            if !voxels.has_part_shapes() {
                voxels.set_part_shapes(device, crowd.shapes());
            }
            voxels.set_parts(device, &self.parts);
        }
    }
}
