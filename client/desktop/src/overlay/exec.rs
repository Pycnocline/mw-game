//! 执行聊天框提交的东西：普通聊天、命令和错误提示。
//!
//! 命令只在这里碰游戏：位置和时间走 [`VoxelGame`]，背包和模式走 [`GameUi`]，
//! 叠加界面自己的状态（时钟、路标、地图、聊天记录）在 [`Overlay`] 里。

use super::Overlay;
use crate::{gameui::GameUi, survival::Mode};
use glam::Vec3;
use mw_chat::spec::allowed_specs;
use mw_chat::{Command, GameMode, Kind, Submitted, TpTarget, WaypointOp};
use mw_play::VoxelGame;

const PLAYER_NAME: &str = "玩家";

impl Overlay {
    /// 处理聊天框提交的一行。
    pub fn submit(&mut self, what: Submitted, game: &mut VoxelGame, ui: &mut GameUi) {
        match what {
            Submitted::Say(t) => {
                self.chat
                    .say(Kind::Player, format!("<{PLAYER_NAME}> {t}"), self.now)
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

    fn ok(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::System, text, self.now);
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.chat.say(Kind::Error, text, self.now);
    }

    fn run(&mut self, cmd: Command, game: &mut VoxelGame, ui: &mut GameUi) {
        let here = game.player().body.pos;
        let allowed = self.may_cheat(ui.mode() == Mode::Creative);
        if cmd.is_privileged() && !allowed {
            return self.fail(format!(
                "生存模式需要先 /cheats on 才能使用 /{}",
                cmd.name()
            ));
        }
        match cmd {
            Command::Help(None) => {
                let names: Vec<String> = allowed_specs(allowed)
                    .map(|s| format!("/{}", s.name))
                    .collect();
                self.ok(format!(
                    "可用命令：{}\n/help <命令> 查看用法",
                    names.join(" ")
                ));
            }
            Command::Help(Some(name)) => {
                match mw_chat::spec::find(&name).filter(|s| allowed || !s.privileged) {
                    Some(s) => self.ok(format!("{}\n{}", s.usage_text(), s.help_text())),
                    None => self.fail(format!("没有命令“{name}”")),
                }
            }
            Command::Gamemode(m) => {
                let mode = if m == GameMode::Creative {
                    Mode::Creative
                } else {
                    Mode::Survival
                };
                if ui.set_mode(mode) {
                    self.ok(format!("已切换为{}模式", mode.label()));
                } else {
                    self.ok(format!("已经是{}模式", mode.label()));
                }
                game.allow_flight(self.may_cheat(ui.mode() == Mode::Creative));
            }
            Command::Tp(t) => self.teleport(t, here, game),
            Command::SetHome => {
                let at = cell(here);
                if !self.waypoints_ready {
                    return self.fail("家与路标载入失败，请先修复存档");
                }
                if let Err(e) = super::home::set(self.world.as_deref(), at) {
                    return self.fail(format!("设置家失败，{e}"));
                }
                self.waypoints.home = Some(at);
                self.ok(format!("已把家设在 {} {} {}", at[0], at[1], at[2]));
            }
            Command::Time(op) => self.time(op, game),
            Command::Weather(id) => self.weather(&id, game),
            Command::Give { item, count } => {
                if !self.may_cheat(ui.mode() == Mode::Creative) {
                    return self.fail("生存模式需要先 /cheats on 才能使用 /give");
                }
                match ui.give(&item, count) {
                    Ok((got, name)) if got == count => self.ok(format!("已给你 {got} 个{name}")),
                    Ok((got, name)) => self.ok(format!("背包放不下，只给了 {got} 个{name}")),
                    Err(e) => self.fail(e),
                }
            }
            Command::SetBlock { at, block } => {
                let cell = glam::IVec3::new(
                    at[0].resolve(here.x.floor() as f64).floor() as i32,
                    at[1].resolve(here.y.floor() as f64).floor() as i32,
                    at[2].resolve(here.z.floor() as f64).floor() as i32,
                );
                match game.set_block_checked(cell, &block) {
                    Ok(name) => {
                        self.ok(format!("已在 {} {} {} 放置 {name}", cell.x, cell.y, cell.z))
                    }
                    Err(e) => self.fail(e),
                }
            }
            Command::Clear => {
                if !self.may_cheat(ui.mode() == Mode::Creative) {
                    return self.fail("生存模式需要先 /cheats on 才能使用 /clear");
                }
                ui.clear_inventory();
                self.ok("已清空背包");
            }
            Command::Fly(want) => {
                let on = want.unwrap_or(!game.flying());
                game.allow_flight(self.may_cheat(ui.mode() == Mode::Creative));
                if game.set_flying(on) {
                    self.ok(if on {
                        "飞行已开启"
                    } else {
                        "飞行已关闭"
                    });
                } else {
                    self.fail("生存模式需要先 /cheats on 才能飞行");
                }
            }
            Command::Speed(k) => {
                game.set_speed_scale(k);
                self.ok(format!("移动速度 ×{k}"));
            }
            Command::Pos => {
                let c = cell(here);
                let yaw = game.player().look.yaw;
                self.ok(format!(
                    "位置 {:.1} {:.1} {:.1}（方块 {} {} {}），朝{}",
                    here.x,
                    here.y,
                    here.z,
                    c[0],
                    c[1],
                    c[2],
                    super::hud::facing(yaw)
                ));
            }
            Command::Cheats(want) => {
                let on = want.unwrap_or(!self.cheats);
                self.set_cheats(on);
                game.allow_flight(self.may_cheat(ui.mode() == Mode::Creative));
                self.ok(if on {
                    "作弊已开启"
                } else {
                    "作弊已关闭"
                });
            }
            Command::Seed => {
                let seed = game.seed().to_string();
                let (version, preset) = game.generator();
                self.ok(format!(
                    "世界种子：{seed}（生成器版本 {version}，预设：{preset}，已复制）"
                ));
                self.clipboard = Some(seed);
            }
            Command::Map => self.map.open = !self.map.open,
            Command::Minimap(want) => {
                self.minimap = want.unwrap_or(!self.minimap);
                self.ok(if self.minimap {
                    "小地图已显示"
                } else {
                    "小地图已隐藏"
                });
            }
            Command::Waypoint(op) => self.waypoint(op, here),
            Command::Me(t) => self
                .chat
                .say(Kind::Action, format!("* {PLAYER_NAME} {t}"), self.now),
            Command::ClearChat => self.chat.log.clear(),
            Command::Kill | Command::Heal(_) if !self.may_cheat(ui.mode() == Mode::Creative) => {
                self.fail("生存模式需要先 /cheats on 才能使用这条命令")
            }
            Command::Kill => {
                game.apply_damage(mw_play::DamageSource::Command, u32::MAX);
            }
            Command::Heal(n) => {
                let healed = game.heal(n.unwrap_or(u32::MAX));
                self.ok(format!("回复了 {healed} 点生命"));
            }
            Command::Diet(level) => self.diet_command(level, game, ui),
            Command::Spawnpoint => {
                game.set_respawn(Some(here));
                self.ok(format!(
                    "重生点已设为 {:.0} {:.0} {:.0}",
                    here.x, here.y, here.z
                ));
            }
        }
    }

    fn teleport(&mut self, target: TpTarget, here: Vec3, game: &mut VoxelGame) {
        let dest = match target {
            TpTarget::Coords([x, y, z]) => Some(Vec3::new(
                x.resolve(here.x as f64) as f32,
                y.resolve(here.y as f64) as f32,
                z.resolve(here.z as f64) as f32,
            )),
            TpTarget::Spawn => Some(game.spawn()),
            TpTarget::Home => match self.waypoints.home {
                Some(h) => Some(stand(h)),
                None => {
                    self.fail("还没有设置家，先用 /sethome");
                    None
                }
            },
            TpTarget::Waypoint(name) => match self.waypoints.find(&name) {
                Some(w) => Some(stand(w.pos)),
                None => {
                    self.fail(format!("没有叫“{name}”的路标"));
                    None
                }
            },
        };
        let Some(d) = dest else { return };
        if !(d.x.abs() < 3e7 && d.z.abs() < 3e7 && d.y.abs() < 1e5) {
            return self.fail("坐标太远了");
        }
        game.teleport(d);
        self.ok(format!("已传送到 {:.1} {:.1} {:.1}", d.x, d.y, d.z));
    }

    fn waypoint(&mut self, op: WaypointOp, here: Vec3) {
        match op {
            WaypointOp::Add(name) => {
                let at = cell(here);
                if self.waypoints.add(&name, at) {
                    self.save_waypoints();
                    self.ok(format!(
                        "已添加路标 {}（{} {} {}）",
                        name.trim(),
                        at[0],
                        at[1],
                        at[2]
                    ));
                } else {
                    self.fail("路标名不能为空");
                }
            }
            WaypointOp::Remove(name) => {
                if self.waypoints.remove(&name) {
                    self.save_waypoints();
                    self.ok(format!("已删除路标 {name}"));
                } else {
                    self.fail(format!("没有叫“{name}”的路标"));
                }
            }
            WaypointOp::List => {
                if self.waypoints.list().is_empty() {
                    return self.ok("还没有路标，用 /waypoint add 名字 添加");
                }
                let rows: Vec<String> = self
                    .waypoints
                    .list()
                    .iter()
                    .map(|w| format!("{}：{} {} {}", w.name, w.pos[0], w.pos[1], w.pos[2]))
                    .collect();
                self.ok(rows.join("\n"));
            }
        }
    }
}

fn cell(p: Vec3) -> [i32; 3] {
    [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32]
}

/// 站在这一格正中。
fn stand(c: [i32; 3]) -> Vec3 {
    Vec3::new(c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5)
}
