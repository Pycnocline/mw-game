use crate::{cases::valid_name, BenchError, BenchError::BadJson, CaseResult, Stats};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
pub const RESULT_FORMAT: &str = "mw-game/bench-result/v1";
pub fn to_json(results: &[CaseResult], meta: &BTreeMap<String, String>) -> String {
    let cases:Vec<_>=results.iter().map(|r|{
        let s=&r.stats;
        json!({"name":r.name,"params":r.params,"digest":format!("{:016x}",r.digest),
          "stats":{"n":s.n,"min_ns":s.min_ns,"median_ns":s.median_ns,"p99_ns":s.p99_ns,
          "total_ns":s.total_ns,"mean_ns":s.mean_ns,"peak_backlog_ns":s.peak_backlog_ns,"end_backlog_ns":s.end_backlog_ns}})
    }).collect();
    json!({"format":RESULT_FORMAT,"meta":meta,"results":cases}).to_string()
}
pub type Document = (BTreeMap<String, String>, Vec<CaseResult>);
pub fn from_json(text: &str) -> Result<Document, BenchError> {
    let v: Value = serde_json::from_str(text).map_err(|_| BadJson)?;
    if v["format"] != RESULT_FORMAT || v.as_object().ok_or(BadJson)?.len() != 3 {
        return Err(BadJson);
    }
    let meta = serde_json::from_value(v["meta"].clone()).map_err(|_| BadJson)?;
    let mut results = vec![];
    let mut seen = BTreeSet::new();
    for item in v["results"].as_array().ok_or(BadJson)? {
        let name = item["name"].as_str().ok_or(BadJson)?;
        if !valid_name(name) || !seen.insert(name) || item.as_object().ok_or(BadJson)?.len() != 4 {
            return Err(BadJson);
        }
        let hex = item["digest"].as_str().ok_or(BadJson)?;
        if hex.len() != 16
            || !hex
                .bytes()
                .all(|x| x.is_ascii_digit() || b"abcdef".contains(&x))
        {
            return Err(BadJson);
        }
        let s = &item["stats"];
        if s.as_object().ok_or(BadJson)?.len() != 8 {
            return Err(BadJson);
        }
        let num = |key: &str| s[key].as_u64().ok_or(BadJson);
        let stats = Stats {
            n: num("n")?.try_into().map_err(|_| BadJson)?,
            min_ns: num("min_ns")?,
            median_ns: num("median_ns")?,
            p99_ns: num("p99_ns")?,
            total_ns: num("total_ns")?,
            mean_ns: num("mean_ns")?,
            peak_backlog_ns: num("peak_backlog_ns")?,
            end_backlog_ns: num("end_backlog_ns")?,
        };
        if stats.n == 0
            || stats.median_ns < stats.min_ns
            || stats.p99_ns < stats.median_ns
            || stats.end_backlog_ns > stats.peak_backlog_ns
            || stats.mean_ns != stats.total_ns / stats.n as u64
        {
            return Err(BadJson);
        }
        results.push(CaseResult {
            name: name.into(),
            digest: u64::from_str_radix(hex, 16).map_err(|_| BadJson)?,
            params: serde_json::from_value(item["params"].clone()).map_err(|_| BadJson)?,
            stats,
        });
    }
    Ok((meta, results))
}
