//! 执行聊天框提交的东西：普通聊天、命令和错误提示。
//!
//! 命令只在这里碰游戏：位置和时间走 [`VoxelGame`]，背包和模式走 [`GameUi`]，
//! 叠加界面自己的状态（时钟、路标、地图、聊天记录）在 [`Overlay`] 里。

mod waypoints;

use super::Overlay;
use crate::{gameui::GameUi, survival::Mode};
use mw_chat::spec::allowed_specs;
use mw_chat::{Command, GameMode, Kind, Submitted};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use waypoints::{cell, tr_xyz};

impl Overlay {
    /// 处理聊天框提交的一行。
    pub fn submit(&mut self, what: Submitted, game: &mut VoxelGame, ui: &mut GameUi) {
        if self.net.is_some() {
            return;
        }
        match what {
            Submitted::Say(t) => {
                let who = tr("desk.exec.player");
                self.chat
                    .say(Kind::Player, format!("<{who}> {t}"), self.now)
            }
            Submitted::Invalid(e) => self.chat.say(Kind::Error, e, self.now),
            Submitted::Command(c) => self.run(c, game, ui),
        }
    }

    pub(super) fn say_ok(&mut self, text: impl Into<String>) {
        self.ok(text);
    }

    pub(super) fn say_fail(&mut self, text: impl Into<String>) {
        self.fail(text);
    }

    pub(super) fn ok(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::System, text, self.now);
    }

    pub(super) fn fail(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::Error, text, self.now);
    }

    fn run(&mut self, cmd: Command, game: &mut VoxelGame, ui: &mut GameUi) {
        let here = game.player().body.pos;
        let allowed = self.may_cheat(ui.mode() == Mode::Creative);
        if cmd.is_privileged() && !allowed {
            return self.fail(tr_args("desk.exec.need_cheats", &[("cmd", cmd.name())]));
        }
        match cmd {
            Command::Help(None) => {
                let names: Vec<String> = allowed_specs(allowed)
                    .map(|s| format!("/{}", s.name))
                    .collect();
                self.ok(tr_args(
                    "desk.exec.help_list",
                    &[("names", &names.join(" "))],
                ));
            }
            Command::Help(Some(name)) => {
                match mw_chat::spec::find(&name).filter(|s| allowed || !s.privileged) {
                    Some(s) => self.ok(format!("{}\n{}", s.usage_text(), s.help_text())),
                    None => self.fail(tr_args("desk.exec.help_unknown", &[("name", &name)])),
                }
            }
            Command::Gamemode(m) => {
                let mode = if m == GameMode::Creative {
                    Mode::Creative
                } else {
                    Mode::Survival
                };
                let mode_name = tr(mode.label_key());
                if ui.set_mode(mode) {
                    self.ok(tr_args("desk.exec.mode_set", &[("mode", &mode_name)]));
                } else {
                    self.ok(tr_args("desk.exec.mode_same", &[("mode", &mode_name)]));
                }
                let ok = self.may_cheat(ui.mode() == Mode::Creative);
                game.allow_flight(ok);
                game.set_sculpt_allowed(ok);
            }
            Command::Tp(t) => self.teleport(t, here, game),
            Command::SetHome => {
                let at = cell(here);
                if !self.waypoints_ready {
                    return self.fail(tr("desk.exec.sethome_broken"));
                }
                if let Err(e) = self.set_home(game, at) {
                    return self.fail(tr_args(
                        "desk.exec.sethome_fail",
                        &[("err", &e.to_string())],
                    ));
                }
                self.ok(tr_xyz("desk.exec.sethome_ok", at, &[]));
            }
            Command::Time(op) => self.time(op, game),
            Command::Weather(id) => self.weather(&id, game),
            Command::Give { item, count } => {
                if !self.may_cheat(ui.mode() == Mode::Creative) {
                    return self.fail(tr_args("desk.exec.need_cheats", &[("cmd", "give")]));
                }
                match ui.give(&item, count) {
                    Ok((got, name)) => {
                        let key = if got == count {
                            "desk.exec.give_ok"
                        } else {
                            "desk.exec.give_partial"
                        };
                        self.ok(tr_args(key, &[("got", &got.to_string()), ("name", &name)]))
                    }
                    Err(e) => self.fail(e),
                }
            }
            Command::SetBlock { at, block } => {
                let raw = [
                    at[0].resolve(here.x.floor()),
                    at[1].resolve(here.y.floor()),
                    at[2].resolve(here.z.floor()),
                ];
                let (Some(x), Some(y), Some(z)) = (
                    mw_world::floor_to_coord(raw[0]),
                    mw_world::floor_to_coord(raw[1]),
                    mw_world::floor_to_coord(raw[2]),
                ) else {
                    return self.fail(tr("play.setblock.out_of_range"));
                };
                let cell = glam::IVec3::new(x, y, z);
                match game.set_block_checked(cell, &block) {
                    Ok(name) => self.ok(tr_args(
                        "desk.exec.setblock_ok",
                        &[
                            ("x", &cell.x.to_string()),
                            ("y", &cell.y.to_string()),
                            ("z", &cell.z.to_string()),
                            ("name", &name),
                        ],
                    )),
                    Err(e) => self.fail(e),
                }
            }
            Command::Clear => {
                if !self.may_cheat(ui.mode() == Mode::Creative) {
                    return self.fail(tr_args("desk.exec.need_cheats", &[("cmd", "clear")]));
                }
                ui.clear_inventory();
                self.ok(tr("desk.exec.clear_ok"));
            }
            Command::Fly(want) => {
                let on = want.unwrap_or(!game.flying());
                game.allow_flight(self.may_cheat(ui.mode() == Mode::Creative));
                if game.set_flying(on) {
                    self.ok(tr(if on {
                        "desk.exec.fly_on"
                    } else {
                        "desk.exec.fly_off"
                    }));
                } else {
                    self.fail(tr("desk.exec.fly_denied"));
                }
            }
            Command::Speed(k) => {
                game.set_speed_scale(k);
                self.ok(tr_args("desk.exec.speed", &[("k", &k.to_string())]));
            }
            Command::Gravity(want) => {
                let old = game.set_old_gravity(want);
                self.ok(tr(if old {
                    "desk.exec.gravity_old"
                } else {
                    "desk.exec.gravity_new"
                }));
            }
            Command::TntSpeed(n) => {
                if !self.may_cheat(ui.mode() == Mode::Creative) {
                    return self.fail(tr_args("desk.exec.need_cheats", &[("cmd", "tntspeed")]));
                }
                game.set_blast_speed(n);
                self.ok(tr_args("desk.exec.tntspeed", &[("n", &n.to_string())]));
            }
            Command::Pos => {
                let c = cell(here);
                let yaw = game.player().look.yaw;
                self.ok(tr_args(
                    "desk.exec.pos",
                    &[
                        ("x", &format!("{:.1}", here.x)),
                        ("y", &format!("{:.1}", here.y)),
                        ("z", &format!("{:.1}", here.z)),
                        ("bx", &c[0].to_string()),
                        ("by", &c[1].to_string()),
                        ("bz", &c[2].to_string()),
                        ("facing", &super::hud::facing(yaw)),
                    ],
                ));
            }
            Command::Cheats(want) => {
                let on = want.unwrap_or(!self.cheats);
                self.set_cheats(on);
                let ok = self.may_cheat(ui.mode() == Mode::Creative);
                game.allow_flight(ok);
                game.set_sculpt_allowed(ok);
                self.ok(tr(if on {
                    "desk.exec.cheats_on"
                } else {
                    "desk.exec.cheats_off"
                }));
            }
            Command::Seed => {
                let seed = game.seed().to_string();
                let (version, preset) = game.generator();
                self.ok(tr_args(
                    "desk.exec.seed",
                    &[
                        ("seed", &seed),
                        ("version", &version.to_string()),
                        ("preset", preset),
                    ],
                ));
                self.clipboard = Some(seed);
            }
            Command::Map => self.map.open = !self.map.open,
            Command::Minimap(want) => {
                self.minimap = want.unwrap_or(!self.minimap);
                self.ok(tr(if self.minimap {
                    "desk.exec.minimap_on"
                } else {
                    "desk.exec.minimap_off"
                }));
            }
            Command::Waypoint(op) => self.waypoint(op, here),
            Command::Dock(n) => self.dock_command(n, ui.mode() == Mode::Creative, game),
            Command::Me(t) => {
                let who = tr("desk.exec.player");
                self.chat
                    .say(Kind::Action, format!("* {who} {t}"), self.now)
            }
            Command::ClearChat => self.chat.log.clear(),
            Command::Kill | Command::Heal(_) if !self.may_cheat(ui.mode() == Mode::Creative) => {
                self.fail(tr("desk.exec.need_cheats_any"))
            }
            Command::Kill => {
                game.apply_damage(mw_play::DamageSource::Command, u32::MAX);
            }
            Command::Heal(n) => {
                let healed = game.heal(n.unwrap_or(u32::MAX));
                self.ok(tr_args("desk.exec.heal", &[("n", &healed.to_string())]));
            }
            Command::Diet => self.diet_command(game),
            Command::Ring(op) => self.ring_command(op, game),
            Command::Vehicle(kind) => self.vehicle_command(kind, game),
            Command::Dim(name) => self.dim_command(name, game),
            Command::Edit(op) => self.edit_command(op, game, ui),
            Command::Boxlist { import, name } => self.boxlist_command(import, &name, game),
            Command::Forceload(op) => self.forceload_command(op, here, game),
            Command::Spawnpoint => {
                game.set_respawn(Some(here));
                self.ok(tr_args(
                    "desk.exec.spawnpoint",
                    &[
                        ("x", &format!("{:.0}", here.x)),
                        ("y", &format!("{:.0}", here.y)),
                        ("z", &format!("{:.0}", here.z)),
                    ],
                ));
            }
        }
    }
}
