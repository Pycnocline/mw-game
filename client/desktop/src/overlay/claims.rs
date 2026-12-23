//! 单机圈地与队伍命令入口（`/team`、`/claim`、`/unclaim`）及网页地图领地图层同步。
//!
//! 有存档目录时与 `home.rs` 共用 `base:claims` 运行时域（同一 `DirStore` 批次提交）；
//! 无存档目录（如内存测试局）时退回到进程内 [`mw_mod_claims::ClaimsHost`]。

use super::Overlay;
use mw_play::VoxelGame;

/// 单机领地命令排队与缓存状态。
#[derive(Default)]
pub(super) struct ClaimsEntry {
    pending: Vec<String>,
    remote_pending: Vec<String>,
    #[cfg(feature = "claims")]
    mem: Option<mw_mod_claims::ClaimsHost>,
}

/// 判断一行输入是否为领地命令（`/claim`、`/unclaim`、`/team`）。
pub(super) fn is_claim_line(line: &str) -> bool {
    let body = line.trim().strip_prefix('/').unwrap_or("");
    let head = body.split_ascii_whitespace().next().unwrap_or("");
    matches!(
        head.to_ascii_lowercase().as_str(),
        "claim" | "unclaim" | "team"
    )
}

impl ClaimsEntry {
    /// 若输入是领地命令则入队并返回 `true`。
    pub(super) fn try_queue(&mut self, line: &str) -> bool {
        if !is_claim_line(line) {
            return false;
        }
        self.pending.push(line.trim().to_owned());
        true
    }

    /// 联机模式下排队一条领地命令，由外层经服务端命令通道发出。
    pub(super) fn queue_remote(&mut self, line: String) {
        self.remote_pending.push(line);
    }

    /// 取走全部待发往服务端的领地命令。
    pub(super) fn take_remote(&mut self) -> Vec<String> {
        std::mem::take(&mut self.remote_pending)
    }
}

#[cfg(feature = "claims")]
mod inner {
    use super::ClaimsEntry;
    use mw_mod_claims::{
        ClaimRect, ClaimsHost, ClaimsModule, ClaimsSnapshot, CLAIMS_ID, LOCAL_PLAYER,
    };
    use mw_play::VoxelGame;
    use mw_runtime::{CommandError, ModuleSet, RawCmd, World, WorldConfig};
    use mw_world::CHUNK_SIZE;

    pub(super) type ClaimRow = (i32, i32, i32, i32, String);

    pub(super) fn to_layer(rects: Vec<ClaimRect>) -> Vec<ClaimRow> {
        rects
            .into_iter()
            .map(|r| (r.x, r.z, r.w, r.h, r.name))
            .collect()
    }

    fn normalize(line: &str, player_pos: glam::Vec3) -> Result<String, String> {
        let body = line.trim().trim_start_matches('/');
        let parts: Vec<&str> = body.split_ascii_whitespace().collect();
        match parts.as_slice() {
            [op @ ("claim" | "unclaim")] => {
                let cx = (player_pos.x.floor() as i32).div_euclid(CHUNK_SIZE);
                let cz = (player_pos.z.floor() as i32).div_euclid(CHUNK_SIZE);
                Ok(format!("{op} {cx} {cz}"))
            }
            [op @ ("claim" | "unclaim"), x, z] => {
                let cx: i32 = x.parse().map_err(|_| "区块 X 坐标无效")?;
                let cz: i32 = z.parse().map_err(|_| "区块 Z 坐标无效")?;
                Ok(format!("{op} {cx} {cz}"))
            }
            ["team", name] => Ok(format!("team {name}")),
            ["team", op @ ("invite" | "tier"), who, tier]
                if matches!(*tier, "guest" | "member") =>
            {
                let id: u64 = who.parse().map_err(|_| "玩家编号无效")?;
                Ok(format!("{op} {id} {tier}"))
            }
            ["team", "remove", who] => {
                let id: u64 = who.parse().map_err(|_| "玩家编号无效")?;
                Ok(format!("remove {id}"))
            }
            ["team", "public", flag] if matches!(*flag, "on" | "off" | "true" | "false") => {
                Ok(format!("public {flag}"))
            }
            _ => Err(
                "用法：/team <名称|invite|tier|remove|public> | /claim [cx cz] | /unclaim [cx cz]"
                    .into(),
            ),
        }
    }

    fn build_world(store: &mut mw_save::DirStore) -> Result<World, String> {
        let mut claims = ModuleSet::new()
            .add(ClaimsModule)
            .build(WorldConfig {
                seed: store.meta().seed as u64,
                ..Default::default()
            })
            .map_err(|e| format!("领地模块初始化失败：{e:?}"))?;
        claims
            .load(store)
            .map_err(|e| format!("领地存档读取失败：{e:?}"))?;
        Ok(claims)
    }

    fn apply_world(claims: &mut World, payload: &[u8]) -> Result<Vec<u8>, String> {
        let revision = claims.revision(CLAIMS_ID).ok_or("未启用领地模块")?;
        let mut op = u64::MAX - revision;
        loop {
            match claims.submit(RawCmd {
                player: LOCAL_PLAYER,
                op,
                target: CLAIMS_ID.into(),
                expected_revision: revision,
                payload: payload.to_vec(),
            }) {
                Ok(r) if r.revision > revision => return Ok(r.output),
                Ok(_) | Err(CommandError::Conflict) => {
                    op = op.checked_sub(1).ok_or("本地操作号已用尽")?;
                }
                Err(e) => return Err(format!("领地操作失败：{e:?}")),
            }
        }
    }

    fn with_store(
        store: &mut mw_save::DirStore,
        payload: Option<&str>,
    ) -> Result<(Option<String>, Vec<ClaimRect>), String> {
        let mut claims = build_world(store)?;
        let before = claims.revision(CLAIMS_ID);
        let msg = if let Some(cmd) = payload {
            let out = apply_world(&mut claims, cmd.as_bytes())?;
            if claims.revision(CLAIMS_ID) != before {
                store.begin_batch();
                let saved = claims
                    .save(store)
                    .map_err(|e| format!("{e:?}"))
                    .and_then(|()| store.commit_batch().map_err(|e| e.to_string()));
                if let Err(err) = saved {
                    store.abort_batch();
                    return Err(format!("领地存档失败：{err}"));
                }
            }
            if cmd.starts_with("team ") && out.len() == 4 {
                let id = u32::from_le_bytes(out.try_into().expect("team id"));
                Some(format!("队伍 #{id} 已创建"))
            } else {
                Some(format!("领地命令已执行：{cmd}"))
            }
        } else {
            None
        };
        let rects = claims
            .snapshot::<ClaimsSnapshot>()
            .map(|(_, s)| s.permissions.visible_claims(LOCAL_PLAYER))
            .unwrap_or_default();
        Ok((msg, rects))
    }

    pub(super) fn refresh(entry: &mut ClaimsEntry, game: &mut VoxelGame) -> Vec<ClaimRow> {
        if let Some(Ok((_, rects))) = game.with_save_store(|s| with_store(s, None)) {
            return to_layer(rects);
        }
        entry
            .mem
            .as_ref()
            .map(|h| to_layer(h.visible_claims(LOCAL_PLAYER)))
            .unwrap_or_default()
    }

    pub(super) fn run_one(
        entry: &mut ClaimsEntry,
        game: &mut VoxelGame,
        line: &str,
    ) -> Result<(String, Vec<ClaimRow>), String> {
        let cmd = normalize(line, game.player().body.pos.as_vec3())?;
        if let Some(res) = game.with_save_store(|s| with_store(s, Some(&cmd))) {
            let (msg, rects) = res?;
            return Ok((msg.unwrap_or_default(), to_layer(rects)));
        }
        let host = entry.mem.get_or_insert_with(ClaimsHost::default);
        let out = host.apply(LOCAL_PLAYER, 0, &cmd)?;
        let msg = if cmd.starts_with("team ") && out.len() == 4 {
            let id = u32::from_le_bytes(out.try_into().expect("team id"));
            format!("队伍 #{id} 已创建")
        } else {
            format!("领地命令已执行：{cmd}")
        };
        Ok((msg, to_layer(host.visible_claims(LOCAL_PLAYER))))
    }
}

impl Overlay {
    /// 取走聊天下单的联机领地命令（`/team`、`/claim`、`/unclaim`）。
    pub fn take_remote_claims(&mut self) -> Vec<String> {
        self.claims.take_remote()
    }

    /// 读取当前存档的领地矩形并推送到本机网页控制台。
    pub(super) fn refresh_claims(&mut self, game: &mut VoxelGame) {
        #[cfg(feature = "claims")]
        {
            let rects = inner::refresh(&mut self.claims, game);
            if let Some(web) = &self.web {
                web.set_claims(rects);
            }
        }
        #[cfg(not(feature = "claims"))]
        let _ = game;
    }

    /// 执行排队的单机领地命令并刷新本机网页地图领地图层。
    pub(super) fn run_pending_claims(&mut self, game: &mut VoxelGame) {
        if self.claims.pending.is_empty() {
            return;
        }
        let queued = std::mem::take(&mut self.claims.pending);
        for line in queued {
            #[cfg(feature = "claims")]
            match inner::run_one(&mut self.claims, game, &line) {
                Ok((msg, rects)) => {
                    if let Some(web) = &self.web {
                        web.set_claims(rects);
                    }
                    self.say_ok(msg);
                }
                Err(err) => self.say_fail(err),
            }
            #[cfg(not(feature = "claims"))]
            {
                let _ = (&game, line);
                self.say_fail("未启用领地特性");
            }
        }
    }
}

#[cfg(all(test, feature = "claims"))]
mod tests {
    use super::*;
    use mw_stream::StreamConfig;

    #[test]
    fn singleplayer_claim_command_updates_web_map_and_persists() {
        let dir = std::env::temp_dir().join(format!("mw-sp-claims-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg.clone()).unwrap();
        let mut overlay = Overlay::new(Some(dir.clone()));
        assert!(overlay.claims.try_queue("/team north"));
        assert!(overlay.claims.try_queue("/claim -1 2"));
        overlay.run_pending_claims(&mut game);
        let rects = inner::refresh(&mut overlay.claims, &mut game);
        assert_eq!(rects, vec![(-16, 32, 16, 16, "north".into())]);
        drop(game);

        let mut reopened = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
        assert_eq!(
            inner::refresh(&mut overlay.claims, &mut reopened),
            vec![(-16, 32, 16, 16, "north".into())]
        );
        assert!(overlay.claims.try_queue("/unclaim -1 2"));
        overlay.run_pending_claims(&mut reopened);
        assert!(inner::refresh(&mut overlay.claims, &mut reopened).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
