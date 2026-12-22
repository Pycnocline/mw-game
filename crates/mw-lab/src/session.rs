//! 一次运行里哪些实验生效，以及上次没正常跑完时的自动关闭。
//!
//! 目录里两个文件：`lab-enabled.txt` 记玩家打开的实验，每行一个编号；
//! `lab-armed` 在带实验启动时写下，确认运行正常后删掉。启动时它还在，
//! 说明上次带着实验崩了或卡死了，全部关掉。

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ENABLED: &str = "lab-enabled.txt";
const ARMED: &str = "lab-armed";

/// 一项实验的登记信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Experiment {
    /// 存盘和命令行用的编号，只含小写字母、数字和短横线。
    pub id: &'static str,
    /// 界面上的名称。
    pub title: &'static str,
    /// 一句话说明。
    pub summary: &'static str,
}

/// 本次运行的实验状态。
#[derive(Debug)]
pub struct Session {
    dir: PathBuf,
    known: &'static [Experiment],
    chosen: BTreeSet<String>,
    off: bool,
    failed: Vec<(&'static str, String)>,
    tripped: bool,
}

impl Session {
    /// 读出开关并布防。`off` 表示本次强制全关，玩家的选择原样保留。
    pub fn start(dir: &Path, known: &'static [Experiment], off: bool) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut chosen: BTreeSet<String> = match fs::read_to_string(dir.join(ENABLED)) {
            Ok(text) => text
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| known.iter().any(|e| e.id == l))
                .collect(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
            Err(e) => return Err(e),
        };
        // 强制全关时不碰布防标记，留给下一次正常启动判断。
        let tripped = !off && dir.join(ARMED).exists();
        if tripped {
            chosen.clear();
        }
        let session = Self {
            dir: dir.to_path_buf(),
            known,
            chosen,
            off,
            failed: Vec::new(),
            tripped,
        };
        if tripped {
            session.save()?;
            session.healthy()?;
        }
        if !off && !session.chosen.is_empty() {
            fs::write(dir.join(ARMED), "")?;
        }
        Ok(session)
    }

    /// 上次带实验的运行没有正常结束，这次已全部关掉。
    pub fn tripped(&self) -> bool {
        self.tripped
    }

    /// 登记过的实验。
    pub fn known(&self) -> &'static [Experiment] {
        self.known
    }

    /// 玩家是否打开了这一项（不代表本次生效）。
    pub fn chosen(&self, id: &str) -> bool {
        self.chosen.contains(id)
    }

    /// 本次是否生效：打开了、没有强制全关、也没有初始化失败。
    pub fn active(&self, id: &str) -> bool {
        !self.off && self.chosen(id) && !self.failed.iter().any(|(f, _)| *f == id)
    }

    /// 打开或关闭一项并存盘。编号不认识时返回 `false`。
    pub fn set(&mut self, id: &str, on: bool) -> io::Result<bool> {
        let Some(experiment) = self.known.iter().find(|e| e.id == id) else {
            return Ok(false);
        };
        if on {
            self.chosen.insert(experiment.id.to_string());
            self.failed.retain(|(f, _)| *f != id);
            if !self.off {
                fs::write(self.dir.join(ARMED), "")?;
            }
        } else {
            self.chosen.remove(id);
        }
        self.save()?;
        Ok(true)
    }

    /// 实验初始化或运行出错：本次改用默认实现，记下原因给界面显示。
    pub fn fail(&mut self, id: &str, reason: impl Into<String>) {
        if let Some(e) = self.known.iter().find(|e| e.id == id) {
            self.failed.retain(|(f, _)| *f != id);
            self.failed.push((e.id, reason.into()));
        }
    }

    /// 这一项本次失败的原因。
    pub fn failure(&self, id: &str) -> Option<&str> {
        self.failed
            .iter()
            .find(|(f, _)| *f == id)
            .map(|(_, r)| r.as_str())
    }

    /// 确认本次运行正常（跑够一段时间或正常退出时调用），撤掉布防标记。
    pub fn healthy(&self) -> io::Result<()> {
        match fs::remove_file(self.dir.join(ARMED)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn save(&self) -> io::Result<()> {
        let mut text = String::new();
        for id in &self.chosen {
            text.push_str(id);
            text.push('\n');
        }
        fs::write(self.dir.join(ENABLED), text)
    }
}
