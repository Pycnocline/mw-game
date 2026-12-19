use crate::{
    codec, journal,
    plan::{self, Plan, JOURNAL, META},
    Context, CorruptPolicy, FileKind, MigrateError, Options, Outcome, Registry, Report, SaveFs,
    Targets,
};
use std::collections::BTreeMap;
type Snapshot = BTreeMap<String, Vec<u8>>;

fn convert(
    snapshot: &Snapshot,
    r: &Registry,
    p: &Plan,
    report: &mut Report,
) -> Result<Vec<(String, Vec<u8>)>, MigrateError> {
    let input = |name: &str| snapshot.get(name).ok_or(MigrateError::InvalidBackup);
    let cx = Context {
        meta_text: std::str::from_utf8(input(META)?).map_err(|_| MigrateError::BadOutput)?,
    };
    let mut output = Vec::new();
    for job in &p.jobs {
        let mut bytes = input(&job.name)?.clone();
        for (v, step) in (job.from..job.to).zip(r.plan(&job.scope, job.from, job.to)?) {
            let value = step.apply(codec::decode(&job.scope, &bytes)?, &cx)?;
            bytes = codec::encode(&job.scope, v + 1, value)?;
            codec::decode(&job.scope, &bytes)?;
            report.steps_applied += 1;
        }
        output.push((job.name.clone(), bytes));
    }
    Ok(output)
}

fn execute(
    fs: &mut dyn SaveFs,
    reg: &Registry,
    plan: &Plan,
    stamp: u64,
    report: &mut Report,
) -> Result<(), MigrateError> {
    let dir = format!("backup.v{}.{stamp:04}", plan.version);
    let mut snapshot = Snapshot::new();
    for name in fs.list()? {
        if name.starts_with(&format!("{dir}/")) {
            return Err(MigrateError::InvalidBackup);
        }
        if !matches!(
            plan::kind(&name),
            FileKind::Backup | FileKind::Journal | FileKind::Lock
        ) {
            let data = fs.read(&name)?;
            snapshot.insert(name, data);
        }
    }
    let mut targets = Vec::new();
    for bad in &plan.bad {
        let dest = format!("{bad}.corrupt");
        if snapshot.contains_key(&dest) {
            return Err(MigrateError::InvalidBackup);
        }
        targets.extend([bad.clone(), dest]);
    }
    targets.extend(plan.jobs.iter().map(|j| j.name.clone()));
    journal::write(fs, &dir, &targets, "prepare")?;
    let mut failed = None;
    for (name, bytes) in &snapshot {
        let dest = format!("{dir}/{name}");
        if let Err(e) = fs.write_atomic(&dest, bytes) {
            // A transient fault must still abort. Finish the backup if the device permits.
            failed = Some(e);
            fs.write_atomic(&dest, bytes)?;
        }
        if fs.read(&dest)? != *bytes {
            return Err(MigrateError::InvalidBackup);
        }
    }
    report.backup = Some(dir.clone());
    journal::write(fs, &dir, &targets, "begin")?;
    if let Some(e) = failed {
        return Err(e.into());
    }
    let output = convert(&snapshot, reg, plan, report)?;
    for name in &plan.bad {
        let to = format!("{name}.corrupt");
        fs.rename(name, &to)?;
        if fs.read(&to)? != snapshot[name] {
            return Err(MigrateError::BadOutput);
        }
        report.quarantined.push(to);
    }
    // Jobs have already been sorted so that world.txt is installed last.
    for (name, bytes) in output {
        fs.write_atomic(&name, &bytes)?;
        if fs.read(&name)? != bytes {
            return Err(MigrateError::BadOutput);
        }
        report.migrated.push(name);
    }
    fs.remove(JOURNAL)?;
    Ok(())
}

fn failure(message: String) -> Report {
    Report::new(Outcome::RolledBack(message))
}

pub fn migrate(fs: &mut dyn SaveFs, reg: &Registry, t: &Targets, o: &Options) -> Report {
    match journal::recover(fs) {
        Ok(false) => {}
        Ok(true) => return failure("recovered interrupted upgrade".into()),
        Err(e) => {
            let mut report = failure(format!("{e:?}"));
            report.recovery_required = true;
            return report;
        }
    }
    let view = match plan::probe(fs, t) {
        Ok(v) => v,
        Err(e) => return failure(format!("{e:?}")),
    };
    let p = match plan::plan(&view, t, reg) {
        Ok(p) => p,
        Err(reason) => return Report::new(Outcome::Refused(reason)),
    };
    if p.jobs.is_empty() && p.bad.is_empty() {
        return Report::new(Outcome::NoOp);
    }
    if !p.bad.is_empty() && o.corrupt == CorruptPolicy::Abort {
        return failure("corrupt file".into());
    }
    let mut report = Report::new(Outcome::Migrated);
    if let Err(e) = execute(fs, reg, &p, o.stamp, &mut report) {
        let mut failed = failure(format!("{e:?}"));
        failed.backup = report.backup;
        // A transient I/O error may coincide with rollback. Restoration is
        // idempotent and the journal remains until the last write succeeds.
        let rollback = match journal::recover(fs) {
            Err(MigrateError::Save(_)) => journal::recover(fs),
            other => other,
        };
        if let Err(recovery) = rollback {
            failed.recovery_required = true;
            failed.outcome = Outcome::RolledBack(format!("{e:?}, recovery pending: {recovery:?}"));
        }
        return failed;
    }
    if let Some(dir) = report.backup.as_deref() {
        if let Err(e) = journal::prune(fs, o.keep_backups, dir) {
            report.cleanup_warning = Some(format!("{e:?}"));
        } else if o.keep_backups == 0 {
            report.backup = None
        }
    }
    report
}
