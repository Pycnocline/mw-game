//! 建造器在服务端看到的世界：开工前的核对、只记改动不落地的读写，以及背包差量。

use super::{MAX_VOLUME, REACH};
use crate::authority::command::chunk_of_block;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::{anyhow, bail, ensure, Result};
use mw_items::{ItemId, ItemRegistry, PlayerInv};
use mw_mod_player::Op;
use mw_packs::area::{AreaError, AreaJob, AreaWorld};
use mw_runtime::action::PlaceGate;
use mw_runtime::ResKey;
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry, AIR, UNBREAKABLE};
use std::collections::{BTreeMap, BTreeSet};

/// 选区大小、远近、压没压着人、材料是否解锁。
pub(super) fn admit(
    st: &AuthorityState,
    feet: [f32; 3],
    [a, b]: [[i32; 3]; 2],
    job: AreaJob,
    (player, creative): (PlayerId, bool),
) -> Result<()> {
    let near = |c: [i32; 3]| {
        let far = (0..3).map(|i| (f64::from(c[i]) + 0.5 - f64::from(feet[i])).powi(2));
        far.sum::<f64>() <= REACH * REACH
    };
    ensure!(near(a) && near(b), "选区离得太远");
    let volume = (0..3).fold(1u64, |v, i| {
        v.saturating_mul(u64::from(a[i].abs_diff(b[i])) + 1)
    });
    ensure!(volume <= MAX_VOLUME, "一次最多圈 {MAX_VOLUME} 格");
    let (AreaJob::Fill(item) | AreaJob::Replace(item)) = job else {
        return Ok(());
    };
    let here = st.dims.current(player).dim;
    let covered = st.online_positions().into_iter().any(|(id, f)| {
        let (lo, hi) = (
            [f[0] - 0.3, f[1], f[2] - 0.3],
            [f[0] + 0.3, f[1] + 1.8, f[2] + 0.3],
        );
        st.dims.current(id).dim == here
            && (0..3).all(|i| hi[i] > a[i].min(b[i]) as f32 && lo[i] < (a[i].max(b[i]) + 1) as f32)
    });
    ensure!(!covered, "有人站在选区里");
    let key = &st.players.registry().get(item).key;
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, key);
    if let Some(why) = locked.filter(|_| !creative) {
        bail!("{why}");
    }
    Ok(())
}

/// 涉及的区块都要归他编辑并载入。`each` 时 `cells` 是逐格清单（撤销），否则是两个角。
pub(super) fn reachable(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    cells: &[[i32; 3]],
    each: bool,
) -> Result<()> {
    let chunks: BTreeSet<_> = if each {
        cells.iter().map(chunk_of_block).collect()
    } else {
        let [a, b] = [chunk_of_block(&cells[0]), chunk_of_block(&cells[1])];
        let span = |p: i32, q: i32| p.min(q)..=p.max(q);
        span(a.x, b.x)
            .flat_map(|x| span(a.y, b.y).map(move |y| (x, y)))
            .flat_map(|(x, y)| span(a.z, b.z).map(move |z| mw_world::ChunkPos::new(x, y, z)))
            .collect()
    };
    for at in chunks {
        ensure!(
            st.grants.can_edit(ticket, at).is_some(),
            "有一部分不归你编辑"
        );
        st.ensure_resident(at)?;
    }
    Ok(())
}

/// 读地形、把改动攒起来的世界。
pub(super) struct Site<'a> {
    st: &'a AuthorityState,
    terrain: &'a TerrainSnapshot,
    reference: &'static Registry,
    pub(super) writes: BTreeMap<[i32; 3], BlockId>,
}

impl<'a> Site<'a> {
    pub(super) fn new(st: &'a AuthorityState, terrain: &'a TerrainSnapshot) -> Result<Self> {
        Ok(Self {
            st,
            terrain,
            reference: crate::authority::block_table::reference()?,
            writes: BTreeMap::new(),
        })
    }

    /// 整格的实心或半透明方块，且拆装它不牵涉机器、容器、液体和多格结构；规则同单机。
    fn plain(&self, block: BlockId) -> Option<ItemId> {
        let name = self.st.block_names.get(block.0 as usize)?;
        let def = self.reference.def(self.reference.lookup(name)?)?;
        let whole = def.solid && (def.opaque || def.translucent);
        let ok = block != AIR
            && whole
            && !def.usable
            && !def.liquid
            && def.break_ms != UNBREAKABLE
            && self.st.block_table.body(block).is_none()
            && mw_mod_blocks::door_boxes(name).is_none()
            && mw_mod_containers::lock_slots(name).is_none();
        let items = self.st.players.registry();
        let item = items.id(&mw_sandbox::mapping::item_for_block(items, name)?)?;
        // 物品放回去得是同一种方块，否则收回再放会换了样子。
        (ok && self.block_of(item) == Some(block)).then_some(item)
    }
}

impl AreaWorld for Site<'_> {
    fn block(&self, cell: [i32; 3]) -> Option<BlockId> {
        if let Some(&new) = self.writes.get(&cell) {
            return Some(new);
        }
        let [x, y, z] = cell;
        let at = BlockPos::new(x, y, z);
        Some(self.terrain.chunks.get(&at.chunk())?.get(at.local()))
    }

    fn set(&mut self, cell: [i32; 3], block: BlockId) {
        self.writes.insert(cell, block);
    }

    fn movable(&self, _cell: [i32; 3], block: BlockId) -> Option<ItemId> {
        self.plain(block)
    }

    fn placeable(&self, block: BlockId) -> Option<ItemId> {
        self.plain(block)
    }

    fn block_of(&self, item: ItemId) -> Option<BlockId> {
        let key = &self.st.players.registry().get(item).key;
        let name = mw_sandbox::mapping::block_for_item(self.reference, key)?;
        self.st.block_table.id(&name)
    }
}

/// 主背包前后的差量折成玩家域操作：先扣后给，腾出的格子能接住退回的东西。
pub(super) fn inventory_ops(
    items: &ItemRegistry,
    before: &PlayerInv,
    after: &PlayerInv,
) -> Vec<Op> {
    let mut net: BTreeMap<String, i64> = BTreeMap::new();
    for (inv, sign) in [(before, -1i64), (after, 1)] {
        for stack in inv.inv.slots().iter().flatten() {
            let key = items.get(stack.item).key.clone();
            *net.entry(key).or_default() += sign * i64::from(stack.count);
        }
    }
    let key = |item: &str| ResKey::plain(item.to_owned());
    let takes = net.iter().filter(|(_, &n)| n < 0).map(|(k, &n)| Op::Take {
        key: key(k),
        count: n.unsigned_abs() as u32,
    });
    let gives = net.iter().filter(|(_, &n)| n > 0).map(|(k, &n)| Op::Give {
        key: key(k),
        count: n as u32,
    });
    takes.chain(gives).collect()
}

/// 规则层的拒绝说给玩家听。
pub(super) fn refusal(e: AreaError) -> anyhow::Error {
    match e {
        AreaError::Busy(ms) => anyhow!("建造器还在忙，{} 秒后再用", ms.div_ceil(1000)),
        AreaError::TooBig(edge) => anyhow!("选区超过这一型的边长上限 {edge}"),
        AreaError::BadBlock => anyhow!("副手的东西不能整片放置"),
        AreaError::Fixed(n) => anyhow!("选区里有 {n} 格不能搬动"),
        AreaError::Unloaded => anyhow!("选区有没加载的地方"),
        AreaError::Rule(why) => anyhow!(why),
    }
}
