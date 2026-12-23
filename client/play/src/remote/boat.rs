//! 联机的载具：放、上、下、收只发命令，由服务端裁决；驾驶在本机算，服务端按乘坐者位置挪动。

use super::{RemoteCmd, Tell};
use crate::pack_dispatch::MELEE_COOLDOWN_MS;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};
use mw_transport::{item_of, BOAT_ITEM, CART_ITEM, MOUNT_HOST_KIND, SADDLE_ITEM};

/// 命令里的操作号，与服务端一致。
pub(crate) const PLACE: u8 = 0;
pub(crate) const BOARD: u8 = 1;
pub(crate) const LEAVE: u8 = 2;
pub(crate) const TAKE: u8 = 3;
pub(crate) const PLACE_CART: u8 = 4;
pub(crate) const SADDLE: u8 = 5;

impl VoxelGame {
    pub(crate) fn push_remote_boat(&mut self, op: u8, id: u64) {
        self.push_remote_use(RemoteCmd::Boat {
            op,
            id,
            pos_mm: [0; 3],
        });
    }

    /// 对着载具按键是上去或收起；手持船或矿车右键是放下，手持鞍对牲畜右键是上鞍。返回这次按键是否已有去处。
    pub(crate) fn pick_remote_boat(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let dir = self.player.look.direction().to_array();
        let actor = self
            .hit_actor(
                out.camera.eye.as_vec3().to_array(),
                dir,
                self.player.cfg.reach,
            )
            .filter(|h| out.target.is_none_or(|bt| bt.distance > h.distance));
        let holding = |item: &str| {
            survival.is_some_and(|s| {
                s.inv
                    .held()
                    .is_some_and(|h| s.items.get(h.item).key == item)
            })
        };
        if let Some(hit) = actor.as_ref().filter(|h| h.kind_name == MOUNT_HOST_KIND) {
            let saddle = input.use_pressed && holding(SADDLE_ITEM);
            if saddle {
                self.push_remote_boat(SADDLE, hit.id);
            }
            return saddle;
        }
        if let Some(hit) = actor.filter(|h| item_of(&h.kind_name).is_some()) {
            if input.use_pressed {
                self.board(hit.id);
                return true;
            }
            if input.attack_held && self.attack_cooldown_ms == 0 {
                self.push_remote_boat(TAKE, hit.id);
                self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
            }
            return false;
        }
        let held = survival.and_then(|s| {
            let key = s.items.get(s.inv.held()?.item).key.as_str();
            [BOAT_ITEM, CART_ITEM].into_iter().find(|&k| k == key)
        });
        let Some(item) = held.filter(|_| input.use_pressed) else {
            return false;
        };
        let Some(feet) = crate::vehicles::place_spot(self, item, out.camera.eye, out.target) else {
            return false;
        };
        let pos_mm = feet.to_array().map(|v| (v * 1000.0).round() as i32);
        self.push_remote_use(RemoteCmd::Boat {
            op: if item == CART_ITEM { PLACE_CART } else { PLACE },
            id: 0,
            pos_mm,
        });
        true
    }

    /// 命令被拒后撤掉本机先做了的事：重生重新允许按键，上船（别人先坐了、船没了）则下来。
    pub fn remote_refused(&mut self, tell: Tell) {
        match tell {
            Tell::Respawn => self.remote_respawn_refused(),
            Tell::Board if self.vehicles.riding.take().is_some() => self.player.set_seat(None),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
