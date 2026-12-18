//! 单人存档中第一个玩家的家。两种宿主只在没有现存回家点时读取旧路标文件。
use super::{legacy_home, ClaimsSnapshot, CLAIMS_ID};
use mw_runtime::{CommandError, RawCmd, World};
use mw_world::BlockPos;

/// 旧单人档没有多人编号。宿主将本地玩家映射为 1，保留 0 给服务器。
pub const LOCAL_PLAYER: u64 = 1;

/// 只提取旧路标里的回家点。没有家的存档不产生迁移，损坏坐标必须显式报错。
pub fn parse_legacy_home(text: &str) -> Result<Option<BlockPos>, String> {
    let mut home = None;
    for line in text.lines() {
        let mut tokens = line.split_ascii_whitespace();
        if tokens.next() != Some("home") {
            continue;
        }
        let mut coord = || {
            tokens
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or("旧回家点坐标损坏")
        };
        home = Some(BlockPos::new(coord()?, coord()?, coord()?));
        if tokens.next().is_some() {
            return Err("旧回家点多余坐标".into());
        }
    }
    Ok(home)
}

/// 已有家时忽略旧记录。仅显式设置家可以覆盖，无新数据时不改修订或命令账本。
pub fn sync_local_home(
    world: &mut World,
    legacy: &str,
    requested: Option<BlockPos>,
) -> Result<Option<BlockPos>, String> {
    let (revision, claims) = world.snapshot::<ClaimsSnapshot>().ok_or("未启用领地模块")?;
    let (at, payload) = if let Some(p) = requested {
        (p, format!("home_set {} {} {}", p.x, p.y, p.z).into_bytes())
    } else if let Some(&(p, _)) = claims.homes.get(&LOCAL_PLAYER) {
        return Ok(Some(p));
    } else {
        let home = parse_legacy_home(legacy)?;
        let Some(p) = home else { return Ok(None) };
        (p, legacy_home(home).expect("已解析旧回家点"))
    };
    // 本地操作从高位向下分配。遇到日志中的同号异内容时跳过，不覆盖旧回执。
    let mut op = u64::MAX - revision;
    loop {
        match world.submit(RawCmd {
            player: LOCAL_PLAYER,
            op,
            target: CLAIMS_ID.into(),
            expected_revision: revision,
            payload: payload.clone(),
        }) {
            Ok(r) if r.revision > revision => return Ok(Some(at)),
            Ok(_) | Err(CommandError::Conflict) => {
                op = op.checked_sub(1).ok_or("本地操作号已用尽")?
            }
            Err(e) => return Err(format!("保存回家点失败，{e:?}")),
        }
    }
}
