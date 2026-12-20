//! 单机玩家的宿主记录：背包与模式、体征、饮食三段文本，随世界同代保存在
//! 一个状态域里。
//!
//! 旧版桌面把它们写在世界目录的 `player.json`、`vitals.txt`、`diet.txt`。
//! 状态域不存在时，开档从这三个文件一次性导入，导入只读、不改动原文件，
//! 下次保存把记录写进当代，之后以域为准，不再读旧文件。导入前失败不写任何东西，
//! 原文件还在，下次开档重试。

use mw_save::StateStore;
use std::path::{Path, PathBuf};

/// 记录所在的状态域。
pub const PLAYER_DOMAIN: &str = "host-player";
const MAGIC: &[u8; 4] = b"MWHP";
const VERSION: u8 = 1;
const LEGACY_FILES: [&str; 3] = ["player.json", "vitals.txt", "diet.txt"];

/// 三段文本，`None` 表示这一段没有存过。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerRecord {
    /// `player.json` v1 载荷，见 [`PlayerHost::encode`](crate::PlayerHost::encode)。
    pub player: Option<String>,
    /// `mw-vitals` 文本。旧文件可能带个人重生点首行，由读取方剥掉。
    pub vitals: Option<String>,
    /// `mw-diet` 文本。
    pub diet: Option<String>,
}

/// 记录从哪里来。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordSource {
    /// 新世界，或没有任何玩家文件。
    Fresh,
    /// 已经在状态域里。
    Domain,
    /// 来自旧侧车文件，下次保存才会写入状态域。
    Legacy(PathBuf),
}

/// 开档读到的记录和来源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRecordLoad {
    /// 记录内容。
    pub record: PlayerRecord,
    /// 来源。
    pub source: RecordSource,
}

impl Default for PlayerRecordLoad {
    fn default() -> Self {
        Self {
            record: PlayerRecord::default(),
            source: RecordSource::Fresh,
        }
    }
}

impl PlayerRecord {
    /// 编码为状态域内容。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.push(VERSION);
        for part in [&self.player, &self.vitals, &self.diet] {
            match part {
                None => out.push(0),
                Some(text) => {
                    out.push(1);
                    out.extend((text.len() as u32).to_le_bytes());
                    out.extend(text.as_bytes());
                }
            }
        }
        out
    }

    /// 解码。魔数、版本、长度、编码或多余字节任一不对都拒绝。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let rest = bytes
            .strip_prefix(MAGIC)
            .ok_or("魔数不对")?
            .split_first()
            .filter(|(v, _)| **v == VERSION)
            .ok_or("版本不认识")?
            .1;
        let mut rest = rest;
        let mut parts: [Option<String>; 3] = [None, None, None];
        for part in &mut parts {
            let (flag, tail) = rest.split_first().ok_or("内容被截断")?;
            rest = tail;
            match flag {
                0 => {}
                1 => {
                    let (len, tail) = rest.split_first_chunk::<4>().ok_or("内容被截断")?;
                    let len = u32::from_le_bytes(*len) as usize;
                    let (text, tail) = tail.split_at_checked(len).ok_or("内容被截断")?;
                    *part = Some(String::from_utf8(text.to_vec()).map_err(|e| e.to_string())?);
                    rest = tail;
                }
                _ => return Err("标记不对".into()),
            }
        }
        if !rest.is_empty() {
            return Err("尾部有多余字节".into());
        }
        let [player, vitals, diet] = parts;
        Ok(Self {
            player,
            vitals,
            diet,
        })
    }
}

/// 开档时读取：先看状态域，没有再导入旧文件。域里的内容坏了就整次拒开，不当作首次。
pub(crate) fn load(store: &mut mw_save::DirStore, dir: &Path) -> Result<PlayerRecordLoad, String> {
    if let Some(bytes) = store.read_state(PLAYER_DOMAIN).map_err(|e| e.to_string())? {
        let record = PlayerRecord::decode(&bytes)
            .map_err(|e| format!("存档里的玩家记录（{PLAYER_DOMAIN}）无法读取：{e}"))?;
        return Ok(PlayerRecordLoad {
            record,
            source: RecordSource::Domain,
        });
    }
    import_legacy(dir)
}

fn import_legacy(dir: &Path) -> Result<PlayerRecordLoad, String> {
    let read = |name: &str| match std::fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("读取 {name} 失败：{e}")),
    };
    let text = |name: &str| {
        read(name)?
            .map(|b| String::from_utf8(b).map_err(|e| format!("{name} 不是文本：{e}")))
            .transpose()
    };
    // 无法读取的文件拒开，原文件不动，下次重试。玩家文件不是文本时按损坏文本交给
    // 界面隔离原件。
    let player = read(LEGACY_FILES[0])?.map(|b| String::from_utf8_lossy(&b).into_owned());
    let record = PlayerRecord {
        player,
        vitals: text(LEGACY_FILES[1])?,
        diet: text(LEGACY_FILES[2])?,
    };
    if record == PlayerRecord::default() {
        return Ok(PlayerRecordLoad::default());
    }
    Ok(PlayerRecordLoad {
        record,
        source: RecordSource::Legacy(dir.to_path_buf()),
    })
}

/// 在同一批次里写入状态域。
pub(crate) fn write(store: &mut dyn StateStore, bytes: &[u8]) -> Result<(), String> {
    store
        .write_state(PLAYER_DOMAIN, bytes)
        .map_err(|e| format!("{PLAYER_DOMAIN}：{e}"))
}

/// 开档读到的记录，加上宿主下一次保存要写的内容。
#[derive(Default)]
pub(crate) struct PlayerSlot {
    pub(crate) loaded: PlayerRecordLoad,
    staged: Option<Vec<u8>>,
}

impl PlayerSlot {
    pub(crate) fn new(loaded: PlayerRecordLoad) -> Self {
        Self {
            loaded,
            staged: None,
        }
    }

    /// 随下一次存档写入状态域的内容；没有暂存时不碰状态域。
    pub(crate) fn write(&self, store: &mut dyn StateStore) -> Result<(), String> {
        self.staged.as_deref().map_or(Ok(()), |b| write(store, b))
    }
}

impl crate::VoxelGame {
    /// 开档读到的单机玩家记录。来源为旧侧车文件时尚未写入状态域。
    pub fn player_record(&self) -> &PlayerRecordLoad {
        &self.player_slot.loaded
    }

    /// 暂存当前宿主状态，随下一次 [`save`](Self::save) 同代写入状态域。
    /// 暂存后原旧文件不再被读取，也不再被写入。
    pub fn stage_player_record(&mut self, record: &PlayerRecord) {
        self.player_slot.staged = Some(record.encode());
    }
}

#[cfg(test)]
mod tests;
