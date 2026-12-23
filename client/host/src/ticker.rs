//! 推进线程：按固定节拍推进服务，到时间就发起后台存档。落后时顺延，不补拍。

use crate::cheats::Switch;
use crate::Problem;
use mw_network::authority::AuthorityService;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// 一拍多长，和服务端的固定步长一致。
const BEAT: Duration = Duration::from_millis(50);

#[derive(Default)]
struct Wish {
    paused: bool,
    stop: bool,
    problems: Vec<Problem>,
}

#[derive(Default)]
struct Shared {
    wish: Mutex<Wish>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Wish> {
        self.wish.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, change: impl FnOnce(&mut Wish)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    /// 等到 `at`，暂停时一直等。该停了返回 `None`，否则返回中途是否暂停过。
    fn wait(&self, at: Instant) -> Option<bool> {
        let mut wish = self.lock();
        let mut rested = false;
        loop {
            if wish.stop {
                return None;
            }
            let now = Instant::now();
            if wish.paused {
                rested = true;
                wish = self
                    .changed
                    .wait(wish)
                    .unwrap_or_else(PoisonError::into_inner);
            } else if rested || now >= at {
                return Some(rested);
            } else {
                let left = at - now;
                wish = self
                    .changed
                    .wait_timeout(wish, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
    }
}

pub(crate) struct Ticker {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

impl Ticker {
    pub(crate) fn start(
        service: Arc<AuthorityService>,
        dir: PathBuf,
        autosave: Duration,
        switch: Switch,
    ) -> Result<Self, String> {
        let shared = Arc::<Shared>::default();
        let run = Run {
            service,
            dir,
            autosave,
            switch,
            shared: Arc::clone(&shared),
            since_save: Duration::ZERO,
            stuck: false,
            writing: None,
        };
        let thread = std::thread::Builder::new()
            .name("mw-local-tick".into())
            .spawn(move || run.run())
            .map_err(|e| e.to_string())?;
        Ok(Self { shared, thread })
    }

    pub(crate) fn set_paused(&self, paused: bool) {
        self.shared.tell(|w| w.paused = paused);
    }

    pub(crate) fn problems(&self) -> Vec<Problem> {
        std::mem::take(&mut self.shared.lock().problems)
    }

    /// 停下并等线程结束，返回还没取走的问题。
    pub(crate) fn stop(self) -> Vec<Problem> {
        self.shared.tell(|w| w.stop = true);
        let _ = self.thread.join();
        std::mem::take(&mut self.shared.lock().problems)
    }
}

struct Run {
    service: Arc<AuthorityService>,
    dir: PathBuf,
    autosave: Duration,
    switch: Switch,
    shared: Arc<Shared>,
    /// 上次发起存档后走了多久，不含暂停。
    since_save: Duration,
    /// 推进出过错，不再推进，只管存档。
    stuck: bool,
    writing: Option<Receiver<Result<(), anyhow::Error>>>,
}

impl Run {
    fn run(mut self) {
        let mut last = Instant::now();
        while let Some(rested) = self.shared.wait(last + BEAT) {
            let now = Instant::now();
            if !rested {
                self.since_save += now - last;
            }
            last = now;
            if !self.stuck {
                if let Err(e) = self.service.tick() {
                    self.stuck = true;
                    self.report(Problem::Stopped(format!("{e:#}")));
                }
            }
            self.note_switch();
            self.collect();
            if self.since_save >= self.autosave && self.writing.is_none() {
                match self.service.save_behind(&self.dir) {
                    // 这一拍存不了，下一拍再试。
                    Ok(None) => continue,
                    Ok(outcome) => self.writing = outcome,
                    Err(e) => self.report(Problem::Save(format!("{e:#}"))),
                }
                self.since_save = Duration::ZERO;
            }
        }
        self.note_switch();
        self.collect();
    }

    fn note_switch(&mut self) {
        if let Err(e) = self.switch.note() {
            self.report(Problem::Save(e.to_string()));
        }
    }

    /// 后台存档写完了就看结果。被同步存档收走的，结果也从这里来。
    fn collect(&mut self) {
        match self.writing.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Err(TryRecvError::Disconnected) | Ok(Ok(()))) => self.writing = None,
            Some(Ok(Err(e))) => {
                self.writing = None;
                self.report(Problem::Save(format!("{e:#}")));
            }
        }
    }

    fn report(&self, problem: Problem) {
        self.shared.lock().problems.push(problem);
    }
}
