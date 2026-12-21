//! 把联机玩家分片存进本地嵌入式数据库，每世界一库（#1238）。
//!
//! 只替换分片字节的落点：编码、索引和发布顺序仍由 [`mw_player_store::BlobPlayers`] 决定。
//! 分片是不可变记录，键里带玩家号、世界代和内容校验；世界清单里的索引决定读哪一条，
//! 数据库里多出来的未发布记录永远不会被读到。一次存档的全部分片在一个事务里提交，
//! 提交返回后才写索引。日志模式为 WAL，同步级别 FULL。
//!
//! 边界：本包不决定何时存档，不做网络同步、回放和备份。独服只对显式绑定的世界使用本包，
//! 默认仍是文件后端；备份直接复制库文件：独服在模拟线程上做备份，那时没有打开的库连接。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use mw_player_store::{PlayerError, BACKEND_DOMAIN};
use mw_save::generation::SaveIo;
use mw_save::{DirStore, SaveError, StateStore};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::collections::BTreeMap;

/// 数据库在世界目录里的文件名。
pub const FILE: &str = "players.db";
const FORMAT: &str = "mw-player-db 1";

fn db(error: rusqlite::Error) -> SaveError {
    SaveError::Io(std::io::Error::other(format!("玩家数据库：{error}")))
}

fn refused(why: &str) -> PlayerError {
    PlayerError::Invalid(format!("玩家数据库：{why}"))
}

/// 一个世界的玩家数据库。调用方须持有世界目录的独占写锁。
pub struct PlayerDb {
    conn: Connection,
    /// 写了临时名、还没改成正式名的内容。
    staged: BTreeMap<String, Vec<u8>>,
}

impl PlayerDb {
    /// 打开世界绑定的数据库。世界还没有绑定时建库，并把绑定写进当前批次，随世界一起发布。
    ///
    /// 已经绑定却找不到库、库属于别的世界、或世界已有文件后端的玩家时拒绝。
    pub fn open(world: &mut DirStore) -> Result<Self, PlayerError> {
        let bound = world.read_state(BACKEND_DOMAIN)?;
        let path = world.dir().join(FILE);
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
        if bound.is_none() {
            if world.batch_generation().is_none() {
                return Err(PlayerError::WrongBatch);
            }
            if world.read_state("authority-players")?.is_some() {
                return Err(refused("世界已有文件后端的玩家分片，不能直接改后端"));
            }
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let conn = Connection::open_with_flags(&path, flags).map_err(db)?;
        let mode: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .map_err(db)?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(refused("无法启用 WAL"));
        }
        conn.execute_batch(
            "PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS header (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS shards (name TEXT PRIMARY KEY, bytes BLOB NOT NULL);",
        )
        .map_err(db)?;
        // 新库随机取身份；上次建库后世界批次没发布时沿用库里已有的。
        conn.execute(
            "INSERT OR IGNORE INTO header (key, value)
             VALUES ('format', ?1), ('world', lower(hex(randomblob(16))))",
            [FORMAT],
        )
        .map_err(db)?;
        let header = |key: &str| -> Result<String, SaveError> {
            conn.query_row("SELECT value FROM header WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .map_err(db)
        };
        if header("format")? != FORMAT {
            return Err(refused("库格式版本不认识"));
        }
        let id = format!("{FORMAT}\n{}\n", header("world")?);
        match bound {
            Some(want) if want != id.as_bytes() => return Err(refused("库不属于这个世界")),
            Some(_) => {}
            None => world.write_state(BACKEND_DOMAIN, id.as_bytes())?,
        }
        Ok(Self {
            conn,
            staged: BTreeMap::new(),
        })
    }

    fn bytes(&self, name: &str) -> Result<Option<Vec<u8>>, SaveError> {
        if let Some(bytes) = self.staged.get(name) {
            return Ok(Some(bytes.clone()));
        }
        self.conn
            .query_row("SELECT bytes FROM shards WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db)
    }

    /// 本次存档的第一笔写入开启事务，[`SaveIo::fsync_dir`] 提交。
    fn begin(&self) -> Result<(), SaveError> {
        if self.conn.is_autocommit() {
            self.conn.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        }
        Ok(())
    }
}

impl SaveIo for PlayerDb {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        let mut query = self.conn.prepare("SELECT name FROM shards").map_err(db)?;
        let names = query.query_map([], |r| r.get(0)).map_err(db)?;
        names.collect::<Result<_, _>>().map_err(db)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        self.bytes(name)?
            .ok_or_else(|| SaveError::Corrupt(format!("玩家数据库缺记录 {name}")))
    }

    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        Ok(self.bytes(name)?.map(|b| b.len() as u64))
    }

    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.staged.insert(name.into(), bytes.to_vec());
        Ok(())
    }

    fn fsync_file(&mut self, _name: &str) -> Result<(), SaveError> {
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        let bytes = self.read(from)?;
        self.begin()?;
        // 正式记录不可覆盖：同键已存在时插入失败。
        self.conn
            .execute(
                "INSERT INTO shards (name, bytes) VALUES (?1, ?2)",
                rusqlite::params![to, bytes],
            )
            .map_err(db)?;
        self.staged.remove(from);
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.staged.remove(name);
        self.begin()?;
        self.conn
            .execute("DELETE FROM shards WHERE name = ?1", [name])
            .map_err(db)?;
        Ok(())
    }

    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        if !self.conn.is_autocommit() {
            self.conn.execute_batch("COMMIT").map_err(db)?;
        }
        Ok(())
    }
}
