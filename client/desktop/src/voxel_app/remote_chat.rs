//! 远端联机模式下的聊天与斜杠命令转发：所有聊天和服务端命令经 [`mw_net::NetSession`] 发往服务端，
//! 绝不走本地 `Overlay::submit` 分支或产生本地副作用。

use super::Play;
use mw_chat::{Command, Coord, Kind, Submitted, TimeOp, TpTarget, WaypointOp};
use mw_net::{ChatKind, PlayerId, SessionEvent};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockRegistry;

impl Play {
    /// 聊天框每次打开时装一次补全用的名字，换语言后跟着换。
    pub(super) fn load_chat_names(&mut self) {
        self.overlay.chat.names = mw_chat::Names {
            items: mw_ui::i18n::item_names(self.vui.ui.items()),
            blocks: self.game.block_names(),
        };
    }

    /// 将聊天框排队的联机领地命令（`/team`、`/claim`、`/unclaim`）经服务端命令通道原样发出。
    pub(super) fn forward_remote_claims(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        for line in self.overlay.take_remote_claims() {
            session.send_server_command(line);
        }
    }

    /// 远端模式（`self.net.is_some()`）下处理聊天框提交内容。
    pub(crate) fn submit_remote(&mut self, what: Submitted) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        match what {
            Submitted::Say(text) => session.send_chat(text),
            Submitted::Invalid(err) => self.overlay.say(Kind::Error, err),
            Submitted::Command(cmd) => match cmd {
                Command::Me(text) => session.send_chat_with_kind(ChatKind::Action, text),
                Command::ClearChat => self.overlay.chat.log.clear(),
                Command::Map => self.overlay.map.open = !self.overlay.map.open,
                Command::Minimap(want) => {
                    self.overlay.minimap = want.unwrap_or(!self.overlay.minimap);
                    let key = if self.overlay.minimap {
                        "desk.exec.minimap_on"
                    } else {
                        "desk.exec.minimap_off"
                    };
                    self.overlay.say(Kind::System, tr(key));
                }
                Command::SetBlock { at, block } => {
                    let here = self.game.player().body.pos;
                    let x = at[0].resolve(here.x.floor() as f64).floor() as i32;
                    let y = at[1].resolve(here.y.floor() as f64).floor() as i32;
                    let z = at[2].resolve(here.z.floor() as f64).floor() as i32;
                    match self.game.find_block(&block) {
                        Ok(id) => {
                            let def = self.game.registry().def(id);
                            let name = def.map_or("base:air", |d| d.name.as_str());
                            session.send_server_command(format!("/setblock {x} {y} {z} {name}"));
                        }
                        Err(why) => self.overlay.say(Kind::Error, why),
                    }
                }
                Command::Give { item, count } => {
                    // 中文名和简写在本地换成标准名再发，服务端只认标准名。
                    match self.vui.ui.find_item(&item) {
                        Ok(id) => {
                            let key = &self.vui.ui.items().get(id).key;
                            let name = mw_chat::names::standard_name(key);
                            session.send_server_command(format!("/give {name} {count}"));
                        }
                        Err(why) => self.overlay.say(Kind::Error, why),
                    }
                }
                Command::Tp(TpTarget::Coords([Coord::Abs(x), Coord::Abs(y), Coord::Abs(z)])) => {
                    session.send_server_command(format!("/tp {x} {y} {z}"));
                }
                Command::Tp(TpTarget::Coords(_)) => {
                    self.overlay.say(Kind::Error, tr("desk.net.tp_absolute"));
                }
                Command::Time(op) => {
                    let line = match op {
                        TimeOp::Set(t) => format!("/time set {}", t.0),
                        TimeOp::Add(d) => format!("/time add {d}"),
                        TimeOp::Query => "/time query".to_owned(),
                        TimeOp::Freeze(on) => {
                            format!("/time freeze {}", if on { "on" } else { "off" })
                        }
                    };
                    session.send_server_command(line);
                }
                Command::Weather(id) => {
                    session.send_server_command(format!("/weather {id}"));
                }
                Command::Waypoint(op) => {
                    let line = match op {
                        WaypointOp::Add(name) => format!("/waypoint add {name}"),
                        WaypointOp::Remove(name) => format!("/waypoint remove {name}"),
                        WaypointOp::List => "/waypoint list".to_owned(),
                    };
                    session.send_server_command(line);
                }
                Command::Help(_) => {
                    self.overlay.say(Kind::System, tr("desk.net.cmd_help"));
                }
                other => {
                    self.overlay.say(
                        Kind::Error,
                        tr_args("desk.net.cmd_unsupported", &[("cmd", other.name())]),
                    );
                }
            },
        }
    }

    /// 处理后台联机线程收到的聊天广播、聊天错误和服务端命令回执事件。
    pub(super) fn handle_remote_chat_event(&mut self, ev: SessionEvent) {
        match ev {
            SessionEvent::ChatMessage {
                sender, kind, text, ..
            } => self.display_remote_chat(sender, kind, text),
            SessionEvent::ChatErr { error } => {
                self.overlay.say(
                    Kind::Error,
                    tr_args("desk.net.chat_err", &[("error", &error)]),
                );
            }
            SessionEvent::ServerCommandResult { ok, message, .. } => {
                let kind = if ok { Kind::System } else { Kind::Error };
                self.overlay.say(kind, message.clone());
                self.push_notice(tr_args("desk.net.cmd_err", &[("error", &message)]));
            }
            _ => {}
        }
    }

    fn display_remote_chat(&mut self, sender: PlayerId, kind: ChatKind, text: String) {
        match kind {
            ChatKind::Say => {
                let line = tr_args(
                    "desk.net.chat_line",
                    &[("id", &sender.0.to_string()), ("text", &text)],
                );
                self.overlay.say(Kind::Player, line);
            }
            ChatKind::Action => {
                let line = tr_args(
                    "desk.net.chat_action",
                    &[("id", &sender.0.to_string()), ("text", &text)],
                );
                self.overlay.say(Kind::Action, line);
            }
            ChatKind::System => self.overlay.say(Kind::System, text),
        }
    }
}
