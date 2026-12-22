//! 账号文件：一行一个账号，整份写临时文件后改名替换。里面只有慢哈希和凭证摘要。

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::num::NonZeroU32;
use std::path::Path;

#[derive(Clone)]
pub(crate) struct Record {
    pub player: u64,
    pub name: String,
    pub iterations: NonZeroU32,
    pub salt: [u8; 16],
    pub hash: [u8; 32],
    /// 仍有效的登录凭证摘要，最旧的在前。
    pub tokens: Vec<[u8; 32]>,
}

fn hex(out: &mut String, bytes: &[u8]) {
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn parse(line: &str) -> Option<Record> {
    let mut f = line.split(' ');
    let (player, name) = (f.next()?.parse().ok()?, f.next()?.to_owned());
    let iterations = f.next()?.parse().ok()?;
    let (salt, hash) = (unhex(f.next()?)?, unhex(f.next()?)?);
    let tokens = f.map(unhex).collect::<Option<_>>()?;
    Some(Record {
        player,
        name,
        iterations,
        salt,
        hash,
        tokens,
    })
}

/// 文件不存在时是空表；任何一行读不懂都拒绝加载，避免覆盖掉账号。
pub(crate) fn load(path: &Path) -> io::Result<Vec<Record>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty())
        .map(|(i, line)| {
            parse(line).ok_or_else(|| {
                let message = format!("invalid account file line {}", i + 1);
                io::Error::new(io::ErrorKind::InvalidData, message)
            })
        })
        .collect()
}

pub(crate) fn save<'a>(path: &Path, records: impl Iterator<Item = &'a Record>) -> io::Result<()> {
    let mut text = String::new();
    for r in records {
        let _ = write!(text, "{} {} {} ", r.player, r.name, r.iterations);
        hex(&mut text, &r.salt);
        text.push(' ');
        hex(&mut text, &r.hash);
        for token in &r.tokens {
            text.push(' ');
            hex(&mut text, token);
        }
        text.push('\n');
    }
    let tmp = path.with_extension("tmp");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}
