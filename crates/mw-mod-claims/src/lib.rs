//! 领地、队伍和个人回家点。操作者从底座命令身份提取，载荷中的编号只作为受邀对象。
//!
//! `team 名称`、`invite 玩家 guest|member`、`tier 玩家 guest|member`、`remove 玩家`、
//! `claim 区块x 区块z`、`unclaim 区块x 区块z` 维护队伍和权限。
//! 本地旧档由宿主提交一次 `home_import x y z`，只有没有个人家的玩家可导入。
//! 后续使用 `home_set x y z`、`home` 和 `damage`。世界出生点留在宿主，禁止从该域推导。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod manifest;
pub use manifest::MANIFEST;
mod home;
pub use home::{parse_legacy_home, sync_local_home, LOCAL_PLAYER};
mod host;
pub use host::{ClaimsHost, STATE_DOMAIN};
pub use mw_claims::{
    Action, ClaimRect, Col, HomeEvent, Homes, PlayerId, Registry, Tier, HOME_WARMUP_MS,
};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 领地模块的命令、快照与持久化标识。
pub const CLAIMS_ID: &str = "base:claims";

/// 创建空的队伍、领地和个人回家点集合。
pub struct ClaimsModule;
impl Module for ClaimsModule {
    fn id(&self) -> &'static str {
        CLAIMS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("block");
        b.registry().ids(
            "block",
            ["base:home_anchor", "base:claim_boundary"].map(str::to_owned),
        )?;
        b.system(Claims::default())
    }
}

/// 旧单人存档的可选回家点转换。没有设置过家的玩家不产生迁移命令。
pub fn legacy_home(home: Option<BlockPos>) -> Option<Vec<u8>> {
    let p = home?;
    Some(format!("home_import {} {} {}", p.x, p.y, p.z).into_bytes())
}

/// 传送已经完成，宿主按玩家与完成时刻去重。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrived {
    /// 回家玩家。
    pub player: PlayerId,
    /// 目的地方块。
    pub destination: BlockPos,
    /// 完成时刻。
    pub at_ms: u64,
}

/// 可用于宿主权限检查的只读副本，包含全部玩家和领地。
#[derive(Debug)]
pub struct ClaimsSnapshot {
    /// 通过此对象的 check 查询权限，无须在客户端重写规则。
    pub permissions: Registry,
    /// 各玩家的个人回家点和进行中的传送截止时间。
    pub homes: BTreeMap<PlayerId, (BlockPos, Option<u64>)>,
    /// 最后一次完成的传送，便于宿主错过阶段事件后对账。
    pub arrivals: BTreeMap<PlayerId, Arrived>,
    /// 当前冷却时间由该规则对象按宿主时间查询。
    pub cooldown: Homes,
}

#[derive(Default)]
struct Claims {
    permissions: Registry,
    homes: Homes,
    // 只用于显示和调度的索引，实际传送与冷却由 Homes 决定。
    index: BTreeMap<PlayerId, (BlockPos, Option<u64>)>,
    arrivals: BTreeMap<PlayerId, Arrived>,
}
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数字无效".into())
}
fn reason(e: impl std::fmt::Debug) -> String {
    format!("领地操作失败 {e:?}")
}

impl Claims {
    fn next(&self) -> Wake {
        self.index
            .values()
            .filter_map(|(_, due)| *due)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
}

impl System for Claims {
    type Snapshot = ClaimsSnapshot;
    fn name(&self) -> &'static str {
        CLAIMS_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:land_permissions", "base:personal_home"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.next())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for (&player, (_, due)) in &mut self.index {
            if let Some(at_ms) = due.filter(|&t| t <= ctx.now_ms()) {
                if let HomeEvent::Teleport(destination) = self.homes.poll(player, ctx.now_ms()) {
                    let event = Arrived {
                        player,
                        destination,
                        at_ms,
                    };
                    self.arrivals.insert(player, event);
                    ctx.emit(event);
                }
                *due = None;
                ctx.changed();
            }
        }
        self.next()
    }

    fn command_as(&mut self, player: u64, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(bytes)
            .map_err(|_| "命令编码无效")?
            .split_ascii_whitespace()
            .collect();
        match args.as_slice() {
            ["team", name] if name.len() <= 96 => {
                return Ok(self
                    .permissions
                    .create_team(player, name)
                    .map_err(reason)?
                    .to_le_bytes()
                    .to_vec())
            }
            [op @ ("invite" | "tier"), who, level] => {
                let t = match *level {
                    "guest" => Tier::Guest,
                    "member" => Tier::Member,
                    _ => return Err("未知身份".into()),
                };
                if *op == "invite" {
                    self.permissions.invite(player, num(who)?, t)
                } else {
                    self.permissions.set_tier(player, num(who)?, t)
                }
                .map_err(reason)?;
            }
            ["remove", who] => self.permissions.remove(player, num(who)?).map_err(reason)?,
            ["public", state] => {
                let on = match *state {
                    "on" | "true" => true,
                    "off" | "false" => false,
                    _ => return Err("领地公开选项只接受 on 或 off".into()),
                };
                let team = self.permissions.team_of(player).ok_or("尚未加入队伍")?;
                let mut flags = self.permissions.flags(team).ok_or("队伍不存在")?;
                flags.public = on;
                self.permissions.set_flags(player, flags).map_err(reason)?;
            }
            [op @ ("claim" | "unclaim"), x, z] => {
                let c = Col {
                    x: num(x)?,
                    z: num(z)?,
                };
                if *op == "claim" {
                    self.permissions.claim(player, c)
                } else {
                    self.permissions.unclaim(player, c)
                }
                .map_err(reason)?;
            }
            [op @ ("home_set" | "home_import"), x, y, z] => {
                let pos = BlockPos::new(num(x)?, num(y)?, num(z)?);
                if *op == "home_import" && self.index.contains_key(&player) {
                    return Err("不能覆盖已有回家点".into());
                }
                self.homes.set_home(player, pos);
                self.index.insert(player, (pos, None));
            }
            ["home"] => {
                let index = self.index.get_mut(&player).ok_or("尚未设置家")?;
                self.homes.begin(player, now).map_err(reason)?;
                index.1 = Some(now + HOME_WARMUP_MS);
            }
            ["damage"] => {
                let index = self.index.get_mut(&player).ok_or("尚未设置家")?;
                self.homes.on_damage(player);
                index.1 = None;
            }
            _ => return Err("领地指令无效".into()),
        }
        Ok(Vec::new())
    }

    fn snapshot(&self) -> ClaimsSnapshot {
        ClaimsSnapshot {
            permissions: Registry::from_bytes(&self.permissions.to_bytes())
                .expect("规则库自身编码"),
            cooldown: Homes::from_bytes(&self.homes.to_bytes()).expect("规则库自身编码"),
            homes: self.index.clone(),
            arrivals: self.arrivals.clone(),
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&self.permissions.to_bytes())
            .bytes(&self.homes.to_bytes())
            .u32(self.index.len() as u32);
        for (&id, (p, due)) in &self.index {
            w.u64(id).i32(p.x).i32(p.y).i32(p.z).u64(due.unwrap_or(0));
        }
        w.u32(self.arrivals.len() as u32);
        for event in self.arrivals.values() {
            let p = event.destination;
            w.u64(event.player)
                .u64(event.at_ms)
                .i32(p.x)
                .i32(p.y)
                .i32(p.z);
        }
        w.finish()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("领地域版本无效".into());
        }
        let mut r = Reader::new(bytes);
        let mut out = Self {
            permissions: Registry::from_bytes(r.bytes()?)?,
            homes: Homes::from_bytes(r.bytes()?)?,
            ..Default::default()
        };
        let mut probe = Homes::from_bytes(&out.homes.to_bytes())?;
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let p = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            let due = r.u64()?;
            if due > 0
                && (due < HOME_WARMUP_MS
                    || probe.poll(id, due - 1) != HomeEvent::None
                    || probe.poll(id, due) != HomeEvent::Teleport(p))
            {
                return Err("回家预约不一致".into());
            }
            if out
                .index
                .insert(id, (p, (due > 0).then_some(due)))
                .is_some()
            {
                return Err("玩家重复".into());
            }
        }
        for _ in 0..r.u32()? {
            let player = r.u64()?;
            let at_ms = r.u64()?;
            let destination = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            if !out.index.contains_key(&player)
                || out
                    .arrivals
                    .insert(
                        player,
                        Arrived {
                            player,
                            at_ms,
                            destination,
                        },
                    )
                    .is_some()
            {
                return Err("传送记录无效".into());
            }
        }
        if !r.is_empty() {
            return Err("多余的领地数据".into());
        }
        Ok(out)
    }
}
