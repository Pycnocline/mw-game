//! 封禁与白名单的持久化日志：管理员命令的变更逐行追加，重启时在授权文件之后按序重放。
//!
//! 日志放在授权文件旁边（`<授权文件>.policy-log`），授权文件本身由运维维护，服务端不改写。
//! 每行一条：`ban <id>`、`unban <id>`、`whitelist on|off`、`whitelist add <id>`、
//! `whitelist remove <id>`、`explosives off|admins|everyone`。日志在授权文件之后重放，所以同一玩家的运行期变更优先于授权文件；
//! 要让授权文件重新说了算，删除或编辑日志里对应的行。

use super::grants::AuthorityGrants;
use super::policy::BlastAccess;
use anyhow::{bail, ensure, Context, Result};
use mw_session::PlayerId;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// 授权文件对应的策略日志路径。
pub(crate) fn path_for(access: &Path) -> PathBuf {
    let mut name = access.as_os_str().to_owned();
    name.push(".policy-log");
    PathBuf::from(name)
}

/// 追加一行并刷到磁盘，返回前保证这条变更不会因断电丢失。
pub(crate) fn append(path: &Path, line: &str) -> Result<()> {
    ensure!(!line.contains('\n'), "policy log line must be single-line");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open policy log {}", path.display()))?;
    file.write_all(format!("{line}\n").as_bytes())?;
    file.sync_data()?;
    Ok(())
}

/// 按行序把日志里的变更应用到 `grants`。日志不存在时什么也不做。
pub(crate) fn replay(grants: &AuthorityGrants, path: &Path) -> Result<()> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
    };
    for (i, line) in text.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        apply(grants, &fields)
            .with_context(|| format!("{} line {}: {line}", path.display(), i + 1))?;
    }
    Ok(())
}

fn apply(grants: &AuthorityGrants, fields: &[&str]) -> Result<()> {
    match fields {
        [] => {}
        ["ban", id] => grants.ban(player(id)?),
        ["unban", id] => grants.unban(player(id)?),
        ["whitelist", "on"] => grants.set_whitelist_enabled(true),
        ["whitelist", "off"] => grants.set_whitelist_enabled(false),
        ["whitelist", "add", id] => grants.whitelist_add(player(id)?),
        ["whitelist", "remove", id] => grants.whitelist_remove(player(id)?),
        ["explosives", access] => grants.set_blast_access(BlastAccess::parse(access)?),
        _ => bail!("unknown policy log entry"),
    }
    Ok(())
}

fn player(raw: &str) -> Result<PlayerId> {
    let id = PlayerId(raw.parse()?);
    ensure!(id.0 != 0, "invalid player id");
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const ACCESS: &str = "revision 1\n\
        0101010101010101010101010101010101010101010101010101010101010101 7 1 0 0 0\n\
        0202020202020202020202020202020202020202020202020202020202020202 8 1 0 0 0\n\
        ban 8\n";

    fn access_file(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mw-policy-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("access.txt");
        fs::write(&path, ACCESS).unwrap();
        path
    }

    fn reload(path: &Path) -> AuthorityGrants {
        AuthorityGrants::from_access_file(path).unwrap().1
    }

    #[test]
    fn bans_and_whitelist_survive_restart_in_order() {
        let path = access_file("restart");
        let g = reload(&path);
        assert!(g.is_banned(PlayerId(8)));
        for line in ["ban 7", "unban 8", "whitelist on", "whitelist add 7"] {
            g.record_policy(line).unwrap();
        }
        let g = reload(&path);
        assert!(g.is_banned(PlayerId(7)));
        assert!(
            !g.is_banned(PlayerId(8)),
            "运行期解封要覆盖授权文件里的封禁"
        );
        assert!(g.whitelist_enabled() && g.is_whitelisted(PlayerId(7)));
        assert_eq!(g.blast_access(), BlastAccess::Admins, "没写就只给管理员");
        g.record_policy("explosives everyone").unwrap();
        g.record_policy("unban 7").unwrap();
        g.record_policy("whitelist remove 7").unwrap();
        let g = reload(&path);
        assert!(!g.is_banned(PlayerId(7)) && !g.is_whitelisted(PlayerId(7)));
        assert_eq!(g.blast_access(), BlastAccess::Everyone);
        // 运维之后在授权文件里新加的、日志没提到的封禁仍然生效。
        fs::write(&path, format!("{ACCESS}ban 9\n")).unwrap();
        assert!(reload(&path).is_banned(PlayerId(9)));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_log_refuses_to_start() {
        let path = access_file("corrupt");
        fs::write(path_for(&path), "ban 7\nnonsense\n").unwrap();
        assert!(AuthorityGrants::from_access_file(&path).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn kick_expires_after_cooldown_and_is_not_persisted() {
        let path = access_file("kick");
        let g = reload(&path);
        g.kick_for(PlayerId(7), Duration::from_secs(60));
        assert!(g.check_allowed(PlayerId(7)).is_err());
        g.kick_for(PlayerId(7), Duration::ZERO);
        assert!(g.check_allowed(PlayerId(7)).is_ok(), "冷却结束后可以重连");
        g.kick(PlayerId(7));
        assert!(g.is_kicked(PlayerId(7)));
        assert!(reload(&path).check_allowed(PlayerId(7)).is_ok());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
