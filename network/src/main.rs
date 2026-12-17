#![forbid(unsafe_code)]
use anyhow::{bail, Context, Result};
use mw_network::{
    identity::Identity,
    probe,
    trust::{private_trust, remember, Trust},
    Mode, Server,
};
use std::{env, io::Write, net::SocketAddr, path::Path};

const USAGE: &str = "mw-network serve ADDR MODE DIR
mw-network serve ADDR MODE --cert CHAIN.pem KEY.pem
mw-network probe ADDR MODE DIR [--pin SHA256]
mw-network probe ADDR MODE --public HOST
ADDR = IP:port, MODE = auto | quic | tcp";

#[tokio::main]
async fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() || args[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let [action, addr, mode, options @ ..] = &args[..] else {
        bail!("{USAGE}");
    };
    let mode = match mode.as_str() {
        "auto" => Mode::Auto,
        "quic" => Mode::Quic,
        "tcp" => Mode::Tcp,
        _ => bail!("{USAGE}"),
    };
    let addr: SocketAddr = addr.parse().context("invalid IP address or port")?;
    match action.as_str() {
        "serve" => {
            let identity = match options {
                [dir] if !dir.starts_with('-') => Identity::load_or_create(Path::new(dir))?,
                [flag, cert, key] if flag == "--cert" => {
                    Identity::from_pem(Path::new(cert), Path::new(key))?
                }
                _ => bail!("{USAGE}"),
            };
            let server = Server::bind(addr, mode, &identity).await?;
            println!(
                "READY {} {mode:?} SPKI-SHA256 {}",
                server.local_addr(),
                identity.fingerprint()
            );
            std::io::stdout().flush()?;
            tokio::select! {
                result = server.run() => result,
                signal = tokio::signal::ctrl_c() => Ok(signal?),
            }
        }
        "probe" => {
            let (trust, store) = match options {
                [flag, host] if flag == "--public" => (Trust::Public(host.clone()), None),
                [dir] if !dir.starts_with('-') => (
                    private_trust(Path::new(dir), addr, None)?,
                    Some(Path::new(dir)),
                ),
                [dir, flag, pin] if flag == "--pin" && !dir.starts_with('-') => (
                    private_trust(Path::new(dir), addr, Some(pin))?,
                    Some(Path::new(dir)),
                ),
                _ => bail!("{USAGE}"),
            };
            let transport = probe(addr, mode, trust.clone()).await?;
            if let Some(dir) = store {
                remember(dir, addr, &trust)?;
            }
            println!("PONG {transport:?}");
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}
