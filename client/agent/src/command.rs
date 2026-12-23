//! 斜杠命令执行：`agent.command`，复用 `mw-chat` 解析。

use crate::query::err;
use crate::session::Session;
use glam::Vec3;
use mw_chat::{Command, GameMode, TimeOp, TpTarget};
use mw_items::ItemStack;
use mw_play::Mode;
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};

/// 执行一条斜杠命令并返回输出行。
pub fn handle(s: &mut Session, req: &Value) -> Value {
    let Some(text) = req.get("text").and_then(Value::as_str) else {
        return err("缺少 text 字符串参数");
    };
    let text = text.trim();
    if text.is_empty() {
        return err("命令文本不能为空");
    }
    let normalized = if text.starts_with('/') {
        text.to_owned()
    } else {
        format!("/{text}")
    };
    let lines = match mw_chat::parse(&normalized) {
        Err(e) => return err(&e),
        Ok(cmd) => match exec(s, cmd) {
            Ok(out) => out,
            Err(e) => return err(&e),
        },
    };
    let t_ms = s.game.clock_ms();
    for line in &lines {
        s.events.push(t_ms, "chat", line.clone());
    }
    json!({"ok": true, "lines": lines})
}

fn exec(s: &mut Session, cmd: Command) -> Result<Vec<String>, String> {
    let here = s.game.player().body.pos;
    match cmd {
        Command::Help(_) => Ok(vec![
            "无头宿主支持：/help /gamemode /tp /time /weather /give /clear /setblock /fly /pos /seed /heal /kill /diet /gravity /spawnpoint /cheats".to_owned(),
        ]),
        Command::Gamemode(m) => {
            s.mode = match m {
                GameMode::Creative => Mode::Creative,
                GameMode::Survival => Mode::Survival,
            };
            s.game.allow_flight(s.mode == Mode::Creative);
            let name = match s.mode {
                Mode::Creative => "创造",
                Mode::Survival => "生存",
            };
            Ok(vec![format!("已切换到{name}模式")])
        }
        Command::Tp(TpTarget::Coords(c)) => {
            let dest = Vec3::new(
                c[0].resolve(f64::from(here.x)) as f32,
                c[1].resolve(f64::from(here.y)) as f32,
                c[2].resolve(f64::from(here.z)) as f32,
            );
            s.game.teleport(dest);
            s.await_ground();
            Ok(vec![format!("已传送到 {:.2} {:.2} {:.2}", dest.x, dest.y, dest.z)])
        }
        Command::Tp(TpTarget::Spawn) => {
            let dest = s.game.spawn();
            s.game.teleport(dest);
            s.await_ground();
            Ok(vec![format!("已回到出生点 {:.2} {:.2} {:.2}", dest.x, dest.y, dest.z)])
        }
        Command::Tp(_) => Err("无头宿主暂不支持传送到路标或回家点".to_owned()),
        Command::Time(TimeOp::Query) => {
            let env = s.game.environment_view();
            Ok(vec![format!("第 {} 天，相位 {} ms", env.day_index, env.phase_ms)])
        }
        Command::Time(TimeOp::Set(v)) => {
            s.game.set_time_hours(v.0);
            Ok(vec![format!("已将时间设为 {:.1} 时", v.0)])
        }
        Command::Time(TimeOp::Add(d)) => {
            s.game.add_time_hours(d);
            Ok(vec![format!("已将时间推进 {:.1} 时", d)])
        }
        Command::Time(TimeOp::Freeze(on)) => {
            s.game.set_time_frozen(on);
            Ok(vec![if on { "已冻结昼夜时间" } else { "已恢复昼夜时间" }.to_owned()])
        }
        Command::Weather(id) => {
            let applied = s.game.set_weather(&id)?;
            Ok(vec![format!("已切换天气为 {applied}")])
        }
        Command::Give { item, count } => {
            let short = item.strip_prefix("base:").unwrap_or(&item);
            let id = s
                .items
                .id(short)
                .ok_or_else(|| format!("没有物品：{item}"))?;
            let left = s
                .inv
                .give(&s.items, ItemStack::new(id, count))
                .map_or(0, |st| st.count);
            let got = count.saturating_sub(left);
            Ok(vec![format!("已给予 {short} × {got}")])
        }
        Command::Clear => {
            for slot in 0..s.inv.inv.slots().len() {
                s.inv.inv.set(slot, None);
            }
            s.inv.cursor.0 = None;
            Ok(vec!["已清空背包".to_owned()])
        }
        Command::SetBlock { at, block } => {
            let pos = BlockPos::new(
                at[0].resolve(f64::from(here.x.floor())).floor() as i32,
                at[1].resolve(f64::from(here.y.floor())).floor() as i32,
                at[2].resolve(f64::from(here.z.floor())).floor() as i32,
            );
            let full = if block.contains(':') {
                block.clone()
            } else {
                format!("base:{block}")
            };
            let id = s
                .game
                .registry()
                .lookup(&full)
                .ok_or_else(|| format!("没有方块：{full}"))?;
            s.game
                .set_block(pos, id)
                .ok_or_else(|| format!("目标区块尚未载入：({}, {}, {})", pos.x, pos.y, pos.z))?;
            Ok(vec![format!("已设置 ({}, {}, {}) 为 {full}", pos.x, pos.y, pos.z)])
        }
        Command::Fly(opt) => {
            let next = opt.unwrap_or(!s.game.flying());
            if next {
                s.game.allow_flight(true);
            }
            s.game.set_flying(next);
            Ok(vec![if s.game.flying() { "已开启飞行" } else { "已关闭飞行" }.to_owned()])
        }
        Command::Pos => Ok(vec![format!("{:.2} {:.2} {:.2}", here.x, here.y, here.z)]),
        Command::Seed => Ok(vec![format!("种子：{}", s.game.seed())]),
        Command::Heal(n) => {
            let amount = n.unwrap_or(1000);
            let got = s.game.heal(amount);
            Ok(vec![format!("已恢复生命 {got}")])
        }
        Command::Kill => {
            s.game
                .apply_damage(mw_play::DamageSource::Command, u32::MAX);
            Ok(vec!["已执行击杀".to_owned()])
        }
        Command::Diet(_) => {
            let h = s.game.hunger_view();
            Ok(vec![format!(
                "饱食 {}/{}，饱和 {:.1}（统一标准双层饱食）",
                h.bar,
                h.max,
                h.saturation as f32 / 1000.0
            )])
        }
        Command::Gravity(want) => {
            let old = s.game.set_old_gravity(want);
            Ok(vec![format!("重力已切换为 {} m/s²", if old { 32 } else { 20 })])
        }
        Command::Spawnpoint => {
            s.game.set_respawn(Some(here));
            Ok(vec![format!(
                "已设置重生点 {:.2} {:.2} {:.2}",
                here.x, here.y, here.z
            )])
        }
        Command::Cheats(want) => {
            let on = want.unwrap_or(true);
            s.game.allow_flight(on || s.mode == Mode::Creative);
            Ok(vec![if on {
                "已允许作弊操作"
            } else {
                "已关闭作弊提示"
            }
            .to_owned()])
        }
        other => Err(format!("无头宿主暂不支持命令：/{}", other.name())),
    }
}
