//! 准星信息：看着一个方块时给界面的几行字。
//!
//! 只读，不推进任何结算。第一行名称，第二行完整 id 和来源模块，再是机器状态、
//! 箱子和储罐的内容摘要；按住 Shift 展开挖掘时间、方块状态、机器进度和能耗等详细行。
//! 别的模块可通过 [`crate::VoxelGame::add_look_provider`] 多加几行。

use crate::game::VoxelGame;
use crate::look_extra::{module_of, LookLine, LookTarget};
use mw_items::ItemId;
use mw_machine::{Block, Machine, MachineView, Status};
use mw_player::Hit;
use mw_power::{TermStatus, Wait};
use mw_world::{BlockPos, BlockRegistry};

/// 要显示的几行字，第一行是标题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookInfo {
    /// 面板左边的图标：对应的物品编号，纯地形方块没有。
    pub icon: Option<u32>,
    pub lines: Vec<String>,
}

impl VoxelGame {
    /// 准星指着的方块的信息；没有目标或区块没加载返回 `None`。
    /// `expand` 为真（按住 Shift）时多给详细行。只读，不影响任何结算。
    pub fn look_info(&mut self, hit: Option<Hit>, expand: bool) -> Option<LookInfo> {
        let hit = hit?;
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let block = self.block(pos)?;
        let (id, break_ms, flags) = {
            let reg = self.registry();
            let def = reg.def(block)?;
            let flags = block_flags(
                reg.is_solid(block),
                reg.is_opaque(block),
                reg.is_usable(block),
                reg.is_liquid(block),
            );
            (def.name.clone(), def.break_ms, flags)
        };
        let item = self.bindings().item_of(block);
        let machine = if self
            .simulation
            .revision(mw_mod_machine::MACHINE_ID)
            .is_some()
        {
            self.simulation
                .state()
                .industry
                .read_machine(pos, MachineRows::of)
        } else {
            None
        };
        let items = self.simulation.state().industry.items();
        let title = item.map_or_else(|| readable_name(&id), |i| items.get(i).name.clone());
        let mut rows = vec![
            LookLine::detail(mining_line(break_ms)),
            LookLine::detail(flags),
        ];
        if let Some(m) = machine {
            let item_name = |i: u32| items.get(ItemId(i)).name.clone();
            rows.push(LookLine::brief(status_line(m.status, &item_name)));
            rows.extend(m.progress.map(LookLine::detail));
            rows.push(LookLine::detail(format!(
                "累计耗能 {} 单位",
                m.energy / 1000
            )));
            let stacks = |tag: &str, v: &[(u32, u32)]| -> Vec<LookLine> {
                v.iter()
                    .map(|&(i, n)| {
                        LookLine::detail(format!("{tag}：{} × {n}", items.get(ItemId(i)).name))
                    })
                    .collect()
            };
            rows.extend(stacks("输入槽", &m.inputs));
            rows.extend(stacks("输出槽", &m.outputs));
            for (tag, n, fluid, amount, cap) in &m.tanks {
                let name = fluid.map_or_else(|| "空".to_string(), |f| self.fluid_text(f));
                rows.push(LookLine::detail(format!(
                    "{tag}罐 {n}：{name} {amount} / {cap}"
                )));
            }
        }
        rows.extend(self.chest_lines(pos));
        rows.extend(self.tank_lines(pos));
        rows.extend(self.look.lines(&LookTarget { pos, id: &id }));
        Some(compose(title, item.map(|i| i.0), &id, rows, expand))
    }

    /// 准星指着的掉落物；射线 `eye` + `dir` 在 `reach` 格内擦过掉落物时返回。
    pub fn look_drop(
        &self,
        eye: [f32; 3],
        dir: [f32; 3],
        reach: f32,
        expand: bool,
    ) -> Option<LookInfo> {
        let d = self
            .loose_items()
            .filter_map(|d| {
                let to = [
                    d.pos[0] - eye[0],
                    d.pos[1] + 0.15 - eye[1],
                    d.pos[2] - eye[2],
                ];
                let t = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
                let off = (0..3)
                    .map(|k| (to[k] - dir[k] * t).powi(2))
                    .sum::<f32>()
                    .sqrt();
                (t > 0.0 && t <= reach && off <= 0.35).then_some((t, d))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        let items = self.simulation.state().industry.items();
        let def = items.get(ItemId(d.item));
        let id = format!("base:{}", def.key);
        let rows = vec![
            LookLine::brief(format!("数量 {}", d.count)),
            LookLine::detail(format!("{} 秒后消失", (300.0 - d.age).max(0.0).round())),
            LookLine::detail(if d.delay > 0.0 {
                format!("{:.1} 秒后可拾取", d.delay)
            } else {
                "可拾取".into()
            }),
        ];
        Some(compose(def.name.clone(), Some(d.item), &id, rows, expand))
    }
}

/// 把标题、id 和各行拼成面板的行：标题，“id · 来源”，简要行，展开时再加详细行。
fn compose(
    title: String,
    icon: Option<u32>,
    id: &str,
    rows: Vec<LookLine>,
    expand: bool,
) -> LookInfo {
    let mut lines = vec![title, format!("{id} · 来源 {}", module_of(id))];
    lines.extend(
        rows.into_iter()
            .filter(|r| expand || !r.detail)
            .map(|r| r.text),
    );
    LookInfo { icon, lines }
}

/// 方块的物理状态，一行字。
fn block_flags(solid: bool, opaque: bool, usable: bool, liquid: bool) -> String {
    let mut parts = vec![if liquid {
        "液体"
    } else if solid {
        "实心"
    } else {
        "可穿过"
    }];
    if opaque {
        parts.push("不透明");
    }
    if usable {
        parts.push("可交互");
    }
    format!("状态：{}", parts.join("，"))
}

/// 机器上要显示的原始数据：状态、进度、能耗、输入输出槽、流体罐。
struct MachineRows {
    status: Status,
    progress: Option<String>,
    energy: u64,
    inputs: Vec<(u32, u32)>,
    outputs: Vec<(u32, u32)>,
    /// （输入/输出，序号，液体编号，量，容量）
    tanks: Vec<(&'static str, usize, Option<u32>, u32, u32)>,
}

impl MachineRows {
    fn of(m: &Machine) -> Self {
        let tank =
            |tag: &'static str,
             list: &[mw_logistics::client::Shared<mw_logistics::store::Tank>]| {
                list.iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let t = t.read().unwrap_or_else(|e| e.into_inner());
                        let fluid = t.contents().map(|(f, _)| f);
                        (tag, i + 1, fluid, t.amount(), t.capacity())
                    })
                    .collect::<Vec<_>>()
            };
        let mut tanks = tank("输入", &m.tanks_in);
        tanks.extend(tank("输出", &m.tanks_out));
        Self {
            status: m.status(),
            progress: progress_line(m),
            energy: m.energy_used(),
            inputs: m.input.items(),
            outputs: m.output.items(),
            tanks,
        }
    }
}

/// 挖掘需要的时间，毫秒数换成“x.x 秒”。0 为一下就破。
pub(crate) fn mining_line(break_ms: u32) -> String {
    match break_ms {
        mw_world::UNBREAKABLE => "无法破坏".into(),
        0 => "瞬间破坏".into(),
        ms => format!("挖掘 {:.1} 秒", ms as f32 / 1000.0),
    }
}

/// 机器状态的一行字。`item` 把物品编号换成名字。
pub(crate) fn status_line(status: Status, item: &dyn Fn(u32) -> String) -> String {
    match status {
        Status::Running => "运行中".into(),
        Status::Paused(w) => format!("暂停：{}", wait_text(w)),
        Status::Idle(b) => format!("空闲：{}", block_text(b, item)),
    }
}

/// 潜行时多给的一行：最靠前的批次进度。
pub(crate) fn progress_line(view: &dyn MachineView) -> Option<String> {
    let b = view.batches().into_iter().next()?;
    Some(format!("进度 {} / {} 毫秒", b.progress_ms, b.duration_ms))
}

fn wait_text(w: Wait) -> &'static str {
    match w {
        Wait::None => "等待",
        Wait::Status(TermStatus::Overvoltage) => "过压隔离",
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => "电压等级不符",
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => "没有供电",
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => "电力不足",
        Wait::PortLimit => "接口功率不足",
        Wait::Link(_) => "线路过载",
    }
}

fn block_text(b: Block, item: &dyn Fn(u32) -> String) -> String {
    match b {
        Block::NoOrder => "没有订单".into(),
        Block::TierTooLow => "机器等级太低".into(),
        Block::MissingInput(i) => format!("缺少 {}", item(i)),
        Block::OutputFull(i) => format!("{} 输出满了", item(i)),
        Block::SlotsBusy => "工位都在忙".into(),
        Block::MissingFluid(_) => "缺少流体".into(),
        Block::FluidFull(_) => "流体槽满了".into(),
    }
}

/// 没有物品绑定的方块没有译名：由 id 生成可读名（`base:ruin_door_t1` → `ruin door t1`），
/// 并把缺译名的 id 记到标准错误，每个 id 只记一次。
pub(crate) fn readable_name(id: &str) -> String {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let first = SEEN
        .get_or_init(Mutex::default)
        .lock()
        .is_ok_and(|mut s| s.insert(id.to_string()));
    if first {
        eprintln!("缺少译名：{id}");
    }
    id.split(':').next_back().unwrap_or(id).replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_time_reads_naturally() {
        assert_eq!(mining_line(0), "瞬间破坏");
        assert_eq!(mining_line(1500), "挖掘 1.5 秒");
        assert_eq!(mining_line(mw_world::UNBREAKABLE), "无法破坏");
    }

    #[test]
    fn look_info_does_not_panic_when_machine_module_is_disabled() {
        let mut g = VoxelGame::new(7, mw_stream::StreamConfig::default()).unwrap();
        g.simulation.disable(mw_mod_machine::MACHINE_ID).unwrap();
        let f = g.player().body.pos.floor().as_ivec3();
        let (at, mut n) = (BlockPos::new(f.x, f.y, f.z), 0);
        while g.block(at).is_none() && n < 300 {
            n += 1;
            g.frame(&Default::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        g.set_block(at, g.registry().lookup("base:stone").unwrap());
        let hit = Hit {
            cell: f,
            normal: glam::IVec3::Y,
            distance: 1.0,
        };
        let info = g.look_info(Some(hit), true).unwrap();
        assert_eq!(info.lines[1], "base:stone · 来源 base");
    }
}
