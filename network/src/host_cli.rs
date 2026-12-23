//! `host`：一条命令用账号密码开服；`account`：停服后重设某个账号的密码。
//! 身份与账号放在存档旁边的 `<存档>.server/`，复制或分享存档时不会带出私钥和账号。

use crate::{live_cli, USAGE};
use anyhow::{bail, ensure, Context, Result};
use mw_network::authority::accounts_api::{FileAccounts, Policy};
use mw_network::authority::{AuthorityGrants, DEFAULT_VIEW, MAX_VIEW};
use mw_network::Mode;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;
use std::io::BufRead as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DEFAULT_LISTEN: &str = "0.0.0.0:28080";

/// `live` 的进服规则来源。
pub(super) enum Access<'a> {
    File(&'a Path),
    Accounts(Open),
}

/// 账号开服的设置。
pub(super) struct Open {
    accounts: PathBuf,
    invite: Option<String>,
    admins: Vec<String>,
    view: [u8; 2],
    sim_distance: Option<u8>,
    share_seed: bool,
    portmap: bool,
}

impl Open {
    /// 开服后要不要请路由器开端口。
    pub(super) fn portmap(&self) -> bool {
        self.portmap
    }

    pub(super) fn grants(self, world: &Path) -> Result<AuthorityGrants> {
        let policy = Policy {
            invite: self.invite,
            ..Policy::default()
        };
        let accounts = FileAccounts::open(&self.accounts, policy).context("open accounts")?;
        let [x, y, z] = mw_save::read_world_meta(world)?
            .spawn
            .context("this world has no spawn point")?;
        let narrow = |v: i64| i32::try_from(v).context("spawn out of range");
        let floor = BlockPos::new(narrow(x)?, narrow(y)?, narrow(z)?);
        // 出生区按统一加载票规则展开（默认水平半径 1、垂直半径 1，设 0 时关闭）。
        let center = floor.chunk();
        let spawn: BTreeSet<ChunkPos> = mw_world::LoadTicket {
            id: 0,
            source: mw_world::TicketSource::Spawn,
            owner: 0,
            center,
            radius_h: mw_world::DEFAULT_SPAWN_LOAD_RADIUS,
            radius_v: mw_world::DEFAULT_TICKET_VERTICAL_RADIUS,
            expires_at_ms: None,
        }
        .try_chunks()
        .context("expand spawn ticket")?
        .into_iter()
        .collect();
        let mut grants = AuthorityGrants::new();
        grants.set_view_radius(self.view);
        if let Some(sim) = self.sim_distance {
            grants.set_sim_distance(sim);
        }
        grants.set_share_seed(self.share_seed);
        grants.open_to(Arc::new(accounts), spawn, self.admins)?;
        // 游戏里下的封禁与白名单记在账号文件旁边，重启后照样生效。
        grants.keep_policy_log(&self.accounts)?;
        Ok(grants)
    }
}

/// 存档旁的服务端目录。
fn server_dir(world: &Path) -> Result<PathBuf> {
    let world = world.canonicalize().context("world folder not found")?;
    let mut name = world
        .file_name()
        .context("invalid world folder")?
        .to_owned();
    name.push(".server");
    Ok(world.with_file_name(name))
}

pub(super) async fn host(args: &[String]) -> Result<()> {
    let [world, options @ ..] = args else {
        bail!("{USAGE}");
    };
    ensure!(
        Path::new(world).join("world.txt").is_file(),
        "{world} is not a world folder; create a world in the game first"
    );
    let dir = server_dir(Path::new(world))?;
    let mut listen = DEFAULT_LISTEN.to_owned();
    let mut open = Open {
        accounts: dir.join("accounts"),
        invite: None,
        admins: Vec::new(),
        view: DEFAULT_VIEW,
        sim_distance: None,
        share_seed: true,
        portmap: true,
    };
    let mut pass = Vec::new();
    for pair in options.chunks(2) {
        let [flag, value] = pair else {
            bail!("{USAGE}");
        };
        match flag.as_str() {
            "--listen" => listen.clone_from(value),
            "--invite" => open.invite = Some(value.clone()),
            "--admin" => open.admins.push(value.clone()),
            "--view" => {
                open.view[0] = value.parse().context("invalid view distance")?;
                ensure!(
                    (2..=MAX_VIEW[0]).contains(&open.view[0]),
                    "--view must be between 2 and {}",
                    MAX_VIEW[0]
                );
            }
            "--sim-distance" => {
                let sim: u8 = value.parse().context("invalid simulation distance")?;
                ensure!(
                    (1..=MAX_VIEW[0]).contains(&sim),
                    "--sim-distance must be between 1 and {}",
                    MAX_VIEW[0]
                );
                open.sim_distance = Some(sim);
            }
            "--share-seed" if value == "on" => open.share_seed = true,
            "--share-seed" if value == "off" => open.share_seed = false,
            "--portmap" if value == "on" => open.portmap = true,
            "--portmap" if value == "off" => open.portmap = false,
            "--stop-file" | "--backup-every" => pass.extend([flag.clone(), value.clone()]),
            _ => bail!("{USAGE}"),
        }
    }
    let addr: SocketAddr = listen.parse().context("invalid listen address")?;
    // 只听回环地址时外面本来就连不进来。
    open.portmap &= !addr.ip().is_loopback();
    let identity = dir.join("identity");
    pass.push(identity.to_str().context("non UTF-8 path")?.to_owned());
    pass.extend(["--world".to_owned(), world.clone()]);
    println!("账号文件 {}", open.accounts.display());
    if open.invite.is_none() {
        println!("没有设邀请码：能连到这个地址的人都可以注册。");
    }
    live_cli::serve_live(addr, Mode::Auto, &pass, Some(Access::Accounts(open))).await
}

/// `account WORLD reset NAME`，新密码从标准输入读一行。
pub(super) fn account(args: &[String]) -> Result<()> {
    let [world, action, name] = args else {
        bail!("{USAGE}");
    };
    ensure!(action == "reset", "{USAGE}");
    let path = server_dir(Path::new(world))?.join("accounts");
    ensure!(path.is_file(), "no accounts for this world yet");
    eprintln!("停服后再改。输入 {name} 的新密码：");
    let mut password = String::new();
    std::io::stdin().lock().read_line(&mut password)?;
    let store = FileAccounts::open(path, Policy::default())?;
    store.reset_password(name, password.trim_end_matches(['\r', '\n']))?;
    println!("已重设 {name}，原来记住的登录全部作废。");
    Ok(())
}
