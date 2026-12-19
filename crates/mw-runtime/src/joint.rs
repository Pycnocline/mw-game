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
                world
                    .views
                    .insert(b.name, (b.revision, b.system.snapshot()));
            }
        }
    }
}

/// 两个固定步之间修改拓扑或投料时，旧状态先运行到命令时刻。
/// 候选副本只用于非整步命令。命令被拒绝时双方及修订号均不变。
pub(crate) fn between_ticks(
    world: &mut World,
    cmd: &crate::RawCmd,
) -> Result<Option<Vec<u8>>, crate::CommandError> {
    use crate::CommandError::Rejected;
    let now = world.now_ms;
    if now % u64::from(world.cfg.tick_ms) == 0 {
        return Ok(None);
    }
    let Some(joint) = world
        .joints
        .iter()
        .find(|j| j.sides.iter().any(|s| s.0 == cmd.target))
    else {
        return Ok(None);
    };
    let (mut a, mut b) = (None, None);
    for node in world.batches.iter_mut().flat_map(|batch| &mut batch.nodes) {
        if node.name == joint.sides[0].0 {
            a = Some(node);
        } else if node.name == joint.sides[1].0 {
            b = Some(node);
        }
    }
    let (Some(a), Some(b)) = (a, b) else {
        return Ok(None);
    };
    let candidate = |node: &Node| {
        node.system
            .restore(node.version, &node.system.save())
            .map_err(Rejected)
    };
    let mut left = candidate(a)?;
    let mut right = candidate(b)?;
    let (change_a, change_b) = (joint.commit)(
        left.system_mut(),
        right.system_mut(),
        now,
        world.pool.as_deref(),
    );
    let (target, other, changed) = if cmd.target == a.name {
        (&mut left, b.name, change_b)
    } else {
        (&mut right, a.name, change_a)
    };
    let result = target
        .command_as(cmd.player, now, &cmd.payload)
        .map_err(Rejected)?;
    a.system = left;
    b.system = right;
    if changed {
        let node = if a.name == other { a } else { b };
        node.revision += 1;
        world
            .views
            .insert(node.name, (node.revision, node.system.snapshot()));
    }
    Ok(Some(result))
}
