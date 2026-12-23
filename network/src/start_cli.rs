//! 不带参数启动（双击即开服）：在程序旁边建配置和世界，之后就是一次账号开服。

use crate::host_cli;
use anyhow::{bail, Context, Result};
use aws_lc_rs::rand::{SecureRandom as _, SystemRandom};
use mw_network::authority::create_world;
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};

const SETTINGS: &str = "server.txt";
const DEFAULT_BACKUP_MINUTES: u32 = 30;
const TEMPLATE: &str = "# 服务器设置。改完关掉窗口重新启动。以 # 开头的行不生效。
# 监听地址和端口
listen = 0.0.0.0:28080
# 邀请码：填了以后，只有知道它的人能注册新账号。留空表示谁都能注册。
invite =
# 管理员账号名，多个用逗号隔开
admin =
# 开服时自动请路由器开端口（UPnP / NAT-PMP），关服时撤掉。off 表示不开
portmap = on
# 每隔多少分钟自动存档并备份一次，0 表示只在关服时存档
backup_minutes = 30
# 把世界种子发给进服的玩家，他们才看得到远处地形和俯视地图。off 表示不发。
# 开着时，改过客户端的人能推算矿和遗迹的位置，公开服建议改成 off
share_seed = on
";

#[derive(Debug, Default, PartialEq)]
struct Settings {
    listen: Option<String>,
    invite: Option<String>,
    admins: Vec<String>,
    backup_minutes: Option<u32>,
    portmap: Option<String>,
    share_seed: Option<String>,
}

fn parse(text: &str) -> Result<Settings> {
    let mut settings = Settings::default();
    for (number, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            bail!("{SETTINGS} 第 {} 行缺少“=”", number + 1);
        };
        let value = value.trim();
        match key.trim() {
            "listen" if !value.is_empty() => settings.listen = Some(value.into()),
            "invite" if !value.is_empty() => settings.invite = Some(value.into()),
            "admin" => settings.admins.extend(
                value
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned),
            ),
            "backup_minutes" => {
                settings.backup_minutes = Some(
                    value
                        .parse()
                        .with_context(|| format!("{SETTINGS} 第 {} 行要填分钟数", number + 1))?,
                );
            }
            "portmap" if matches!(value, "on" | "off") => settings.portmap = Some(value.into()),
            "portmap" => bail!("{SETTINGS} 第 {} 行只能填 on 或 off", number + 1),
            "share_seed" if matches!(value, "on" | "off") => {
                settings.share_seed = Some(value.into());
            }
            "share_seed" => bail!("{SETTINGS} 第 {} 行只能填 on 或 off", number + 1),
            "listen" | "invite" => {}
            other => bail!("{SETTINGS} 第 {} 行的“{other}”不认识", number + 1),
        }
    }
    Ok(settings)
}

/// 首次运行建好配置和世界，返回交给 `host` 的参数。
fn prepare(dir: &Path) -> Result<Vec<String>> {
    let settings = dir.join(SETTINGS);
    if !settings.exists() {
        std::fs::write(&settings, TEMPLATE).with_context(|| format!("写不进 {}", dir.display()))?;
        println!("已生成设置文件 {}", settings.display());
    }
    let settings = parse(&std::fs::read_to_string(&settings).context("读设置文件")?)?;
    let world = dir.join("world");
    if !world.join("world.txt").is_file() {
        let mut seed = [0; 8];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| anyhow::anyhow!("取随机种子失败"))?;
        println!("第一次启动，正在建新世界……");
        create_world(&world, i64::from_le_bytes(seed))?;
        println!("世界建在 {}", world.display());
    }
    let mut args = vec![world.to_str().context("路径含无法识别的字符")?.to_owned()];
    if let Some(listen) = settings.listen {
        args.extend(["--listen".into(), listen]);
    }
    if let Some(invite) = settings.invite {
        args.extend(["--invite".into(), invite]);
    }
    // 设置文件里没写这一行也按默认值备份。
    let minutes = settings.backup_minutes.unwrap_or(DEFAULT_BACKUP_MINUTES);
    if minutes > 0 {
        args.extend(["--backup-every".into(), minutes.to_string()]);
    }
    if let Some(portmap) = settings.portmap {
        args.extend(["--portmap".into(), portmap]);
    }
    if let Some(share) = settings.share_seed {
        args.extend(["--share-seed".into(), share]);
    }
    for admin in settings.admins {
        args.extend(["--admin".into(), admin]);
    }
    Ok(args)
}

fn folder(args: &[String]) -> Result<PathBuf> {
    match args {
        [] => Ok(std::env::current_exe()?
            .parent()
            .context("找不到程序所在目录")?
            .to_owned()),
        [dir] => Ok(PathBuf::from(dir)),
        _ => bail!("{}", crate::USAGE),
    }
}

pub(super) async fn start(args: &[String]) -> Result<()> {
    let result = async {
        let dir = folder(args)?;
        std::fs::create_dir_all(&dir)?;
        host_cli::host(&prepare(&dir)?).await
    }
    .await;
    // 双击打开时出错窗口会立刻消失，停住让人看清。
    if let Err(error) = &result {
        if std::io::stdin().is_terminal() {
            eprintln!("开服失败：{error:#}");
            eprintln!("按回车键关闭。");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_parses_to_defaults_and_values_are_read() {
        let settings = parse(TEMPLATE).unwrap();
        assert_eq!(settings.listen.as_deref(), Some("0.0.0.0:28080"));
        assert_eq!((settings.invite, settings.admins.len()), (None, 0));
        assert_eq!(settings.backup_minutes, Some(DEFAULT_BACKUP_MINUTES));
        let settings = parse("\u{feff}invite= abc \nadmin=a, b，c\n").unwrap();
        assert_eq!(settings.invite.as_deref(), Some("abc"));
        assert_eq!(settings.admins, ["a", "b", "c"]);
        assert_eq!(parse(TEMPLATE).unwrap().share_seed.as_deref(), Some("on"));
        let off = parse("share_seed = off").unwrap();
        assert_eq!(off.share_seed.as_deref(), Some("off"));
        assert!(parse("share_seed = maybe").is_err());
        assert!(parse("port = 1").is_err());
    }
}
