use crate::MigrateError;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn normalize_domain(domain: &str) -> String {
    domain.replace(':', "-")
}

fn normalize_scope(scope: &Scope) -> Scope {
    match scope {
        Scope::State(domain) => Scope::State(normalize_domain(domain)),
        other => other.clone(),
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Meta,
    Region,
    State(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionEntry {
    pub pos: [i32; 3],
    pub data: Vec<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    Meta(String),
    Region(Vec<RegionEntry>),
    State(Vec<u8>),
}
pub struct Context<'a> {
    pub meta_text: &'a str,
}
pub trait Migration: Send {
    fn scope(&self) -> Scope;
    fn from(&self) -> u32;
    fn apply(&self, input: Payload, cx: &Context) -> Result<Payload, MigrateError>;
}
#[derive(Default)]
pub struct Registry {
    steps: BTreeMap<(Scope, u32), Box<dyn Migration>>,
}
impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, m: Box<dyn Migration>) -> Result<(), MigrateError> {
        if m.from() == u32::MAX {
            return Err(MigrateError::BadOutput);
        }
        let key = (normalize_scope(&m.scope()), m.from());
        if self.steps.contains_key(&key) {
            return Err(MigrateError::Duplicate);
        }
        self.steps.insert(key, m);
        Ok(())
    }
    /// Modules may register in any order. Require a complete path before any write.
    pub fn plan(
        &self,
        scope: &Scope,
        from: u32,
        to: u32,
    ) -> Result<Vec<&dyn Migration>, MigrateError> {
        let gap = |at| MigrateError::NoPath {
            scope: scope.clone(),
            at,
        };
        if from > to {
            return Err(gap(from));
        }
        let key_scope = normalize_scope(scope);
        let mut steps = Vec::new();
        for at in from..to {
            let step = self
                .steps
                .get(&(key_scope.clone(), at))
                .ok_or_else(|| gap(at))?;
            steps.push(step.as_ref());
        }
        Ok(steps)
    }
}
pub fn builtin() -> Registry {
    Registry::default()
}

pub struct RenameBlocks {
    pub from: u32,
    pub renames: Vec<(String, String)>,
}
impl Migration for RenameBlocks {
    fn from(&self) -> u32 {
        self.from
    }
    fn scope(&self) -> Scope {
        Scope::Meta
    }
    fn apply(&self, input: Payload, _: &Context) -> Result<Payload, MigrateError> {
        let bad = || MigrateError::BadOutput;
        let Payload::Meta(text) = input else {
            return Err(bad());
        };
        let mut lines = text.split_inclusive('\n');
        let first = lines.next().ok_or_else(bad)?;
        if crate::codec::meta_version(&text) != Some(self.from) {
            return Err(bad());
        }
        let newline = if first.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut out = format!(
            "mw-world-save {}{newline}",
            self.from.checked_add(1).ok_or_else(bad)?
        );
        let mut remaining = 0;
        let mut seen = BTreeSet::new();
        for line in lines {
            let value = line.trim_end_matches(['\r', '\n']);
            if remaining > 0 {
                remaining -= 1;
                let final_name =
                    if let Some((_, to)) = self.renames.iter().find(|(name, _)| name == value) {
                        if to.is_empty() || to.contains(['\r', '\n']) {
                            return Err(bad());
                        }
                        to.as_str()
                    } else {
                        value
                    };
                if !seen.insert(final_name.to_owned()) {
                    return Err(bad());
                }
                out.push_str(final_name);
                out.push_str(&line[value.len()..]);
                continue;
            } else if let Some(count) = value.strip_prefix("names ") {
                remaining = count.trim().parse::<usize>().map_err(|_| bad())?;
                seen.clear();
            }
            out.push_str(line);
        }
        if remaining > 0 {
            return Err(bad());
        }
        Ok(Payload::Meta(out))
    }
}
