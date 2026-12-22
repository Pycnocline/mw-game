//! `mw-showcase`：把样板场景生成成可直接载入的存档。
//! ```text
//! mw-showcase --out DIR --vista all|标识
//! ```
//! 景观标识见 `mw_worldgen::Vista`，每处一个存档 `DIR/<标识>/`；`all` 生成全部景观。
//! `campus-all`、`campus-<标识>` 生成样板厂区，`campus-nuclear` 生成正在运转的核电站。

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "mw-showcase --out DIR --vista all|标识";

fn run() -> Result<(), String> {
    let (mut out, mut vista) = (None::<PathBuf>, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} 缺少参数"));
        match flag.as_str() {
            "--out" => out = Some(value()?.into()),
            "--vista" => vista = Some(value()?),
            _ => return Err(format!("未知参数 {flag}\n{USAGE}")),
        }
    }
    let (Some(out), Some(vista)) = (out, vista) else {
        return Err(USAGE.into());
    };
    mw_showcase::vista::build_named(&vista, &out)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
