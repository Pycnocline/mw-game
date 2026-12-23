//! 存档的方块表只记名字；整机占哪几格、朝哪边从参考表补回来，工厂据此从任意一格接电、收命令。

use super::reference;
use anyhow::{anyhow, Result};
use mw_world::state::StateInfo;
use mw_world::{BlockId, BlockRegistry, Body, Registry};

/// 按名字给 `blocks` 里的整机主格补上占的格子和朝向，编号和名字不变。
pub(in crate::authority) fn learn_bodies(blocks: &mut Registry) -> Result<()> {
    let known = reference()?;
    for i in 0..blocks.len() as u32 {
        let id = BlockId(i);
        let Some(def) = blocks.def(id).and_then(|d| known.lookup(&d.name)) else {
            continue;
        };
        let Some(body @ Body::Home(_)) = known.body(def).cloned() else {
            continue;
        };
        // 朝向按编号顺序认；存档里四个朝向没有挨着时不认，免得指到别的方块。
        let first = known.state(def).and_then(|s| {
            let name = &known.def(s.first)?.name;
            let first = blocks.lookup(name)?;
            (first.0 + u32::from(s.index) == i).then_some(StateInfo { first, ..s })
        });
        blocks
            .update(id, |d| {
                d.body = Some(body);
                d.state = first;
            })
            .map_err(|e| anyhow!(e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockDef;

    #[test]
    fn a_table_of_bare_names_learns_which_cells_a_machine_takes() {
        let known = reference().unwrap();
        let first = known.lookup("base:crusher_t4").unwrap();
        let mut blocks = Registry::new();
        blocks.register(BlockDef::solid("base:other", 1)).unwrap();
        for i in 0..4 {
            let name = &known.def(BlockId(first.0 + i)).unwrap().name;
            blocks.register(BlockDef::solid(name, 1)).unwrap();
        }
        learn_bodies(&mut blocks).unwrap();
        let mine = blocks.lookup("base:crusher_t4").unwrap();
        for i in 0..4 {
            let id = BlockId(mine.0 + i);
            assert_eq!(blocks.body(id), known.body(BlockId(first.0 + i)));
            let state = blocks.state(id).unwrap();
            assert_eq!((state.first, u32::from(state.index)), (mine, i));
        }
        let other = blocks.lookup("base:other").unwrap();
        assert!(blocks.body(other).is_none() && blocks.state(other).is_none());
    }
}
