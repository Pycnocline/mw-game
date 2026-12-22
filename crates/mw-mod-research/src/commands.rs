//! 研究解锁系统运行时命令解析与执行。

use crate::system::ResearchSystem;
use mw_research::{judge, Device, Face, Lab, Need, ResearchGraph, Verdict};

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn exec_gate(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<Vec<u8>, String> {
    let proc_arg = parts.next().ok_or("缺少工序参数")?;
    let process = (proc_arg != "-").then(|| proc_arg.to_string());
    let device_tier: u8 = next_num(parts, "req_dev_tier")?;
    let supply_tier: u8 = next_num(parts, "req_sup_tier")?;
    let dev_tier: u8 = next_num(parts, "dev_tier")?;
    let accepts_up_to: u8 = next_num(parts, "accepts_up_to")?;
    let sup_arg = parts.next().ok_or("缺少供给能级")?;
    let face_supply = if sup_arg == "none" {
        None
    } else {
        Some(sup_arg.parse().map_err(|_| "供给能级非法")?)
    };
    let power_flag: u8 = next_num(parts, "power_ok")?;
    ensure_end(parts)?;
    if power_flag > 1 {
        return Err("供电标志仅支持 0 或 1".into());
    }
    let need = Need {
        process,
        device_tier,
        supply_tier,
    };
    let device = Device {
        processes: need.process.clone().into_iter().collect(),
        tier: dev_tier,
        accepts_up_to,
    };
    let face = Face {
        supply_tier: face_supply,
        power_ok: power_flag == 1,
    };
    let code = match judge(&need, &device, &face) {
        Verdict::Ok => 0u8,
        Verdict::DeviceMissing => 1,
        Verdict::SupplyTierLow => 2,
        Verdict::Overvoltage => 3,
        Verdict::PowerShort => 4,
    };
    Ok(vec![code])
}

pub(crate) fn exec_cmd(sys: &mut ResearchSystem, payload: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "研究命令须为 UTF-8")?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("研究命令不能为空".into());
    }
    let (op, rest) = match trimmed.split_once(char::is_whitespace) {
        Some((head, tail)) => (head, tail.trim()),
        None => (trimmed, ""),
    };
    if op == "graph_load" {
        if sys.has_active_jobs() || sys.lab.done().iter().next().is_some() {
            return Err("已有研究进度，不可替换研究图".into());
        }
        let body = rest
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let graph = ResearchGraph::parse(&body).map_err(|e| format!("研究图解析失败：{e:?}"))?;
        sys.graph_text = body;
        sys.lab = Lab::new(graph.clone());
        sys.graph = graph;
        sys.benches.clear();
        sys.last_pauses.clear();
        sys.dirty = true;
        return Ok(Vec::new());
    }

    let mut parts = rest.split_ascii_whitespace();
    match op {
        "compute_set" => {
            let compute: u64 = next_num(&mut parts, "compute_per_s")?;
            ensure_end(&mut parts)?;
            sys.compute_per_s = compute;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "place" | "dismantle" => {
            let pos = [
                next_num(&mut parts, "x")?,
                next_num(&mut parts, "y")?,
                next_num(&mut parts, "z")?,
            ];
            ensure_end(&mut parts)?;
            // 区块载入时宿主会重发 `place`，已登记的位置按拒绝处理。
            let changed = if op == "place" {
                sys.terminals.insert(pos)
            } else {
                sys.terminals.remove(&pos)
            };
            if !changed {
                return Err("研究看板登记没有变化".into());
            }
            sys.dirty = true;
            Ok(Vec::new())
        }
        "compute_feed" => {
            let points: u64 = next_num(&mut parts, "points")?;
            ensure_end(&mut parts)?;
            sys.feed_compute(points);
            Ok(Vec::new())
        }
        "tier_set" => {
            let tier: u8 = next_num(&mut parts, "power_tier")?;
            ensure_end(&mut parts)?;
            if tier > 7 {
                return Err("能级仅支持 0 至 7".into());
            }
            sys.power_tier = tier;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "material_add" => {
            let item = parts.next().ok_or("缺少样品材料名称")?.to_string();
            let count: u32 = next_num(&mut parts, "count")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("材料数量必须大于 0".into());
            }
            let entry = sys.materials.entry(item).or_insert(0);
            *entry = entry.checked_add(count).ok_or("样品材料库存溢出")?;
            sys.dirty = true;
            Ok(entry.to_le_bytes().to_vec())
        }
        "enqueue" => {
            let bench: u32 = next_num(&mut parts, "bench")?;
            let research = parts.next().ok_or("缺少研究节点标识")?;
            ensure_end(&mut parts)?;
            let node = sys.graph.get(research).ok_or("研究节点不存在")?.clone();
            if sys.power_tier < node.min_tier {
                return Err("当前能级不足以启动该研究".into());
            }
            sys.lab
                .enqueue(bench, research)
                .map_err(|e| format!("入队研究失败：{e:?}"))?;
            if let Some(sample) = node.sample {
                let have = sys.materials.get(&sample).copied().unwrap_or(0);
                if have == 0 {
                    sys.lab.cancel(bench);
                    return Err(format!("缺少研究样品材料：{sample}"));
                }
                if have == 1 {
                    sys.materials.remove(&sample);
                } else {
                    sys.materials.insert(sample, have - 1);
                }
            }
            sys.benches.insert(bench, true);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "bench_sample" => {
            let bench: u32 = next_num(&mut parts, "bench")?;
            let flag: u8 = next_num(&mut parts, "present")?;
            ensure_end(&mut parts)?;
            if flag > 1 {
                return Err("样品就绪标志仅支持 0 或 1".into());
            }
            let slot = sys
                .benches
                .get_mut(&bench)
                .ok_or("指定研究台没有活跃任务")?;
            *slot = flag == 1;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "cancel" => {
            let bench: u32 = next_num(&mut parts, "bench")?;
            ensure_end(&mut parts)?;
            sys.lab.cancel(bench);
            sys.benches.remove(&bench);
            sys.dirty = true;
            Ok(Vec::new())
        }
        "gate_check" => exec_gate(&mut parts),
        _ => Err(format!("未知研究命令：{op}")),
    }
}
