#![forbid(unsafe_code)]
mod bench;
mod fixture;
mod replay;

use fixture::{report, Case, Checkpoint, Fixture};
use replay::Replay;
use std::{
    env, fs,
    io::{self, Read},
    process::ExitCode,
};

const EXAMPLE: &[u8] = include_bytes!("../../../fixtures/orders/gear-v1.json");
const HELP: &str = "Usage: mw-simulator [FILE|-] [--at CASE MILLISECONDS]\nWithout FILE, use the embedded gear-v1 example. Use - for standard input.
       mw-simulator FILE --bench [--lines N] [--duration-ms N]
Benchmark independent lines in fixture order (round robin), default 256 or one per case.
Duration defaults to the latest observed completion. Output is one JSON object.
Worker count includes the caller. Each timed step waits for all shards. Backlog is unpaid time at the requested TPS.
Process peak RSS is cumulative across the entire run, or null when unavailable.";

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ERROR {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut args = args.as_slice();
    if matches!(args, [arg] if arg=="--help" || arg=="-h") {
        println!("{HELP}");
        return Ok(());
    }
    if matches!(args, [flag, ..] if flag == "--bench") {
        return Err(HELP.into());
    }
    let fixture = match args {
        [path, rest @ ..] if path != "--at" => {
            args = rest;
            let content = if path == "-" {
                let mut bytes = Vec::new();
                io::stdin()
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                bytes
            } else {
                fs::read(path).map_err(|e| format!("{path}: {e}"))?
            };
            Fixture::parse(&content)?
        }
        _ => Fixture::parse(EXAMPLE)?,
    };

    match args {
        [] => verify(&fixture),
        [flag, options @ ..] if flag == "--bench" => {
            println!("{}", bench::run(&fixture, options)?);
            Ok(())
        }
        [flag, name, t] if flag == "--at" => {
            let case = fixture
                .cases
                .iter()
                .find(|c| c.name == *name)
                .ok_or_else(|| format!("unknown case {name}"))?;
            let mut line = fixture.start(case)?;
            line.advance_to(t.parse().map_err(|_| HELP)?)?;
            let point = report(line.snapshot());
            println!(
                "{}",
                serde_json::to_string_pretty(&point).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn verify(input: &Fixture) -> Result<(), String> {
    let mut total = 0;
    for case in &input.cases {
        let base = input.start(case)?;
        let finish = replay(&base, case).map_err(|e| format!("{}: {e}", case.name))?;
        let n = case.expected.checkpoints.len();
        total += n;
        println!(
            "PASS {}  completed_at_ms={finish}  checkpoints={n}",
            case.name
        );
    }
    println!(
        "PASS {} cases, {total} checkpoints, 3 schedules [events, direct, segmented]",
        input.cases.len()
    );
    Ok(())
}

fn replay(base: &Replay, case: &Case) -> Result<u64, String> {
    let points = &case.expected.checkpoints;
    if points.is_empty() || points.windows(2).any(|pair| pair[0].at_ms > pair[1].at_ms) {
        return Err("expected nonempty checkpoints in chronological order".into());
    }
    let mut events = base.clone();
    let mut segmented = base.clone();
    let mut seed = 0x4d57_0001_u64;
    for point in points {
        let t = point.at_ms;
        while events.now_ms() < t {
            events.advance_to(events.next_event_ms().unwrap_or(t).min(t))?;
        }
        let mut direct = base.clone();
        direct.advance_to(t)?;
        advance_segmented(&mut segmented, t, &mut seed)?;
        for (mode, line) in [
            ("events", &events),
            ("direct", &direct),
            ("segmented", &segmented),
        ] {
            compare(mode, point, line)?;
            if line != &events {
                return Err(format!(
                    "at_ms={t} {mode} internal state differs from events"
                ));
            }
        }
    }

    // Discover completion from the running machines, not from the fixture's deadline.
    while events.completed_at_ms().is_none() {
        let next = events.next_event_ms().ok_or_else(|| {
            format!(
                "at_ms={} blocked: press_power_off, no further events",
                events.now_ms()
            )
        })?;
        events.advance_to(next)?;
    }
    let end = events.completed_at_ms().unwrap();
    let target = events.now_ms();
    let mut direct = base.clone();
    direct.advance_to(target)?;
    advance_segmented(&mut segmented, target, &mut seed)?;
    for (mode, line) in [
        ("events", &events),
        ("direct", &direct),
        ("segmented", &segmented),
    ] {
        let expected = case.expected.completed_at_ms;
        if line.completed_at_ms() != Some(expected) {
            let actual = line
                .completed_at_ms()
                .map_or_else(|| "not completed".into(), |t| t.to_string());
            return Err(format!(
                "at_ms={target} {mode} completed_at_ms: expected {expected}, actual {actual}"
            ));
        }
    }
    Ok(end)
}

/// Reproducible xorshift partitions, bounded even for large idle time spans.
fn advance_segmented(line: &mut Replay, target: u64, seed: &mut u64) -> Result<(), &'static str> {
    while line.now_ms() < target {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        let span = (target - line.now_ms()).div_ceil(4);
        let step = 1 + *seed % span;
        line.advance_to(line.now_ms() + step)?;
    }
    Ok(())
}

fn compare(mode: &str, expected: &Checkpoint, line: &Replay) -> Result<(), String> {
    let point = report(line.snapshot());
    let actual = point.as_object().unwrap();
    let t = expected.at_ms;
    // Report the first discrepancy in RFC 0001 §2 order, independent of map ordering.
    for key in [
        "pressed",
        "in_transit",
        "waiting",
        "assembling",
        "delivered",
        "pressing",
        "press_progress_ms",
        "press_powered",
        "eta_ms",
        "blocked_reason",
    ] {
        let observed = &actual[key];
        let Some(wanted) = expected.fields.get(key) else {
            return Err(format!(
                "at_ms={t} {mode} {key}: expected field missing, actual {observed}"
            ));
        };
        if wanted != observed {
            return Err(format!(
                "at_ms={t} {mode} {key}: expected {wanted}, actual {observed}"
            ));
        }
    }
    if let Some(key) = expected
        .fields
        .keys()
        .find(|key| !actual.contains_key(*key))
    {
        return Err(format!("at_ms={t} {mode} unknown checkpoint field {key}"));
    }
    Ok(())
}
