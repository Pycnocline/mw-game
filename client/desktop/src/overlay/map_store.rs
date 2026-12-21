//! 地图的分区域存盘：每块区域一个文件，只写改过的，写盘在后台线程。
//!
//! 文件在世界目录下，主维度 `map.<rx>.<rz>.bin`，其余维度 `map.<slug>.<rx>.<rz>.bin`。
//! 先写临时文件再换名，中途退出不会留下半份。这些文件在存档清单之外，孤儿回收不碰。

use super::persist::is_main;
use mw_map::{MapCache, Region, RegionPos};
use mw_ui::i18n::tr_args;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

struct Job {
    path: PathBuf,
    region: Arc<Region>,
    /// 交给写盘线程的先后序号。
    turn: u64,
}

/// 一次写盘的结果；失败时把任务交还，下次存盘再试。
type Done = Result<(), (Job, String)>;

struct Writer {
    jobs: Sender<Job>,
    done: Receiver<Done>,
    thread: JoinHandle<()>,
}

/// 地图文件的读写。没有世界目录时什么都不存。
pub(super) struct MapStore {
    dir: Option<PathBuf>,
    /// 第一次有东西要写时才开线程。
    writer: Option<Writer>,
    in_flight: usize,
    /// 每个文件最近一次交出去的序号。更早的一份写失败时不再重试，免得旧内容盖掉新内容。
    latest: BTreeMap<PathBuf, u64>,
    turn: u64,
    /// 写失败、等着重试的任务，按文件只留最新一份。
    retry: BTreeMap<PathBuf, Arc<Region>>,
}

fn prefix(slug: &str) -> String {
    if is_main(slug) {
        "map".into()
    } else {
        format!("map.{slug}")
    }
}

/// `map.<rx>.<rz>.bin` 去掉 `prefix` 后的区域坐标；别的文件给 `None`。
fn region_pos(name: &str, prefix: &str) -> Option<RegionPos> {
    let rest = name.strip_prefix(prefix)?.strip_prefix('.')?;
    let (x, z) = rest.strip_suffix(".bin")?.split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}

fn write(job: &Job) -> std::io::Result<()> {
    let tmp = job.path.with_extension("bin.tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(&job.region.to_bytes())?;
    file.sync_all()?;
    std::fs::rename(&tmp, &job.path)
}

fn spawn() -> std::io::Result<Writer> {
    let (jobs, todo) = channel::<Job>();
    let (report, done) = channel();
    let thread = std::thread::Builder::new()
        .name("map-writer".into())
        .spawn(move || {
            for job in todo {
                let result = write(&job).map_err(|e| (job, e.to_string()));
                if report.send(result).is_err() {
                    break;
                }
            }
        })?;
    Ok(Writer { jobs, done, thread })
}

impl MapStore {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            writer: None,
            in_flight: 0,
            latest: BTreeMap::new(),
            turn: 0,
            retry: BTreeMap::new(),
        }
    }

    /// 读回一个维度已探索的地图。先等在写的文件落盘（没写成的留着，
    /// 由下一次存盘报告），读不出的区域从空白开始。
    pub fn load(&mut self, slug: &str) -> MapCache {
        let mut cache = MapCache::default();
        self.collect(true);
        let Some(dir) = &self.dir else {
            return cache;
        };
        let prefix = prefix(slug);
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Some(at) = entry
                .file_name()
                .to_str()
                .and_then(|n| region_pos(n, &prefix))
            else {
                continue;
            };
            match std::fs::read(entry.path()).map(|b| Region::from_bytes(&b)) {
                Ok(Some(region)) => cache.restore(at, region),
                bad => eprintln!("地图区域读不出 {}：{bad:?}", entry.path().display()),
            }
        }
        // 上次没写成的区域以内存里的为准。
        for (path, region) in &self.retry {
            let name = path.file_name().and_then(|n| n.to_str());
            if let Some(at) = name.and_then(|n| region_pos(n, &prefix)) {
                cache.restore(at, (**region).clone());
            }
        }
        cache
    }

    /// 把改过的区域交给写盘线程。`durable` 时等全部落盘，只报告到最后仍没写成的；
    /// 否则写盘失败由下一次调用报告。
    pub fn save(&mut self, slug: &str, cache: &mut MapCache, durable: bool) -> Vec<String> {
        let Some(dir) = self.dir.clone() else {
            return Vec::new();
        };
        // 等落盘时先收齐在写的，失败的并入这一次重试，之前的错误就不必再报。
        let mut errors = self.collect(durable);
        if durable {
            errors.clear();
        }
        let prefix = prefix(slug);
        for ((x, z), region) in cache.take_changed() {
            self.retry
                .insert(dir.join(format!("{prefix}.{x}.{z}.bin")), region);
        }
        errors.extend(self.send());
        if durable {
            errors.extend(self.collect(true));
        }
        errors.sort();
        errors.dedup();
        let errors = errors.into_iter().map(|e| report(&dir, &e));
        errors.collect()
    }

    /// 把等着写的都交给写盘线程；线程开不起来或已退出时留着，返回原因。
    fn send(&mut self) -> Option<String> {
        if self.retry.is_empty() {
            return None;
        }
        if self.writer.is_none() {
            match spawn() {
                Ok(w) => self.writer = Some(w),
                Err(e) => return Some(e.to_string()),
            }
        }
        let writer = self.writer.as_ref()?;
        while let Some((path, region)) = self.retry.pop_first() {
            self.turn += 1;
            let turn = self.turn;
            let job = Job {
                path: path.clone(),
                region,
                turn,
            };
            if let Err(lost) = writer.jobs.send(job) {
                self.retry.insert(path, lost.0.region);
                self.writer = None;
                self.in_flight = 0;
                return Some("map-writer".into());
            }
            self.latest.insert(path, turn);
            self.in_flight += 1;
        }
        None
    }

    /// 收写盘结果，失败的留着重试。`all` 时等到没有在写的为止。
    fn collect(&mut self, all: bool) -> Vec<String> {
        let mut errors = Vec::new();
        while self.in_flight > 0 {
            let Some(w) = &self.writer else { break };
            let done = if all {
                w.done.recv().ok()
            } else {
                w.done.try_recv().ok()
            };
            let Some(done) = done else { break };
            self.in_flight -= 1;
            if let Err((job, e)) = done {
                if self.latest.get(&job.path) == Some(&job.turn) {
                    self.retry.insert(job.path, job.region);
                    errors.push(e);
                }
            }
        }
        errors
    }
}

fn report(dir: &Path, err: &str) -> String {
    let msg = tr_args(
        "desk.persist.map_write",
        &[("path", &dir.display().to_string()), ("err", err)],
    );
    eprintln!("{msg}");
    msg
}

impl Drop for MapStore {
    /// 离开这一局时等在写的文件写完。
    fn drop(&mut self) {
        if let Some(w) = self.writer.take() {
            drop(w.jobs);
            let _ = w.thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
