use mw_core::PowerCommand;
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub const LOG_FORMAT: &str = "mw-game/command-log/v1";
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub at_ms: u64,
    pub seq: u64,
    pub kind: String,
    pub args: BTreeMap<String, i64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLog {
    pub target: String,
    pub seed: i64,
    pub entries: Vec<LogEntry>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum LogError {
    BadHeader,
    BadLine(usize),
    OutOfOrder(usize),
    DuplicateKey(usize),
    UnknownField(usize),
}

fn unknown(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|m| m.keys().any(|k| !keys.contains(&k.as_str())))
}

impl CommandLog {
    pub fn parse(text: &str) -> Result<Self, LogError> {
        use LogError::*;
        let mut rows = text.lines();
        let header: Value =
            serde_json::from_str(rows.next().ok_or(BadHeader)?).map_err(|_| BadHeader)?;
        if header["format"] != LOG_FORMAT {
            return Err(BadHeader);
        }
        if unknown(&header, &["format", "seed", "target"]) {
            return Err(UnknownField(1));
        }
        let target = header["target"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(BadHeader)?
            .into();
        let seed = header["seed"].as_i64().ok_or(BadHeader)?;
        let mut log = Self {
            target,
            seed,
            entries: vec![],
        };
        for (i, s) in rows.enumerate() {
            let line = i + 2;
            let bad = || BadLine(line);
            let v: Value = serde_json::from_str(s).map_err(|_| bad())?;
            if unknown(&v, &["at_ms", "seq", "kind", "args"]) {
                return Err(UnknownField(line));
            }
            let mut args = BTreeMap::new();
            if let Some(a) = v.get("args") {
                for (k, n) in a.as_object().ok_or_else(bad)? {
                    args.insert(k.clone(), n.as_i64().ok_or_else(bad)?);
                }
            }
            log.entries.push(LogEntry {
                at_ms: v["at_ms"].as_u64().ok_or_else(bad)?,
                seq: v["seq"].as_u64().ok_or_else(bad)?,
                kind: v["kind"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(bad)?
                    .into(),
                args,
            });
        }
        log.validate()?;
        Ok(log)
    }
    pub fn validate(&self) -> Result<(), LogError> {
        let mut prev = None;
        for (i, e) in self.entries.iter().enumerate() {
            let key = (e.at_ms, e.seq);
            if e.kind.is_empty() {
                return Err(LogError::BadLine(i + 2));
            }
            if prev == Some(key) {
                return Err(LogError::DuplicateKey(i + 2));
            }
            if prev.is_some_and(|k| key < k) {
                return Err(LogError::OutOfOrder(i + 2));
            }
            prev = Some(key);
        }
        Ok(())
    }
    pub fn to_text(&self) -> String {
        let mut out =
            json!({"format":LOG_FORMAT,"target":self.target,"seed":self.seed}).to_string();
        out.push('\n');
        for e in &self.entries {
            let mut v = json!({"at_ms":e.at_ms,"seq":e.seq,"kind":e.kind});
            if !e.args.is_empty() {
                v["args"] = json!(e.args)
            }
            out.push_str(&v.to_string());
            out.push('\n');
        }
        out
    }
    pub fn from_fixture_commands(cmds: &[(u64, u64, &str)]) -> Result<Self, LogError> {
        let entries = cmds
            .iter()
            .map(|&(at_ms, seq, kind)| LogEntry {
                at_ms,
                seq,
                kind: kind.into(),
                args: BTreeMap::new(),
            })
            .collect();
        let log = Self {
            entries,
            seed: 0,
            target: "order-line".into(),
        };
        log.validate()?;
        Ok(log)
    }
    pub fn to_power_commands(&self) -> Result<Vec<PowerCommand>, LogError> {
        self.validate()?;
        self.entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                if !e.args.is_empty() {
                    return Err(LogError::BadLine(i + 2));
                }
                let powered = match e.kind.as_str() {
                    "press_on" => true,
                    "press_off" => false,
                    _ => return Err(LogError::BadLine(i + 2)),
                };
                Ok(PowerCommand {
                    at_ms: e.at_ms,
                    seq: e.seq,
                    powered,
                })
            })
            .collect()
    }
}
