//! 联机时服务端回执里的指令结果：改本地手感，用本地语言说一声。

use super::Overlay;
use mw_chat::{Cheat, Done, GameMode, Kind, RingCmd};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 回执是指令结果时处理掉并返回真；别的回执文字返回假，由调用方照原样显示。
    pub(crate) fn apply_done(&mut self, message: &str, game: &mut VoxelGame) -> bool {
        let Some(done) = Done::read(message) else {
            return false;
        };
        let text = match done {
            Done::Applied(cheat) => self.applied(cheat, game),
            Done::Seed {
                seed,
                version,
                preset,
            } => {
                self.clipboard = Some(seed.to_string());
                tr_args(
                    "desk.exec.seed",
                    &[
                        ("seed", &seed.to_string()),
                        ("version", &version.to_string()),
                        ("preset", &preset),
                    ],
                )
            }
            Done::RingCleared(n) => tr_args("desk.exec.ring_cleared", &[("count", &n.to_string())]),
            Done::Diet([bar, max, sat, g, p, m, d, variety]) => tr_args(
                "desk.exec.diet_status",
                &[
                    ("bar", &bar.to_string()),
                    ("max", &max.to_string()),
                    ("sat", &format!("{:.1}", sat as f32 / 1000.0)),
                    ("g", &g.to_string()),
                    ("p", &p.to_string()),
                    ("m", &m.to_string()),
                    ("d", &d.to_string()),
                    ("variety", &variety.to_string()),
                ],
            ),
        };
        self.say(Kind::System, text);
        true
    }

    fn applied(&mut self, cheat: Cheat, game: &mut VoxelGame) -> String {
        let at = |key: &str| {
            let pos = game.player().body.pos.floor().as_ivec3();
            let [x, y, z] = pos.to_array().map(|v| v.to_string());
            tr_args(key, &[("x", &x), ("y", &y), ("z", &z)])
        };
        match cheat {
            Cheat::Gamemode(m) => {
                if m == GameMode::Survival {
                    self.remote_fly = false;
                }
                let mode = match m {
                    GameMode::Survival => crate::survival::Mode::Survival,
                    GameMode::Creative => crate::survival::Mode::Creative,
                };
                tr_args("desk.exec.mode_set", &[("mode", &tr(mode.label_key()))])
            }
            Cheat::Fly(on) => {
                let on = on.unwrap_or(false);
                self.remote_fly = on;
                game.allow_flight(on);
                game.set_flying(on);
                tr(if on {
                    "desk.exec.fly_on"
                } else {
                    "desk.exec.fly_off"
                })
            }
            Cheat::Speed(k) => {
                game.set_speed_scale(k);
                tr_args("desk.exec.speed", &[("k", &k.to_string())])
            }
            Cheat::Gravity(old) => {
                let old = game.set_old_gravity(old);
                tr(if old {
                    "desk.exec.gravity_old"
                } else {
                    "desk.exec.gravity_new"
                })
            }
            Cheat::TntSpeed(n) => tr_args("desk.exec.tntspeed", &[("n", &n.to_string())]),
            Cheat::Clear => tr("desk.exec.clear_ok"),
            Cheat::Heal(n) => tr_args("desk.exec.heal", &[("n", &n.unwrap_or(0).to_string())]),
            Cheat::Spawnpoint => at("desk.exec.spawnpoint"),
            Cheat::SetHome => at("desk.exec.sethome_ok"),
            Cheat::Home | Cheat::Spawn => tr("desk.net.teleported"),
            Cheat::Cheats(on) => {
                let on = on.unwrap_or(false);
                if !on {
                    self.remote_fly = false;
                    game.allow_flight(false);
                    game.set_speed_scale(1.0);
                }
                tr(if on {
                    "desk.exec.cheats_on"
                } else {
                    "desk.exec.cheats_off"
                })
            }
            Cheat::Vehicle(kind) => tr_args("desk.exec.vehicle_built", &[("kind", kind)]),
            Cheat::Ring(RingCmd::Build) => tr("desk.exec.ring_built"),
            // 这几条的回执另有格式。
            Cheat::Seed | Cheat::Diet | Cheat::Ring(RingCmd::Clear) => String::new(),
        }
    }
}
