//! 手持载具右键：船放到视线上的水面或方块顶面，矿车放到点中的铁轨上。

use super::motion::Rails;
use super::{FrameInput, FrameOutput, Mode, Survival, Vec3, VoxelGame};
use mw_items::ItemStack;
use mw_player::{Hit, WorldView};
use mw_transport::{Boat, BoatParams, RailView, BOAT_ITEM, CART_ITEM};

/// 手持 `item` 时视线指着的放置点；那里放不下返回 `None`。矿车返回铁轨格的底面中心。
pub(crate) fn place_spot(
    game: &VoxelGame,
    item: &str,
    eye: Vec3,
    target: Option<Hit>,
) -> Option<Vec3> {
    if item == CART_ITEM {
        let cell = target?.cell;
        Rails(game).rail(glam::IVec3::new(cell.x, cell.y, cell.z))?;
        return Some(
            Vec3::new(cell.x as f32, cell.y as f32, cell.z as f32) + Vec3::new(0.5, 0.125, 0.5),
        );
    }
    let dir = game.player().look.direction().to_array();
    let water = crate::bucket_use::first_fluid(game, eye.to_array(), dir);
    let feet = match (water, target) {
        (Some((p, _)), _) => Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.75, p.z as f32 + 0.5),
        (None, Some(hit)) if hit.normal.y > 0 => {
            hit.adjacent().as_vec3() + Vec3::new(0.5, 0.0, 0.5)
        }
        _ => return None,
    };
    // 船身占的地方要空着。
    let shape = Boat::new(feet, 0.0).aabb(&BoatParams::default());
    let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
    (!mw_player::collide::any_solid(&view, &shape)).then_some(feet)
}

/// 本帧手持载具右键：单机直接放下，生存模式扣一件。
pub(crate) fn vehicle_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    if !input.use_pressed
        || out.opened.is_some()
        || out.chest.is_some()
        || out.bench
        || out.placed.is_some()
    {
        return;
    }
    let Some(key) = survival
        .inv
        .held()
        .map(|h| survival.items.get(h.item).key.clone())
        .filter(|k| k == BOAT_ITEM || k == CART_ITEM)
    else {
        return;
    };
    let Some(feet) = place_spot(game, &key, out.camera.eye, out.target) else {
        return;
    };
    let yaw = game.player().look.yaw;
    let spawned = if key == CART_ITEM {
        game.spawn_cart(feet.floor().as_ivec3(), yaw)
    } else {
        game.spawn_boat(feet, yaw)
    };
    if spawned.is_none() || survival.mode == Mode::Creative {
        return;
    }
    let slot = survival.inv.selected;
    if let Some(held) = survival.inv.inv.get(slot) {
        let left = (held.count > 1).then(|| ItemStack {
            count: held.count - 1,
            ..held
        });
        survival.inv.inv.set(slot, left);
    }
}
