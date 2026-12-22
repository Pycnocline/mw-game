//! 研究解锁系统二进制存档编码与解码。

use crate::system::ResearchSystem;
use mw_research::{Lab, Pause, ResearchGraph};
use mw_runtime::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

fn pause_to_code(pause: Pause) -> u32 {
    match pause {
        Pause::None => 0,
        Pause::NoSample => 1,
        Pause::NoCompute => 2,
        Pause::NotAvailable => 3,
        Pause::AlreadyDone => 4,
    }
}

fn code_to_pause(code: u32) -> Result<Pause, String> {
    match code {
        0 => Ok(Pause::None),
        1 => Ok(Pause::NoSample),
        2 => Ok(Pause::NoCompute),
        3 => Ok(Pause::NotAvailable),
        4 => Ok(Pause::AlreadyDone),
        _ => Err(format!("研究暂停状态编号非法：{code}")),
    }
}

pub(crate) fn save_state(sys: &ResearchSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .str(&sys.graph_text)
        .bytes(&sys.lab.encode())
        .u64(sys.compute_per_s)
        .u32(u32::from(sys.power_tier))
        .u32(u32::from(sys.dirty));

    w.u32(sys.benches.len() as u32);
    for (&bench, &sample_present) in &sys.benches {
        w.u32(bench).u32(u32::from(sample_present));
    }

    w.u32(sys.materials.len() as u32);
    for (item, &count) in &sys.materials {
        w.str(item).u32(count);
    }

    w.u32(sys.last_pauses.len() as u32);
    for &(bench, pause) in &sys.last_pauses {
        w.u32(bench).u32(pause_to_code(pause));
    }
    w.u32(sys.terminals.len() as u32);
    for pos in &sys.terminals {
        for &v in pos {
            w.u32(v as u32);
        }
    }
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<ResearchSystem, String> {
    if version != expected_version {
        return Err(format!("不支持的研究系统版本 {version}"));
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let graph_text = r.str()?.to_string();
    let graph =
        ResearchGraph::parse(&graph_text).map_err(|e| format!("研究图存档解析失败：{e:?}"))?;
    let lab =
        Lab::decode(graph.clone(), r.bytes()?).map_err(|e| format!("实验台状态解码失败：{e:?}"))?;
    let compute_per_s = r.u64()?;
    let power_tier = u8::try_from(r.u32()?).map_err(|_| "能级存档溢出")?;
    if power_tier > 7 {
        return Err("研究存档能级非法".into());
    }
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("研究存档脏标记非法".into());
    }

    let b_len = r.u32()? as usize;
    let mut benches = BTreeMap::new();
    for _ in 0..b_len {
        let bench = r.u32()?;
        let flag = r.u32()?;
        if flag > 1 {
            return Err("研究台样品标志非法".into());
        }
        benches.insert(bench, flag == 1);
    }

    let m_len = r.u32()? as usize;
    let mut materials = BTreeMap::new();
    for _ in 0..m_len {
        let item = r.str()?.to_string();
        let count = r.u32()?;
        if count > 0 {
            materials.insert(item, count);
        }
    }

    let p_len = r.u32()? as usize;
    let mut last_pauses = Vec::with_capacity(p_len.min(128));
    for _ in 0..p_len {
        let bench = r.u32()?;
        let pause = code_to_pause(r.u32()?)?;
        last_pauses.push((bench, pause));
    }
    let t_len = r.u32()? as usize;
    let mut terminals = BTreeSet::new();
    for _ in 0..t_len {
        terminals.insert([r.u32()? as i32, r.u32()? as i32, r.u32()? as i32]);
    }
    if !r.is_empty() {
        return Err("研究存档存在多余字节".into());
    }

    Ok(ResearchSystem {
        now_ms,
        graph_text,
        graph,
        lab,
        compute_per_s,
        power_tier,
        benches,
        materials,
        last_pauses,
        finished: Vec::new(),
        terminals,
        dirty: dirty_flag == 1,
    })
}
