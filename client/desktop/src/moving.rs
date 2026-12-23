//! 世界里每帧都在动的东西交给渲染器：掉落物、生物、载具、玩家，和机器的立体造型。

mod held_outline;

use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_anim::Animator;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::figure::{figure_meshes, FigureDraw, Person, Style, Walkers};
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::{Crowd, Viewpoint};
use mw_scene::voxel::{actor_mesh, drops, ChunkMesh};
use std::collections::BTreeMap;
use std::time::Instant;

/// 这一帧要画的玩家。
#[derive(Default)]
pub struct People {
    /// 画面里看得见的：别人，以及第三人称时的自己。
    pub seen: Vec<Person>,
    /// 第一人称时的自己：只投影子、进倒影。
    pub unseen: Option<Person>,
    /// 各人手里东西的键，按 [`Person::id`]，自己是 0。取手持模型用。
    pub holding: BTreeMap<u64, String>,
}

/// 外观。`MW_FIGURE=smith|ranger|suit` 换着看。
fn style() -> Style {
    static PICKED: std::sync::OnceLock<Style> = std::sync::OnceLock::new();
    *PICKED.get_or_init(|| {
        let name = std::env::var("MW_FIGURE").unwrap_or_default();
        let found = Style::ALL.into_iter().find(|s| s.key() == name);
        found.unwrap_or_default()
    })
}

/// 玩家的步子和拼网格。
#[derive(Default)]
pub struct Cast {
    walkers: Walkers,
    revision: u64,
    /// 手持物品的轮廓，和第一人称的手出自同一套模型。
    outline: held_outline::Outline,
}

impl Cast {
    /// 把玩家和 `others`（掉落物、生物等）一起交给渲染器。第一人称的自己另交，只投影子和进倒影。
    pub fn show(
        &mut self,
        gpu: &mut Renderer,
        game: &VoxelGame,
        people: &People,
        dt: f32,
        others: Vec<ChunkMesh>,
    ) {
        self.revision += 1;
        let all: Vec<Person> = people.seen.iter().chain(&people.unseen).copied().collect();
        let style = style();
        let mut draws: Vec<FigureDraw> = all
            .iter()
            .zip(self.walkers.update(dt, &all))
            .map(|(&person, pose)| game.figure_draw(person, pose, style))
            .collect();
        for draw in &mut draws {
            if matches!(draw.person.held, Some(drops::DropShape::Sprite { .. })) {
                let key = people.holding.get(&draw.person.id);
                draw.held_outline = key.map_or_else(Vec::new, |k| self.outline.of(k));
            }
        }
        let unseen = draws.split_off(people.seen.len());
        let meshes = actor_mesh::merge_dynamic(others, figure_meshes(&draws, self.revision));
        if let Some((voxels, device)) = gpu.voxels() {
            voxels.set_dynamic(device, &meshes);
            voxels.set_unseen(device, &figure_meshes(&unseen, self.revision));
        }
    }
}

/// 一局里会动的东西。
#[derive(Default)]
pub struct Moving {
    /// 机器造型的形状库，头一帧建好；材质包没有造型时为空。
    crowd: Option<Crowd>,
    built: bool,
    parts: PartFrame,
    revision: u64,
    /// 本帧的掉落物、生物和载具，等玩家拼好一起交。
    meshes: Vec<ChunkMesh>,
    /// 生物的步子和转头。
    animator: Animator,
    /// 玩家。
    cast: Cast,
    /// 这一帧的玩家名单，[`Moving::draw`] 之前填。
    pub people: People,
    /// 这一帧爆炸掀飞的碎块，[`Moving::draw`] 之前填。
    pub debris: Vec<ChunkMesh>,
    last: Option<Instant>,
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
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |was| now.duration_since(was).as_secs_f32());
        self.drops(game, actors, dt, frame.eye.as_vec3().to_array());
        let debris = std::mem::take(&mut self.debris);
        let meshes = actor_mesh::merge_dynamic(std::mem::take(&mut self.meshes), debris);
        self.cast.show(gpu, game, &self.people, dt, meshes);
        self.machines(gpu, game, frame);
    }

    /// 掉落物：方块用真实贴图的小方块，其他物品是图标做的薄片。生物是盒子拼的模型，按 [`Animator`] 迈步和转头。
    fn drops(&mut self, game: &VoxelGame, actors: &[ActorRenderInstance], dt: f32, eye: [f32; 3]) {
        self.revision += 1;
        let mut draws = game.actor_draws(actors);
        for (draw, anim) in draws
            .iter_mut()
            .zip(self.animator.update(dt, actors, Some(eye)))
        {
            draw.anim = anim;
        }
        let meshes = actor_mesh::merge_dynamic(
            drops::drop_meshes(&game.drop_instances(), self.revision),
            actor_mesh::actor_meshes(&draws, self.revision),
        );
        self.meshes = actor_mesh::merge_dynamic(meshes, game.vehicle_pieces(self.revision));
    }

    fn machines(&mut self, gpu: &mut Renderer, game: &mut VoxelGame, frame: &Frame<'_>) {
        if !self.built {
            (self.crowd, self.built) = (game.rig_crowd(), true);
        }
        let Some(crowd) = &mut self.crowd else {
            return;
        };
        let view = Viewpoint {
            eye: frame.eye.as_vec3(),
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
