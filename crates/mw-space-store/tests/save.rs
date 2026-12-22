//! 存档往返、只写改过的页、登记顺序变化。
mod common;
use common::{at, registry, Memory, BOX, STONE};
use mw_space_store::{SaveLedger, Spaces, Wrap, DOMAIN};
use mw_world::BlockRegistry;

fn cells(s: &Spaces) -> Vec<Vec<(mw_world::BlockPos, mw_world::BlockId)>> {
    s.iter().map(|(_, s)| s.cells()).collect()
}

#[test]
fn everything_comes_back() {
    let reg = registry(&["t:stone", "t:box"]);
    let (mut disk, mut s, mut ledger) = (Memory::default(), Spaces::new(), SaveLedger::default());
    let gone = s.create(None);
    let ring = s.create(Wrap::new(480, 80));
    let cart = s.create(None);
    s.remove(gone);
    s.get_mut(ring).unwrap().set(at(479, -3, 79), STONE);
    s.get_mut(cart).unwrap().set(at(-32768, 32767, -1), BOX);
    s.get_mut(cart).unwrap().set_note(vec![1, 2, 3]);
    assert_eq!(s.save(&mut disk, &mut ledger, &reg).unwrap(), 2);

    let (mut back, _, missing) = Spaces::load(&mut disk, &reg).unwrap();
    assert!(missing.is_empty());
    assert_eq!(cells(&back), cells(&s));
    assert_eq!(back.get(ring).unwrap().wrap(), Wrap::new(480, 80));
    assert_eq!(back.get(cart).unwrap().note(), [1, 2, 3]);
    assert!(back.get_mut(cart).unwrap().take_changes().is_empty());
    assert_ne!(back.create(None), gone, "删掉的编号不再使用");
}

#[test]
fn only_changed_pages_are_written_even_after_a_reload() {
    let reg = registry(&["t:stone", "t:box"]);
    let (mut disk, mut s, mut ledger) = (Memory::default(), Spaces::new(), SaveLedger::default());
    let key = s.create(Wrap::new(480, 80));
    for u in 0..480 {
        s.get_mut(key).unwrap().set(at(u, 0, 5), STONE);
    }
    assert_eq!(s.save(&mut disk, &mut ledger, &reg).unwrap(), 8);
    assert_eq!(s.save(&mut disk, &mut ledger, &reg).unwrap(), 0);
    let (mut s, mut ledger, _) = Spaces::load(&mut disk, &reg).unwrap();
    s.get_mut(key).unwrap().set(at(100, 1, 5), BOX);
    s.get_mut(key).unwrap().set_note(vec![9]);
    assert_eq!(s.save(&mut disk, &mut ledger, &reg).unwrap(), 1);
    // 清空一页后，那一页从存档里消失。
    for u in 0..64 {
        s.get_mut(key).unwrap().set(at(u, 0, 5), mw_world::AIR);
    }
    s.save(&mut disk, &mut ledger, &reg).unwrap();
    assert_eq!(disk.0.len(), 1 + 7);
    let (back, _, _) = Spaces::load(&mut disk, &reg).unwrap();
    assert_eq!(cells(&back), cells(&s));
}

/// 只重写一页时，其余旧页仍按旧登记顺序记着名称，换顺序后也要读对。
#[test]
fn block_order_may_change_between_saves() {
    let old = registry(&["t:stone", "t:box"]);
    let (mut disk, mut s, mut ledger) = (Memory::default(), Spaces::new(), SaveLedger::default());
    let key = s.create(None);
    s.get_mut(key).unwrap().set(at(0, 0, 0), STONE);
    s.get_mut(key).unwrap().set(at(100, 0, 0), BOX);
    s.save(&mut disk, &mut ledger, &old).unwrap();

    let new = registry(&["t:extra", "t:box", "t:stone"]);
    let stone = new.lookup("t:stone").unwrap();
    let (mut s, mut ledger, _) = Spaces::load(&mut disk, &new).unwrap();
    s.get_mut(key).unwrap().set(at(1, 0, 0), stone);
    assert_eq!(s.save(&mut disk, &mut ledger, &new).unwrap(), 1);
    let (s, _, _) = Spaces::load(&mut disk, &new).unwrap();
    let space = s.get(key).unwrap();
    assert_eq!(space.get(at(0, 0, 0)), stone);
    assert_eq!(space.get(at(100, 0, 0)), new.lookup("t:box").unwrap());

    let less = registry(&["t:stone"]);
    let (s, _, missing) = Spaces::load(&mut disk, &less).unwrap();
    assert_eq!(missing, ["t:box"]);
    assert_eq!(s.get(key).unwrap().cells().len(), 2);
}

#[test]
fn damage_is_reported() {
    let reg = registry(&["t:stone"]);
    let (mut disk, mut s, mut ledger) = (Memory::default(), Spaces::new(), SaveLedger::default());
    let key = s.create(None);
    s.get_mut(key).unwrap().set(at(0, 0, 0), STONE);
    s.save(&mut disk, &mut ledger, &reg).unwrap();
    let whole = disk.0.clone();
    for name in whole.keys() {
        disk.0 = whole.clone();
        disk.0.get_mut(name).unwrap().pop();
        assert!(Spaces::load(&mut disk, &reg).is_err(), "{name} 缺了一字节");
    }
    disk.0.clear();
    assert!(Spaces::load(&mut disk, &reg)
        .unwrap()
        .0
        .iter()
        .next()
        .is_none());
    assert!(!whole[DOMAIN].is_empty());
}

#[test]
fn a_world_that_never_had_a_space_writes_nothing() {
    let reg = registry(&["t:stone"]);
    let (mut disk, mut s, mut ledger) = (Memory::default(), Spaces::new(), SaveLedger::default());
    s.save(&mut disk, &mut ledger, &reg).unwrap();
    assert!(disk.0.is_empty());
    // 有过又删光的要写，否则旧的那份会留在存档里。
    let key = s.create(None);
    s.get_mut(key).unwrap().set(at(0, 0, 0), STONE);
    s.save(&mut disk, &mut ledger, &reg).unwrap();
    s.remove(key);
    s.save(&mut disk, &mut ledger, &reg).unwrap();
    assert_eq!(Spaces::load(&mut disk, &reg).unwrap().0.iter().count(), 0);
}
