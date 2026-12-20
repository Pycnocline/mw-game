//! 分组提交：一条账本记录，先全部核对，再按序提交各部分，部分应用后失败则置毒。

use crate::command::{CommandError, Lookup, RawCmd, Receipt};
use crate::world::World;
use mw_save::{Reader, Writer};

/// 分组目标名，写入命令账本。
const GROUP_TARGET: &str = "group";

/// 分组中的一部分：目标系统、预期修订与负载。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// 目标系统名称，同一分组内不得重复。
    pub target: String,
    /// 期望的目标系统修订号。
    pub expected_revision: u64,
    /// 不透明命令负载。
    pub payload: Vec<u8>,
}

/// 同一玩家、同一操作编号下跨多个系统的一次提交。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupCmd {
    /// 发起玩家或调用方编号。
    pub player: u64,
    /// 该玩家的递增操作编号，用于幂等去重。
    pub op: u64,
    /// 按提交顺序排列的各部分。
    pub parts: Vec<Part>,
}

impl GroupCmd {
    /// 账本里的那一条命令：目标为 `"group"`，负载是各部分（目标、预期修订、负载）的串联。
    fn ledger_cmd(&self) -> RawCmd {
        let mut w = Writer::new();
        w.u32(self.parts.len() as u32);
        for p in &self.parts {
            w.str(&p.target).u64(p.expected_revision).bytes(&p.payload);
        }
        RawCmd {
            player: self.player,
            op: self.op,
            expected_revision: 0,
            target: GROUP_TARGET.into(),
            payload: w.finish(),
        }
    }

    fn part_cmd(&self, part: &Part) -> RawCmd {
        RawCmd {
            player: self.player,
            op: self.op,
            expected_revision: part.expected_revision,
            target: part.target.clone(),
            payload: part.payload.clone(),
        }
    }
}

fn encode_receipts(receipts: &[Receipt]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(receipts.len() as u32);
    for r in receipts {
        w.u64(r.revision).bytes(&r.output);
    }
    w.finish()
}

fn decode_receipts(bytes: &[u8]) -> Result<Vec<Receipt>, String> {
    let mut r = Reader::new(bytes);
    let count = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..count {
        let revision = r.u64()?;
        let output = r.bytes()?.to_vec();
        out.push(Receipt { revision, output });
    }
    Ok(out)
}

impl World {
    /// 把跨系统的一组命令当作一次提交：账本只记一条（目标 `"group"`），
    /// 先核对全部修订与守卫，再对每部分预检，最后按序提交，各系统修订加一并重发快照，
    /// 后一部分读到的快照已含前一部分的结果。重复提交同一 `(player, op)` 返回首次的全部回执。
    ///
    /// 核对与预检阶段的失败不改变任何状态。第一部分之后出现失败，说明某个域违反了
    /// “核对过的提交不可失败”，世界置毒：之后的提交、推进与存档都被拒绝，
    /// 宿主应停服并从上一完整代恢复。第一部分自身失败时没有任何状态改变，不置毒。
    pub fn submit_group(&mut self, group: GroupCmd) -> Result<Vec<Receipt>, CommandError> {
        self.refuse_if_poisoned()?;
        if group.parts.is_empty() {
            return Err(CommandError::Rejected("分组没有任何部分".into()));
        }
        for (i, part) in group.parts.iter().enumerate() {
            if group.parts[..i].iter().any(|p| p.target == part.target) {
                return Err(CommandError::Rejected(format!(
                    "分组内目标重复：{}",
                    part.target
                )));
            }
        }
        let ledger_cmd = group.ledger_cmd();
        match self.commands.lookup(&ledger_cmd) {
            Lookup::Hit(receipt) => {
                return decode_receipts(&receipt.output).map_err(CommandError::Rejected)
            }
            Lookup::Conflict => return Err(CommandError::Conflict),
            Lookup::Retired => return Err(CommandError::Rejected("操作编号已退役".into())),
            Lookup::Miss => {}
        }
        let cmds: Vec<RawCmd> = group.parts.iter().map(|p| group.part_cmd(p)).collect();
        for cmd in &cmds {
            let actual = self
                .revision(&cmd.target)
                .ok_or_else(|| CommandError::UnknownTarget(cmd.target.clone()))?;
            if cmd.expected_revision != actual {
                return Err(CommandError::Stale {
                    expected: cmd.expected_revision,
                    actual,
                });
            }
        }
        for cmd in &cmds {
            for guard in &self.guards {
                guard(self, cmd).map_err(CommandError::Rejected)?;
            }
        }
        for cmd in &cmds {
            let node = self
                .batches
                .iter()
                .flat_map(|b| &b.nodes)
                .find(|n| n.name == cmd.target)
                .expect("已核对系统");
            node.system
                .preflight_command(cmd.player, self.now_ms, &cmd.payload)
                .map_err(CommandError::Rejected)?;
        }
        let mut receipts = Vec::with_capacity(cmds.len());
        for (i, cmd) in cmds.iter().enumerate() {
            match self.commit_command(cmd) {
                Ok(receipt) => receipts.push(receipt),
                Err(err) if i == 0 => return Err(err),
                Err(err) => {
                    let why = format!(
                        "分组 ({}, {}) 第 {} 部分提交失败：{err:?}",
                        group.player,
                        group.op,
                        i + 1
                    );
                    self.poisoned = Some(why.clone());
                    return Err(CommandError::Rejected(format!("世界已置毒：{why}")));
                }
            }
        }
        let last = receipts.last().map_or(0, |r| r.revision);
        self.commands.record(
            &ledger_cmd,
            Receipt {
                revision: last,
                output: encode_receipts(&receipts),
            },
        );
        Ok(receipts)
    }
}
