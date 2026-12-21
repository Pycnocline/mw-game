//! `live` 的网页控制台命令行参数：`--web-console ADDR` 与 `--web-console-expose`。

use anyhow::{bail, ensure, Result};
use mw_network::web::WebSetup;
use std::net::SocketAddr;
use std::path::Path;

/// 已解析、尚未绑定的网页控制台参数。
pub(super) struct WebArgs {
    bind: SocketAddr,
    expose: bool,
}

impl WebArgs {
    /// 结合存档目录得到启动设置；非回环地址没有 `--web-console-expose` 会报错。
    pub(super) fn setup(self, world_dir: &Path) -> Result<WebSetup> {
        WebSetup::new(self.bind, self.expose, world_dir).map_err(anyhow::Error::msg)
    }
}

/// 取出网页控制台参数，其余参数保持原有顺序。默认关闭。
pub(super) fn extract(options: &[String]) -> Result<(Option<WebArgs>, Vec<String>)> {
    let (mut bind, mut expose) = (None, false);
    let mut rest = Vec::with_capacity(options.len());
    let mut it = options.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--web-console" => {
                ensure!(bind.is_none(), "duplicate --web-console");
                let Some(addr) = it.next() else {
                    bail!("--web-console 需要 IP:端口");
                };
                bind = Some(addr.parse::<SocketAddr>()?);
            }
            "--web-console-expose" => expose = true,
            _ => rest.push(arg.clone()),
        }
    }
    ensure!(
        bind.is_some() || !expose,
        "--web-console-expose 必须与 --web-console 一起用"
    );
    Ok((bind.map(|bind| WebArgs { bind, expose }), rest))
}
