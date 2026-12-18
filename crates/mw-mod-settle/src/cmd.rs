//! 离线结算命令解析与执行，先完成校验再变更状态。

use crate::system::{BaseRecord, SettleSystem};
use mw_settle::{Note, NoteKind, Progress};

fn parse_kind(s: &str) -> Result<NoteKind, String> {
    match s {
        "power_lost" => Ok(NoteKind::PowerLost),
        "power_back" => Ok(NoteKind::PowerBack),
        "store_full" => Ok(NoteKind::StoreFull),
        "store_empty" => Ok(NoteKind::StoreEmpty),
        "starved" => Ok(NoteKind::Starved),
        "order_done" => Ok(NoteKind::OrderDone),
        "order_late" => Ok(NoteKind::OrderLate),
        "dormant" => Ok(NoteKind::Dormant),
        _ => Err(format!("未知结算通知类型：{s}")),
    }
}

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

impl SettleSystem {
    pub(crate) fn exec_cmd(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "结算命令须为 UTF-8")?;
        let mut parts = text.split_ascii_whitespace();
        let op = parts.next().ok_or("结算命令不能为空")?;
        let out = match op {
            "policy" => {
                let max_settle_ms: u64 = next_num(&mut parts, "max_settle_ms")?;
                ensure_end(&mut parts)?;
                self.policy.max_settle_ms = max_settle_ms;
                max_settle_ms.to_le_bytes().to_vec()
            }
            "touch" => {
                let base: u32 = next_num(&mut parts, "base_id")?;
                ensure_end(&mut parts)?;
                self.bases.insert(
                    base,
                    BaseRecord {
                        last_active_ms: now_ms,
                        progress: Progress {
                            reached_ms: now_ms,
                            steps: 0,
                            done: true,
                        },
                        dormant: false,
                    },
                );
                base.to_le_bytes().to_vec()
            }
            "schedule" => {
                let base: u32 = next_num(&mut parts, "base_id")?;
                let at_ms: u64 = next_num(&mut parts, "at_ms")?;
                ensure_end(&mut parts)?;
                if at_ms <= now_ms {
                    return Err("唤醒时刻必须严格晚于当前游戏时间".into());
                }
                self.scheduler.schedule(base, at_ms);
                self.pending.insert(base, at_ms);
                at_ms.to_le_bytes().to_vec()
            }
            "record" => self.exec_record(now_ms, &mut parts)?,
            "note" => self.exec_note(now_ms, &mut parts)?,
            _ => return Err(format!("未知结算命令：{op}")),
        };
        self.now_ms = now_ms;
        Ok(out)
    }

    fn exec_record(
        &mut self,
        now_ms: u64,
        parts: &mut std::str::SplitAsciiWhitespace<'_>,
    ) -> Result<Vec<u8>, String> {
        let base: u32 = next_num(parts, "base_id")?;
        let reached_ms: u64 = next_num(parts, "reached_ms")?;
        let steps: u32 = next_num(parts, "steps")?;
        let done_flag: u8 = next_num(parts, "done")?;
        let dormant_flag: u8 = next_num(parts, "dormant")?;
        ensure_end(parts)?;
        if done_flag > 1 || dormant_flag > 1 {
            return Err("进度标志非法".into());
        }
        if let Some(prev) = self.bases.get(&base) {
            if reached_ms < prev.progress.reached_ms {
                return Err("不能倒退基地已达时钟".into());
            }
        }
        let last_active_ms = self.bases.get(&base).map_or(now_ms, |b| b.last_active_ms);
        self.bases.insert(
            base,
            BaseRecord {
                last_active_ms,
                progress: Progress {
                    reached_ms,
                    steps,
                    done: done_flag == 1,
                },
                dormant: dormant_flag == 1,
            },
        );
        Ok(reached_ms.to_le_bytes().to_vec())
    }

    fn exec_note(
        &mut self,
        now_ms: u64,
        parts: &mut std::str::SplitAsciiWhitespace<'_>,
    ) -> Result<Vec<u8>, String> {
        let base: u32 = next_num(parts, "base_id")?;
        let kind_raw = parts.next().ok_or("缺少通知类型")?;
        let kind = parse_kind(kind_raw)?;
        let subject: u32 = next_num(parts, "subject")?;
        let amount: u64 = next_num(parts, "amount")?;
        ensure_end(parts)?;
        self.notes.push(Note {
            at_ms: now_ms,
            base,
            kind,
            subject,
            amount,
        });
        Ok(self.notes.report().notes.len().to_le_bytes().to_vec())
    }
}
