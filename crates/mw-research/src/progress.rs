use crate::{
    codec::{Dec, Enc},
    Compute, DecodeError, DoneSet, ResearchGraph,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub research: String,
    pub progress_milli: u64,
    pub bench: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    None,
    NoSample,
    NoCompute,
    NotAvailable,
    AlreadyDone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueError {
    AlreadyDone,
    NotAvailable,
    Duplicate,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BenchInput {
    pub bench: u32,
    pub sample_present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabStep {
    pub finished: Vec<String>,
    pub pauses: Vec<(u32, Pause)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    pub job: Job,
    pub sample_present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lab {
    pub(crate) graph: ResearchGraph,
    pub(crate) done: DoneSet,
    pub(crate) queue: Vec<Pending>,
    pub scope: u32,
}

impl Lab {
    pub fn new(graph: ResearchGraph) -> Self {
        Self {
            graph,
            done: DoneSet::default(),
            queue: Vec::new(),
            scope: 0,
        }
    }

    pub fn enqueue(&mut self, bench: u32, research: &str) -> Result<(), QueueError> {
        if self.graph.get(research).is_none() {
            return Err(QueueError::Unknown);
        }
        if self.done.contains(research) {
            return Err(QueueError::AlreadyDone);
        }
        if !self.graph.available(research, &self.done) {
            return Err(QueueError::NotAvailable);
        }
        if self
            .queue
            .iter()
            .any(|p| p.job.bench == bench || p.job.research == research)
        {
            return Err(QueueError::Duplicate);
        }
        self.queue.push(Pending {
            job: Job {
                bench,
                research: research.into(),
                progress_milli: 0,
            },
            sample_present: true,
        });
        Ok(())
    }

    pub fn cancel(&mut self, bench: u32) {
        self.queue.retain(|p| p.job.bench != bench);
    }

    pub fn done(&self) -> &DoneSet {
        &self.done
    }

    pub fn job(&self, bench: u32) -> Option<&Job> {
        self.queue
            .iter()
            .find(|p| p.job.bench == bench)
            .map(|p| &p.job)
    }

    pub fn progress(&self, bench: u32) -> Option<Compute> {
        self.job(bench).map(|j| j.progress_milli / 1000)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = Enc::new(b'L');
        w.int(self.scope);
        self.done.write(&mut w);
        w.word(self.queue.len() as u64);
        for p in &self.queue {
            w.int(p.job.bench);
            w.string(&p.job.research);
            w.word(p.job.progress_milli);
            w.byte(p.sample_present.into());
        }
        w.finish()
    }

    pub fn decode(graph: ResearchGraph, b: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Dec::new(b, b'L')?;
        let mut lab = Self::new(graph);
        lab.scope = r.int()?;
        lab.done = DoneSet::read(&mut r)?;
        for id in lab.done.iter() {
            if lab.graph.get(id).is_none() || !lab.graph.blocked_by(id, &lab.done).is_empty() {
                return Err(DecodeError::Invalid);
            }
        }
        for _ in 0..r.word()? {
            let bench = r.int()?;
            let research = r.string()?;
            let progress = r.word()?;
            let sample = r.flag()?;
            lab.enqueue(bench, research)
                .map_err(|_| DecodeError::Invalid)?;
            let def = &lab.graph.nodes[research];
            if progress >= def.cost * 1000 || (!sample && def.sample.is_none()) {
                return Err(DecodeError::Invalid);
            }
            let p = lab.queue.last_mut().ok_or(DecodeError::Invalid)?;
            p.job.progress_milli = progress;
            p.sample_present = sample;
        }
        r.finish()?;
        Ok(lab)
    }
}

impl DoneSet {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Enc::new(b'D');
        self.write(&mut w);
        w.finish()
    }

    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Dec::new(b, b'D')?;
        let result = Self::read(&mut r)?;
        r.finish()?;
        Ok(result)
    }

    fn write(&self, w: &mut Enc) {
        w.word(self.0.len() as u64);
        for id in self.iter() {
            w.string(id);
        }
    }

    fn read(r: &mut Dec<'_>) -> Result<Self, DecodeError> {
        let mut result = Self::default();
        for _ in 0..r.word()? {
            let id = r.string()?;
            if id.is_empty() || result.0.last().is_some_and(|prev| prev.as_str() >= id) {
                return Err(DecodeError::Invalid);
            }
            result.0.insert(id.into());
        }
        Ok(result)
    }
}
