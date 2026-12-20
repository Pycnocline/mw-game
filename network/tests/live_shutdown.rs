//! `live` 开服命令优雅关机集成测试：排空在途请求、双传输关闭码 3 与边界存盘持久化。

use anyhow::{ensure, Result};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt},
    identity::fingerprint,
    ALPN,
};
use quinn::{crypto::rustls::QuicClientConfig, ClientConfig as QuinnClient, Endpoint};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::aws_lc_rs,
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme,
};
use std::{
    fs,
    io::{BufRead, BufReader},
    net::SocketAddr,
    path::Path,
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{client::TlsStream, TlsConnector};

const BIN: &str = env!("CARGO_BIN_EXE_mw-network");
const CLOSE_SHUTDOWN: u8 = 3;

struct Guard(Option<Child>);
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Debug)]
struct PinVerifier {
    pin: String,
    algs: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, TlsError> {
        let actual = fingerprint(leaf)
            .map_err(|_| TlsError::InvalidCertificate(rustls::CertificateError::BadEncoding))?;
        (actual == self.pin)
            .then_some(ServerCertVerified::assertion())
            .ok_or(TlsError::InvalidCertificate(
                rustls::CertificateError::BadSignature,
            ))
    }
    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(msg, cert, sig, &self.algs)
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(msg, cert, sig, &self.algs)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

fn tls_config(pin: &str) -> Result<ClientConfig> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let algs = provider.signature_verification_algorithms;
    let verifier = Arc::new(PinVerifier {
        pin: pin.to_owned(),
        algs,
    });
    let mut cfg = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![ALPN.to_vec()];
    cfg.enable_early_data = false;
    Ok(cfg)
}

async fn connect_tcp(addr: SocketAddr, pin: &str) -> Result<TlsStream<TcpStream>> {
    let socket = TcpStream::connect(addr).await?;
    let _ = socket.set_nodelay(true);
    let connector = TlsConnector::from(Arc::new(tls_config(pin)?));
    Ok(connector
        .connect(ServerName::try_from("mw.local")?, socket)
        .await?)
}

async fn connect_quic(addr: SocketAddr, pin: &str) -> Result<(Endpoint, quinn::Connection)> {
    let mut ep = Endpoint::client("127.0.0.1:0".parse()?)?;
    let crypto = QuicClientConfig::try_from(tls_config(pin)?)?;
    ep.set_default_client_config(QuinnClient::new(Arc::new(crypto)));
    let conn = ep.connect(addr, "mw.local")?.await?;
    Ok((ep, conn))
}

async fn write_frame(stream: &mut TlsStream<TcpStream>, kind: u8, payload: &[u8]) -> Result<()> {
    let mut buf = Vec::with_capacity(5 + payload.len());
    buf.push(kind);
    buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    buf.extend_from_slice(payload);
    stream.write_all(&buf).await?;
    stream.flush().await?;
    Ok(())
}

async fn read_frame(stream: &mut TlsStream<TcpStream>) -> Result<(u8, Vec<u8>)> {
    let kind = stream.read_u8().await?;
    let len = stream.read_u32_le().await? as usize;
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload).await?;
    Ok((kind, payload))
}

fn spawn_live(demo: &Path, logs: &Path, stop: &Path) -> Result<(Guard, SocketAddr, String)> {
    let mut child = Command::new(BIN)
        .env("MW_LOG_DIR", logs)
        .args(["live", "127.0.0.1:0", "auto"])
        .args([demo.join("id"), "--world".into(), demo.join("save")])
        .args([
            "--access".into(),
            demo.join("access"),
            "--stop-file".into(),
            stop.into(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut ready = String::new();
    BufReader::new(child.stdout.take().expect("piped stdout")).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(
        parts.len() == 7 && parts[0] == "READY",
        "bad READY: {ready:?}"
    );
    Ok((Guard(Some(child)), parts[1].parse()?, parts[4].into()))
}

fn init_demo(demo: &Path) -> Result<()> {
    let out = Command::new(BIN).arg("init-demo").arg(demo).output()?;
    ensure!(out.status.success(), "init-demo failed");
    Ok(())
}

fn place_req(ticket: &[u8], op: u64, pos: [i32; 3]) -> Result<Vec<u8>> {
    let cmd = AuthorityCommand::PlaceBlock {
        pos,
        block: "base:stone".into(),
    }
    .encode()?;
    let mut req = Vec::with_capacity(4 + 32 + 8 + 4 + cmd.len());
    req.extend_from_slice(b"MWC1");
    req.extend_from_slice(ticket);
    req.extend_from_slice(&op.to_le_bytes());
    mw_network::dimension::DimScope::main().encode_into(&mut req);
    req.extend_from_slice(&(cmd.len() as u32).to_le_bytes());
    req.extend_from_slice(&cmd);
    Ok(req)
}

async fn assert_quic_close_code_three(conn: &quinn::Connection) {
    match timeout(Duration::from_secs(5), conn.closed()).await {
        Ok(quinn::ConnectionError::ApplicationClosed(close)) => {
            assert_eq!(u64::from(close.error_code), u64::from(CLOSE_SHUTDOWN));
        }
        other => panic!("expected QUIC close code 3, got {other:?}"),
    }
}

async fn open_pair(
    addr: SocketAddr,
    pin: &str,
) -> Result<(TlsStream<TcpStream>, Endpoint, quinn::Connection)> {
    let mut tcp = connect_tcp(addr, pin).await?;
    let (ep, quic) = connect_quic(addr, pin).await?;
    write_frame(&mut tcp, 1, b"PING").await?;
    assert_eq!(read_frame(&mut tcp).await?, (2, b"\0PONG".to_vec()));
    let (mut qs, mut qr) = quic.open_bi().await?;
    qs.write_all(b"PING").await?;
    qs.finish()?;
    assert_eq!(qr.read_to_end(64).await?, b"\0PONG".to_vec());
    Ok((tcp, ep, quic))
}

#[tokio::test]
async fn live_stop_file_drains_inflight_sends_close_code_three_and_saves() -> Result<()> {
    let work = tempfile::tempdir()?;
    let (demo, logs, stop) = (
        work.path().join("demo"),
        work.path().join("logs"),
        work.path().join("stop.flag"),
    );
    init_demo(&demo)?;
    let ticket = fs::read(demo.join("ticket"))?;
    let (mut g1, addr1, pin1) = spawn_live(&demo, &logs, &stop)?;
    let (mut tcp, _ep, quic) = open_pair(addr1, &pin1).await?;

    // 在发出停机信号的同时提交两条在途放置命令（TCP + QUIC）。
    let tcp_req = place_req(&ticket, 41, [2, 3, 4])?;
    let quic_req = place_req(&ticket, 42, [3, 3, 4])?;
    write_frame(&mut tcp, 1, &tcp_req).await?;
    let (mut qs, mut qr) = quic.open_bi().await?;
    qs.write_all(&quic_req).await?;
    qs.finish()?;
    fs::write(&stop, b"stop")?;
    let (kind, body) = timeout(Duration::from_secs(5), read_frame(&mut tcp)).await??;
    assert_eq!((kind, body[0]), (2, 0));
    let r_tcp = CommandReceipt::decode(&body[1..])?;
    let q_body = timeout(Duration::from_secs(5), qr.read_to_end(64)).await??;
    assert_eq!(q_body[0], 0);
    let r_quic = CommandReceipt::decode(&q_body[1..])?;
    assert_eq!(r_tcp.placements.max(r_quic.placements), 2);
    assert_eq!(
        timeout(Duration::from_secs(5), read_frame(&mut tcp)).await??,
        (5, vec![CLOSE_SHUTDOWN])
    );
    assert_quic_close_code_three(&quic).await;
    assert!(g1.0.take().unwrap().wait()?.success());
    let log_text = fs::read_to_string(logs.join("logs").join("server.log"))?;
    for n in [
        "reason=stop_file",
        "live server drained",
        "boundary save completed",
    ] {
        assert!(log_text.contains(n), "missing {n}: {log_text}");
    }
    fs::remove_file(&stop)?;
    let (mut g2, addr2, pin2) = spawn_live(&demo, &logs, &stop)?;
    let mut tcp2 = connect_tcp(addr2, &pin2).await?;
    for (op, pos, want) in [
        (41, [2, 3, 4], r_tcp.placements),
        (42, [3, 3, 4], r_quic.placements),
        (43, [4, 3, 4], 3),
    ] {
        write_frame(&mut tcp2, 1, &place_req(&ticket, op, pos)?).await?;
        let (kind, body) = read_frame(&mut tcp2).await?;
        assert_eq!((kind, body[0]), (2, 0));
        assert_eq!(CommandReceipt::decode(&body[1..])?.placements, want);
    }
    fs::write(&stop, b"stop")?;
    assert!(g2.0.take().unwrap().wait()?.success());
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn live_sigterm_sends_close_code_three_on_both_transports() -> Result<()> {
    let work = tempfile::tempdir()?;
    let (demo, logs, stop) = (
        work.path().join("demo"),
        work.path().join("logs"),
        work.path().join("unused.stop"),
    );
    init_demo(&demo)?;
    let (mut g, addr, pin) = spawn_live(&demo, &logs, &stop)?;
    let (mut tcp, _ep, quic) = open_pair(addr, &pin).await?;

    let pid = g.0.as_ref().unwrap().id().to_string();
    ensure!(Command::new("kill")
        .args(["-TERM", &pid])
        .status()?
        .success());
    assert_eq!(
        timeout(Duration::from_secs(5), read_frame(&mut tcp)).await??,
        (5, vec![CLOSE_SHUTDOWN])
    );
    assert_quic_close_code_three(&quic).await;
    assert!(g.0.take().unwrap().wait()?.success());
    let log_text = fs::read_to_string(logs.join("logs").join("server.log"))?;
    assert!(log_text.contains("reason=sigterm"), "{log_text}");
    assert!(log_text.contains("live server drained"), "{log_text}");
    assert!(log_text.contains("boundary save completed"), "{log_text}");
    Ok(())
}
