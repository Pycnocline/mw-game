//! 跨域结算在并行批次前按登记顺序完成。借用只限当前提交，禁止跨帧保留句柄。
use crate::{system::Node, BuildError, ModuleSet, System, World};
use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) type Guard = fn(&World, &crate::RawCmd) -> Result<(), String>;

type Commit = dyn Fn(&mut dyn Any, &mut dyn Any, u64, Option<&rayon::ThreadPool>) -> (bool, bool)
    + Send
    + Sync;

#[derive(Clone)]
pub(crate) struct Joint {
    sides: [(&'static str, TypeId); 2],
    commit: Arc<Commit>,
}

impl ModuleSet {
    /// 在主系统到期时由装配入口协调两份状态，返回双方的快照是否有变化。
    /// 任一方停用则不结算。回调须先完成校验，再一次性提交，不能保留对方状态。
    pub fn coordinate<A: System, B: System>(
        &mut self,
        primary: &'static str,
        other: &'static str,
        commit: fn(&mut A, &mut B, u64) -> (bool, bool),
    ) {
        self.coordinate_with_pool(primary, other, move |a, b, now, _| commit(a, b, now));
    }

    /// 与 [`ModuleSet::coordinate`] 使用相同的提交规则。正常推进和步间命令都可
    /// 在回调期间借用世界线程池。单线程世界传入 `None`，由回调直接串行执行。
    pub fn coordinate_with_pool<A: System, B: System>(
        &mut self,
        primary: &'static str,
        other: &'static str,
        commit: impl Fn(&mut A, &mut B, u64, Option<&rayon::ThreadPool>) -> (bool, bool)
            + Send
            + Sync
            + 'static,
    ) {
        self.joints.push(Joint {
            sides: [(primary, TypeId::of::<A>()), (other, TypeId::of::<B>())],
            commit: Arc::new(move |a, b, now, pool| {
                commit(
                    a.downcast_mut().expect("已校验主系统类型"),
                    b.downcast_mut().expect("已校验对端类型"),
                    now,
                    pool,
                )
            }),
        });
    }
}

impl Joint {
    pub(crate) fn validate(
        &self,
        nodes: &mut BTreeMap<&'static str, Node>,
    ) -> Result<(), BuildError> {
        if self.sides[0].0 == self.sides[1].0 {
            return Err(BuildError::Invalid(self.sides[0].0.into()));
        }
        for (name, kind) in self.sides {
            if let Some(node) = nodes.get_mut(name) {
                if (*node.system.system_mut()).type_id() != kind {
                    return Err(BuildError::Invalid(name.into()));
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn run(world: &mut World, now: u64) {
    for joint in &world.joints {
        let (mut a, mut b) = (None, None);
        for node in world.batches.iter_mut().flat_map(|batch| &mut batch.nodes) {
            if node.name == joint.sides[0].0 && node.due == Some(now) {
                a = Some(node);
            } else if node.name == joint.sides[1].0 {
                b = Some(node);
            }
        }
        let (Some(a), Some(b)) = (a, b) else { continue };
        let (first, second) = (joint.commit)(
            a.system.system_mut(),
            b.system.system_mut(),
            now,
            world.pool.as_deref(),
        );
        a.dirty |= first;
        if second {
            if b.due == Some(now) {
                b.dirty = true;
            } else {
                b.revision += 1;
                b.publish(&mut world.views);
            }
        }
    }
}

pub(crate) fn next_due(
    wake: Option<crate::Wake>,
    current: Option<u64>,
    now: u64,
    tick_ms: u64,
) -> Option<u64> {
    let next_tick = || now.checked_add(tick_ms - now % tick_ms);
    match wake {
        None => current.or_else(next_tick),
        Some(crate::Wake::Idle) => None,
        Some(crate::Wake::EveryTick) => next_tick(),
        Some(crate::Wake::At(t)) if t > now => Some(t),
        // 命令已经提交。无效时刻最早在下一毫秒处理，避免同刻自旋。
        Some(crate::Wake::At(_)) => now.checked_add(1),
    }
}

fn pair_mut<T>(items: &mut [T], left: usize, right: usize) -> (&mut T, &mut T) {
    assert_ne!(left, right, "联合结算双方不能为同一系统");
    if left < right {
        let (head, tail) = items.split_at_mut(right);
        (&mut head[left], &mut tail[0])
    } else {
        let (head, tail) = items.split_at_mut(left);
        (&mut tail[0], &mut head[right])
    }
}

/// 两个固定步之间修改拓扑或投料时，旧状态先运行到命令时刻。
/// 候选副本只用于非整步命令。命令被拒绝时全部参与者及修订号均不变。
pub(crate) fn between_ticks(
    world: &mut World,
    cmd: &crate::RawCmd,
) -> Result<Option<Vec<u8>>, crate::CommandError> {
    use crate::CommandError::Rejected;
    let now = world.now_ms;
    if now % u64::from(world.cfg.tick_ms) == 0 {
        return Ok(None);
    }
    let mut locations: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for (bi, batch) in world.batches.iter().enumerate() {
        for (ni, node) in batch.nodes.iter().enumerate() {
            locations.insert(node.name, (bi, ni));
        }
    }
    let mut active = Vec::new();
    let mut participants: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (ji, joint) in world.joints.iter().enumerate() {
        let [left, right] = [joint.sides[0].0, joint.sides[1].0];
        if left != cmd.target && right != cmd.target {
            continue;
        }
        if !locations.contains_key(left) || !locations.contains_key(right) {
            continue;
        }
        let next_idx = participants.len();
        let li = *participants.entry(left).or_insert(next_idx);
        let next_idx = participants.len();
        let ri = *participants.entry(right).or_insert(next_idx);
        active.push((ji, li, ri));
    }
    if active.is_empty() {
        return Ok(None);
    }
    // 命令目标可能是任意一侧，也可能同时参与多次结算。只预检一次。
    let (bi, ni) = locations[cmd.target.as_str()];
    world.batches[bi].nodes[ni]
        .system
        .preflight_command(cmd.player, now, &cmd.payload)
        .map_err(Rejected)?;
    let mut ordered: Vec<(&'static str, usize, usize)> = vec![("", 0, 0); participants.len()];
    for (&name, &idx) in &participants {
        let (bi, ni) = locations[name];
        ordered[idx] = (name, bi, ni);
    }
    let mut candidates = Vec::with_capacity(ordered.len());
    for &(_, bi, ni) in &ordered {
        let node = &world.batches[bi].nodes[ni];
        candidates.push(
            node.system
                .restore(node.version, &node.system.save())
                .map_err(Rejected)?,
        );
    }
    let mut changed = vec![false; ordered.len()];
    for (ji, li, ri) in active {
        let (left, right) = pair_mut(&mut candidates, li, ri);
        let (change_a, change_b) = (world.joints[ji].commit)(
            left.system_mut(),
            right.system_mut(),
            now,
            world.pool.as_deref(),
        );
        changed[li] |= change_a;
        changed[ri] |= change_b;
    }
    let target_idx = participants[cmd.target.as_str()];
    let result = candidates[target_idx]
        .command_as(cmd.player, now, &cmd.payload)
        .map_err(Rejected)?;
    let tick_ms = u64::from(world.cfg.tick_ms);
    for ((name, bi, ni), (system, did_change)) in
        ordered.into_iter().zip(candidates.into_iter().zip(changed))
    {
        let node = &mut world.batches[bi].nodes[ni];
        node.replace(system);
        if name != cmd.target && did_change {
            node.revision += 1;
            if node.due.is_none() {
                node.due = next_due(node.system.wake_after_command(now), node.due, now, tick_ms);
            }
            node.publish(&mut world.views);
        }
    }
    Ok(Some(result))
}
