//! 玩家形象要的贴图槽、光照和手持物。造型与动作在 `mw_scene::voxel::figure`。

use crate::game::VoxelGame;
use mw_scene::voxel::drops::DropShape;
use mw_scene::voxel::figure::{FigureDraw, Person, Pose, Style, TILE_NAMES};
use mw_world::BlockPos;

impl VoxelGame {
    /// 本机玩家此刻的样子。`acting`：正在挖或打。联机时的其他玩家另由宿主拼。
    pub fn own_person(&self, acting: bool) -> Person {
        let player = self.player();
        let body = &player.body;
        // 站姿含上下环时的平滑转身。
        let stance = self.stance();
        Person {
            turn: stance.turn,
            pace: Some(stance.pace),
            grounded: Some(body.on_ground),
            swimming: body.in_liquid && !body.on_ground,
            flying: body.flying,
            crouching: body.crouching,
            seated: self.riding().is_some(),
            pitch: stance.pitch,
            acting,
            held: self.holding().map(|key| self.held_shape_of(key)),
            ..Person::standing(0, stance.feet.as_vec3(), stance.yaw)
        }
    }

    /// 本机手里东西的键（如 `base:wooden_pickaxe`），宿主按它取模型。
    pub fn holding(&self) -> Option<&str> {
        self.in_hand.as_deref()
    }

    /// 物品 `key`（带 `base:`）拿在手里画什么：方块是小方块，别的是图标薄片。
    pub fn held_shape_of(&self, key: &str) -> DropShape {
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        match blocks.get(key) {
            Some(tiles) => DropShape::Cube { tiles: *tiles },
            None => DropShape::Sprite {
                tile: self.icon_slot(key),
            },
        }
    }

    /// 补上贴图槽和所在位置的光。材质包没有这套外观的贴图时用缺省格。
    pub fn figure_draw(&self, person: Person, pose: Pose, style: Style) -> FigureDraw {
        let tiles = std::array::from_fn(|i| {
            let key = format!("base:player_{}_{}", style.key(), TILE_NAMES[i]);
            self.icon_slot(&key)
        });
        let chest = person.feet + person.turn * glam::Vec3::Y * 1.2;
        let light = self.dim.spaces.ring_light(chest).unwrap_or_else(|| {
            let at = chest.floor().as_ivec3();
            let world = self.dim.streamer.world();
            world.light_or_sky(BlockPos::new(at.x, at.y, at.z), self.registry())
        });
        FigureDraw {
            person,
            pose,
            style,
            tiles,
            block_light: light.block * 17,
            sky_light: light.sky * 17,
            held_outline: Vec::new(),
        }
    }
}
