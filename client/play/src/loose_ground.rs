//! 掉落物脚下的世界与表面材质映射。

use mw_mod_drops::{Field, MaterialDef, MaterialId};
use mw_player::{PlayerConfig, Surface};
use mw_world::fluid::drift;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};

/// 将 `mw-player` 的标准表面类别映射为共享稳定材质标识。
fn surface_material_id(surface: Surface) -> MaterialId {
    let key = match surface {
        Surface::Plain => "base:plain",
        Surface::Ice => "base:ice",
        Surface::Sand => "base:sand",
        Surface::Mud => "base:mud",
        Surface::Snow => "base:snow",
    };
    MaterialId(key.to_owned())
}

/// 按方块名和已冻结物理注册表映射到共享表面材质定义。
pub(crate) fn block_material_in(
    reg: &dyn BlockRegistry,
    block: Option<BlockId>,
    physics: &mw_physics::PhysicsRegistry,
) -> (MaterialId, MaterialDef) {
    let name = block
        .and_then(|id| reg.def(id))
        .map_or("", |d| d.name.as_str());
    let id = if let Some(mat) = physics.block_material(name) {
        mat.clone()
    } else {
        let surface = match name.strip_prefix("base:").unwrap_or(name) {
            "ice" | "pack_ice" | "blue_ice" => Surface::Ice,
            "sand" | "red_sand" | "gravel" => Surface::Sand,
            "clay" | "silt" => Surface::Mud,
            "snow" => Surface::Snow,
            _ => Surface::Plain,
        };
        surface_material_id(surface)
    };
    let def = if id.as_str() == mw_physics::DEFAULT_MATERIAL_ID {
        PlayerConfig::default().surface_material(&id)
    } else {
        physics.material_or_default(&id)
    };
    (id, def)
}

/// 脚下的世界：没加载的区块当作实心，物品不会掉进虚空。
pub(crate) struct Ground<'a> {
    pub(crate) world: &'a World,
    pub(crate) reg: &'a dyn BlockRegistry,
    pub(crate) physics: &'a mw_physics::PhysicsRegistry,
}

impl Ground<'_> {
    fn block(&self, c: [i32; 3]) -> Option<BlockId> {
        self.world.block(BlockPos::new(c[0], c[1], c[2]))
    }
}

impl Field for Ground<'_> {
    fn solid(&self, c: [i32; 3]) -> bool {
        self.block(c)
            .is_none_or(|b| self.reg.is_solid(b) && !self.reg.is_liquid(b))
    }

    fn wet(&self, c: [i32; 3]) -> bool {
        self.block(c).is_some_and(|b| self.reg.is_liquid(b))
    }

    fn flow(&self, c: [i32; 3]) -> [f32; 2] {
        drift(self.world, self.reg, BlockPos::new(c[0], c[1], c[2]))
    }

    fn material_id(&self, c: [i32; 3]) -> MaterialId {
        block_material_in(self.reg, self.block(c), self.physics).0
    }

    fn material(&self, c: [i32; 3]) -> MaterialDef {
        block_material_in(self.reg, self.block(c), self.physics).1
    }
}
