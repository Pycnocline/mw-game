//! 通过正式命令行、真实目录和本机连接验证外部投递与按玩家过滤的网页控制台。
use mw_mod_chronicle::{ChronicleModule, ChronicleSnapshot};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::DirStore;
use mw_world::Registry;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const LOG: &str = "0 0 1 0 base:chronicle base 1 workshop 7
0 0 2 1 base:chronicle record 1 1 2 3 base:stone
0 0 3 2 base:chronicle stock 1 base:wire 42
0 0 4 3 base:chronicle notify 1 1 lost 1
0 0 5 4 base:chronicle notify 1 1 lost 1
0 0 6 5 base:chronicle base 2 private 9
0 0 7 6 base:chronicle stock 2 base:wire 999
0 0 8 7 base:chronicle record 2 4 5 6 base:hidden";
const TOKEN: &str = "integration-test-only-console-token-07";

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "mw-bridge-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("commands"), LOG).unwrap();
        Self(path)
    }
    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mw-headless"));
        cmd.current_dir(&self.0).args(["--modules", "all"]);
        cmd
    }
    fn run(&self, args: &[&str], success: bool) -> String {
        let output = self.command().args(args).output().unwrap();
        let err = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.success(), success, "{err}");
        err
    }
    fn read(&self, path: &str) -> ChronicleSnapshot {
        let mut store = DirStore::open(self.0.join(path), &Registry::new()).unwrap();
        let mut world = ModuleSet::new()
            .add(ChronicleModule)
            .build(WorldConfig::default())
            .unwrap();
        world.load(&mut store).unwrap();
        world.snapshot::<ChronicleSnapshot>().unwrap().1.clone()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn external_replay_and_crash_recovery_preserve_one_message() {
    let dir = Temp::new();
    dir.run(
        &["--log", "commands", "--steps", "60", "--save", "pending"],
        true,
    );
    let original = dir.read("pending");
    let delivery = original.pending_deliveries().next().unwrap();
    assert_eq!(delivery.seq, 1);
    let args = [
        "--load",
        "pending",
        "--bridge-dir",
        "posted",
        "--save",
        "acked",
    ];
    dir.run(&args, true);
    let file = dir.0.join("posted/1-1.json");
    let bytes = fs::read(&file).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(data["text"], delivery.text);
    assert_eq!(data["seq"], "1");
    assert_eq!(dir.read("acked").pending_deliveries().count(), 0);
    // 已投递还未来得及存确认就崩溃，从旧存档再投仍得到同一个文件。
    dir.run(
        &[
            "--load",
            "pending",
            "--bridge-dir",
            "posted",
            "--save",
            "retry",
        ],
        true,
    );
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.0.join("posted")).unwrap().count(), 1);
    assert_eq!(dir.read("retry"), dir.read("acked"));
    fs::write(&file, b"other").unwrap();
    assert!(dir
        .run(&["--load", "pending", "--bridge-dir", "posted"], false)
        .contains("不同内容"));
    assert_eq!(fs::read(&file).unwrap(), b"other");
}

#[test]
fn io_failure_leaves_a_retryable_delivery_in_the_save() {
    let dir = Temp::new();
    let target = dir.0.join("blocked");
    fs::write(&target, b"not a directory").unwrap();
    let err = dir.run(
        &[
            "--log",
            "commands",
            "--steps",
            "60",
            "--save",
            "save",
            "--bridge-dir",
            "blocked",
        ],
        false,
    );
    assert!(err.contains("投递"), "{err}");
    assert_eq!(dir.read("save").pending_deliveries().count(), 1);
    fs::remove_file(target).unwrap();
    dir.run(
        &[
            "--load",
            "save",
            "--save",
            "save",
            "--bridge-dir",
            "blocked",
        ],
        true,
    );
    assert!(dir.0.join("blocked/1-1.json").is_file());
    assert_eq!(dir.read("save").pending_deliveries().count(), 0);
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn request(addr: &str, path: &str, token: &str, body: &str) -> (u16, String) {
    let mut socket = TcpStream::connect(addr).unwrap();
    let method = if body.is_empty() { "GET" } else { "POST" };
    write!(socket,"{method} {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    let mut text = String::new();
    socket.read_to_string(&mut text).unwrap();
    let (header, body) = text.split_once("\r\n\r\n").unwrap();
    (
        header.split_whitespace().nth(1).unwrap().parse().unwrap(),
        body.into(),
    )
}

#[test]
fn browser_uses_real_authorized_views_and_cannot_change_identity_or_state() {
    let dir = Temp::new();
    dir.run(
        &["--log", "commands", "--steps", "60", "--save", "save"],
        true,
    );
    let before = dir.read("save");
    let mut server = Server(
        dir.command()
            .args(["--load", "save", "--console", "0"])
            .env("MW_CONSOLE_PLAYER", "7")
            .env("MW_CONSOLE_TOKEN", TOKEN)
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let addr = BufReader::new(server.0.stderr.take().unwrap())
        .lines()
        .map(Result::unwrap)
        .find_map(|line| {
            line.strip_prefix("console=http://")
                .map(|s| s.trim_end_matches('/').to_owned())
        })
        .unwrap();
    assert!(request(&addr, "/", "", "").1.contains("app.js"));
    assert!(request(&addr, "/app.js", "", "").1.contains("console.js"));
    assert!(request(&addr, "/console.js", "", "")
        .1
        .contains("/api/chronicle"));
    assert_eq!(request(&addr, "/api/chronicle", "bad", "").0, 401);
    let (status, data) = request(&addr, "/api/chronicle", TOKEN, "");
    assert_eq!(status, 200);
    assert!(data.contains("workshop") && data.contains("base:stone"));
    assert!(!data.contains("private") && !data.contains("base:hidden") && !data.contains("999"));
    assert_eq!(
        request(&addr, "/api/query", TOKEN, "!库存 base:wire workshop"),
        (200, "42".into())
    );
    for denied in [
        "!库存 base:wire private",
        "stock 1 base:wire 99",
        "!基地 workshop\nack 1 1",
        "grant 2 7",
        "!关机 workshop",
    ] {
        assert_eq!(request(&addr, "/api/query", TOKEN, denied).0, 403);
    }
    assert_eq!(request(&addr, "/api/chronicle", TOKEN, "").1, data);
    assert_eq!(dir.read("save"), before);
    drop(server);
}

#[test]
fn console_rejects_reserved_identity_and_short_or_missing_tokens_before_binding() {
    let dir = Temp::new();
    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = occupied.local_addr().unwrap().port().to_string();
    for (player, token, key) in [
        ("0", Some(TOKEN), "MW_CONSOLE_PLAYER"),
        ("7", None, "MW_CONSOLE_TOKEN"),
        ("7", Some("short"), "MW_CONSOLE_TOKEN"),
    ] {
        let mut command = dir.command();
        command
            .args(["--console", &port])
            .env("MW_CONSOLE_PLAYER", player)
            .env_remove("MW_CONSOLE_TOKEN");
        if let Some(value) = token {
            command.env("MW_CONSOLE_TOKEN", value);
        }
        let result = command.output().unwrap();
        let err = String::from_utf8(result.stderr).unwrap();
        assert!(!result.status.success());
        assert!(err.contains(key), "{err}");
        assert!(!err.contains(TOKEN));
    }
}
