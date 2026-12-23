//! 加密探测与按玩家授权的只读场景服务。
#![forbid(unsafe_code)]
mod backup_cli;
mod demo;
mod diag;
mod fetch;
mod host;
mod host_cli;
mod live_cli;
mod portmap_cli;
mod shutdown_signal;
mod start_cli;
mod web_cli;
use anyhow::{bail, Context, Result};
use mw_network::{
    identity::Identity,
    probe,
    save_read::PublishOptions,
    trust::{private_trust, remember, Trust},
    Limits, Mode, Server,
};
use std::{env, io::Write, net::SocketAddr, path::Path};

const USAGE: &str = "mw-network [start [DIR]]
mw-network host WORLD [--listen ADDR] [--invite CODE] [--admin NAME]... [--view CHUNKS] [--share-seed on|off] [--backup-every MINUTES] [--portmap on|off] [--stop-file PATH]
mw-network account WORLD reset NAME
mw-network serve ADDR MODE DIR [--world SAVE --access FILE [--disable MODULE]...] [--stop-file PATH] [--limit NAME=N]...
mw-network serve ADDR MODE --cert CHAIN.pem KEY.pem [--world SAVE --access FILE [--disable MODULE]...] [--stop-file PATH] [--limit NAME=N]...
mw-network live ADDR MODE (DIR | --cert CHAIN.pem KEY.pem) --world SAVE --access FILE [--disable MODULE]... [--missing-packs refuse|keep-dormant] [--threads auto | --sim-threads N --chunk-threads M] [--web-console ADDR [--web-console-expose]] [--backup-every MINUTES [--backup-keep N]] [--stop-file PATH] [--limit NAME=N]...
mw-network init-demo DIR
mw-network player-db SAVE
mw-network probe ADDR MODE DIR [--pin SHA256]
mw-network probe ADDR MODE --public HOST
mw-network scene ADDR MODE (DIR [--pin SHA256] | --public HOST) --table FILE --ticket FILE OP X Y Z
mw-network place ADDR MODE (DIR [--pin SHA256] | --public HOST) --ticket FILE OP X Y Z BLOCK
mw-network command ADDR MODE (DIR [--pin SHA256] | --public HOST) --ticket FILE OP LINE
ADDR = IP:port, MODE = auto | quic | tcp
--limit NAME: connections peer_connections requests peer_requests player_requests unauthenticated handshaking streams";

#[tokio::main]
async fn main() -> Result<()> {
    mw_crashdump::run_helper_if_requested();
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        return start_cli::start(&[]).await;
    }
    if args[0] == "start" {
        return start_cli::start(&args[1..]).await;
    }
    if args[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    if args[0] == "init-demo" {
        let [_, dir] = &args[..] else {
            bail!("{USAGE}");
        };
        return demo::init_demo(Path::new(dir));
    }
    if args[0] == "player-db" {
        let [_, dir] = &args[..] else {
            bail!("{USAGE}");
        };
        return mw_network::authority::enable_player_db(Path::new(dir));
    }
    if args[0] == "host" {
        return host_cli::host(&args[1..]).await;
    }
    if args[0] == "account" {
        return host_cli::account(&args[1..]);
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
            let diag = diag::init();
            let (limits, options) = Limits::take_flags(options).map_err(anyhow::Error::msg)?;
            let (stop_file, stripped) = live_cli::extract_stop_file(&options)?;
            let mut opts = PublishOptions::default();
            let mut rest = stripped.as_slice();
            while let [head @ .., flag, module] = rest {
                if flag == "--disable" {
                    opts.disable_module(module.clone());
                    rest = head;
                } else {
                    break;
                }
            }
            let (options, service) = match rest {
                [opts_head @ .., world, dir, access, file]
                    if world == "--world" && access == "--access" =>
                {
                    (
                        opts_head,
                        Some(host::service(Path::new(dir), Path::new(file), &opts)?),
                    )
                }
                _ => (rest, None),
            };
            let identity = match options {
                [dir] if !dir.starts_with('-') => Identity::load_or_create(Path::new(dir))?,
                [flag, cert, key] if flag == "--cert" => {
                    Identity::from_pem(Path::new(cert), Path::new(key))?
                }
                _ => bail!("{USAGE}"),
            };
            let server = Server::bind(addr, mode, &identity)
                .await?
                .with_limits(limits)?;
            let server = match service {
                Some(service) => server.with_sync(service),
                None => server,
            };
            let local = server.local_addr();
            let pin = identity.fingerprint();
            diag.set_extra("serve_mode", &format!("{mode:?}"));
            diag::log_info(&diag, &format!("serve startup mode={mode:?}"));
            diag::log_info(&diag, &format!("serve ready addr={local} spki={pin}"));
            println!("READY {local} {mode:?} SPKI-SHA256 {pin}");
            std::io::stdout().flush()?;
            tokio::select! {
                result = server.run() => {
                    diag::log_info(&diag, "serve stopped");
                    result
                }
                reason = shutdown_signal::wait_shutdown(stop_file.as_deref()) => {
                    diag::log_info(&diag, &format!("serve shutdown reason={}", reason?));
                    Ok(())
                }
            }
        }
        "live" => live_cli::serve_live(addr, mode, options, None).await,
        "probe" | "scene" | "place" | "command" => {
            let (options, scene, place, command) = if action == "scene" {
                let (opts, args) = options.split_last_chunk::<8>().context(USAGE)?;
                (opts, Some(args), None, None)
            } else if action == "place" {
                let (opts, args) = options.split_last_chunk::<7>().context(USAGE)?;
                (opts, None, Some(args), None)
            } else if action == "command" {
                let (opts, args) = options.split_last_chunk::<4>().context(USAGE)?;
                (opts, None, None, Some(args))
            } else {
                (options, None, None, None)
            };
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
            if let Some(args) = scene {
                fetch::scene(addr, mode, trust.clone(), args).await?;
            } else if let Some(args) = place {
                live_cli::place_block(addr, mode, trust.clone(), args).await?;
            } else if let Some(args) = command {
                live_cli::server_command(addr, mode, trust.clone(), args).await?;
            } else {
                let transport = probe(addr, mode, trust.clone()).await?;
                println!("PONG {transport:?}");
            }
            if let Some(dir) = store {
                remember(dir, addr, &trust)?;
            }
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}
