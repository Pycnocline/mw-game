//! Play a recorded factory session natively. Expected results are only read
//! after applying all input, never while forecasting or allocating resources.
#![forbid(unsafe_code)]
use mw_machine::orders::Factory;
use serde::Deserialize;
use std::{env, fs::File, io::Read, process::ExitCode};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trace {
    version: u8,
    initial: String,
    steps: Vec<(u64, String, u32)>,
    end_ms: u64,
    expected: serde_json::Value,
}

fn replay(trace: Trace) -> Result<serde_json::Value, String> {
    if trace.version != 1 || trace.steps.len() > 20_000 {
        return Err("unsupported recording or too many commands".into());
    }
    let mut engine = Factory::restore(&trace.initial)?;
    let mut now = engine.view()["now_ms"].as_u64().ok_or("invalid time")?;
    let advance = |engine: &mut Factory, now: &mut u64, time: u64| -> Result<(), String> {
        let delta = time
            .checked_sub(*now)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("invalid recording time")?;
        engine.command("advance", delta)?;
        *now = time;
        Ok(())
    };
    for (time, op, arg) in trace.steps {
        if !matches!(
            op.as_str(),
            "links" | "order" | "cancel" | "collect" | "supply"
        ) {
            return Err("invalid recorded action".into());
        }
        advance(&mut engine, &mut now, time)?;
        engine.command(&op, arg)?;
    }
    advance(&mut engine, &mut now, trace.end_ms)?;
    let actual = engine.view();
    if actual != trace.expected {
        return Err(format!("result mismatch at {} ms", trace.end_ms));
    }
    Ok(actual)
}

fn run() -> Result<(), String> {
    let path = env::args_os().nth(1).ok_or("usage: mw-replay TRACE.json")?;
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(2_000_001)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 2_000_000 {
        return Err("recording too large".into());
    }
    let trace: Trace = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let result = replay(trace)?;
    println!(
        "PASS at_ms={} stock={} collected={} in_transit={}",
        result["now_ms"], result["stock"], result["collected"], result["in_transit"]
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERROR {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_checks_outcome_and_rejects_rewinds() {
        let mut engine = Factory::default();
        let initial = engine.save();
        engine.command("order", 100).unwrap();
        engine.command("advance", 37_000).unwrap();
        let trace = || Trace {
            version: 1,
            initial: initial.clone(),
            steps: vec![(0, "order".into(), 100)],
            end_ms: 37_000,
            expected: engine.view(),
        };
        assert_eq!(replay(trace()).unwrap()["stock"], 100);
        let mut wrong = trace();
        wrong.expected["stock"] = 200.into();
        assert!(replay(wrong).is_err());
        let mut backwards = trace();
        backwards.steps[0].0 = 38_000;
        assert!(replay(backwards).is_err());
    }
}
