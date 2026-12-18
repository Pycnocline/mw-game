//! 通过实际运行器装配产线，验证断点续算、干预命令边界及模块禁用。
use std::fs;
use std::process::Command;

const LOG: &str = "0 1 1 0 base:power supply 0 20
0 1 2 1 base:power demand 0 20
0 1 3 0 base:machine place_machine 1 2 3 1 1 200
0 1 4 1 base:machine insert 1 2 3 1 120
0 1 5 2 base:machine order 1 2 3 1 60
";

fn cli(args: &[&str], ok: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mw-headless"))
        .args(["--modules", "line"])
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.success(), ok, "{err}");
    if ok {
        String::from_utf8(out.stdout).unwrap()
    } else {
        err
    }
}

#[test]
fn host_saves_only_the_clock_reached_and_never_skips_a_command() {
    let root = std::env::temp_dir().join(format!("mw-offline-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("line.cmd");
    let dir = root.join("save");
    let file = path.to_str().unwrap();
    let save = dir.to_str().unwrap();
    fs::write(file, LOG).unwrap();
    let exact = cli(&["--log", file, "--steps", "510"], true);
    let cut = cli(
        &[
            "--log",
            file,
            "--steps",
            "1",
            "--offline-to",
            "25500",
            "--offline-budget",
            "1",
            "--save",
            save,
        ],
        true,
    );
    assert!(
        cut.contains("offline reached_ms=25050 done=false steps=1 jumps=1 events=0"),
        "{cut}"
    );
    let mut last = String::new();
    for _ in 0..2 {
        let resumed = cli(
            &[
                "--load",
                save,
                "--save",
                save,
                "--threads",
                "4",
                "--steps",
                "0",
                "--offline-to",
                "25500",
            ],
            true,
        );
        assert!(resumed.contains("machine input=68 output=25 running=1 progress_ms=Some(500) eta_ms=Some(60000) energy=510000"),"{resumed}");
        assert_eq!(resumed.lines().last(), exact.lines().last());
        last = resumed;
    }
    assert!(last.contains("steps=0 jumps=0 events=0"));
    let disabled = cli(
        &[
            "--load",
            save,
            "--steps",
            "0",
            "--offline-to",
            "26500",
            "--disable",
            "base:settle",
        ],
        false,
    );
    assert!(disabled.contains("追帧"));
    fs::write(file, format!("{LOG}4 1 6 5 base:power supply 0 0\n")).unwrap();
    let guarded = cli(
        &["--log", file, "--steps", "1", "--offline-to", "25500"],
        false,
    );
    assert!(guarded.contains("尚未回放的命令"));
    fs::write(
        file,
        format!("{LOG}0 1 6 0 base:settle policy 2500\n0 1 7 1 base:settle touch 0\n"),
    )
    .unwrap();
    let capped = cli(
        &[
            "--log",
            file,
            "--steps",
            "1",
            "--offline-to",
            "25500",
            "--save",
            root.join("cap").to_str().unwrap(),
        ],
        true,
    );
    assert!(capped.contains("reached_ms=2500 done=true"));
    assert!(capped.contains("dormant=true"));
    let capped = cli(
        &[
            "--load",
            root.join("cap").to_str().unwrap(),
            "--steps",
            "0",
            "--offline-to",
            "25500",
        ],
        true,
    );
    assert!(capped.contains("reached_ms=2500 done=true steps=0"));
    fs::remove_dir_all(root).unwrap();
}
