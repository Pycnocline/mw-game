//! 记住的服务器与账号，存在存档目录的 `servers.txt`，最近用过的在前。
//! 每行：地址、账号、服务器指纹、登录凭证（失效时为 `-`）、协议，用制表符分隔。

use mw_ui::ConnectMode;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;

const MAX_ENTRIES: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub addr: String,
    pub name: String,
    pub pin: String,
    pub token: Option<[u8; 32]>,
    pub mode: ConnectMode,
}

fn path() -> Option<PathBuf> {
    Some(crate::storage::directory().ok()?.join("servers.txt"))
}

fn parse(line: &str) -> Option<Entry> {
    let mut f = line.split('\t');
    let (addr, name, pin, token) = (f.next()?, f.next()?, f.next()?, f.next()?);
    let token = (token.len() == 64 && token.is_ascii()).then(|| {
        let mut out = [0; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&token[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(out)
    });
    Some(Entry {
        addr: addr.to_owned(),
        name: name.to_owned(),
        pin: pin.to_owned(),
        token: token.flatten(),
        mode: match f.next() {
            Some("quic") => ConnectMode::Quic,
            Some("tcp") => ConnectMode::Tcp,
            _ => ConnectMode::Auto,
        },
    })
}

fn format(entries: &[Entry]) -> String {
    let mut text = String::new();
    for e in entries {
        let _ = write!(text, "{}\t{}\t{}\t", e.addr, e.name, e.pin);
        match e.token {
            Some(token) => token.iter().for_each(|b| {
                let _ = write!(text, "{b:02x}");
            }),
            None => text.push('-'),
        }
        text.push_str(match e.mode {
            ConnectMode::Auto => "\tauto\n",
            ConnectMode::Quic => "\tquic\n",
            ConnectMode::Tcp => "\ttcp\n",
        });
    }
    text
}

fn put(entries: &mut Vec<Entry>, entry: Entry) {
    entries.retain(|e| e.addr != entry.addr || e.name != entry.name);
    entries.insert(0, entry);
    entries.truncate(MAX_ENTRIES);
}

pub(super) fn load() -> Vec<Entry> {
    let text = path().and_then(|p| fs::read_to_string(p).ok());
    text.unwrap_or_default().lines().filter_map(parse).collect()
}

/// 写不下只是下次要重新输密码，不阻止进服。
pub(super) fn remember(
    addr: &str,
    name: &str,
    pin: &str,
    token: Option<[u8; 32]>,
    mode: ConnectMode,
) {
    let Some(path) = path() else { return };
    let mut entries = load();
    put(
        &mut entries,
        Entry {
            addr: addr.to_owned(),
            name: name.to_owned(),
            pin: pin.to_owned(),
            token,
            mode,
        },
    );
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&tmp)?.write_all(format(&entries).as_bytes())?;
        fs::rename(&tmp, &path)
    };
    if let Err(error) = write() {
        eprintln!("cannot remember login: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_round_trip_and_newest_login_comes_first() {
        let entry = |addr: &str, name: &str, token| Entry {
            addr: addr.into(),
            name: name.into(),
            pin: "ab".into(),
            token,
            mode: ConnectMode::Tcp,
        };
        let mut list = vec![];
        put(&mut list, entry("a", "林间", Some([7; 32])));
        put(&mut list, entry("b", "rock", None));
        put(&mut list, entry("a", "林间", Some([9; 32])));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].token, Some([9; 32]));
        let text = format(&list);
        let back: Vec<_> = text.lines().filter_map(parse).collect();
        assert_eq!(back, list);
    }
}
