//! 分页系统在代文件存档里只重写改过的页，读档得到完整的一代（#1239）。

use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, NameRemap, PagedState, RawCmd, Reader,
    SavedPage, StateStore, StoreError, System, Wake, World, WorldConfig, Writer,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 合成域：记录号除以 4 得页号，每页带单调修订。
#[derive(Default)]
struct Records {
    pages: BTreeMap<u64, (u64, BTreeMap<u64, u64>)>,
    next_rev: u64,
    encoded: Arc<AtomicUsize>,
}

impl Records {
    /// 值为 0 表示删掉记录。
    fn set(&mut self, id: u64, value: u64) {
        self.next_rev += 1;
        let page = self.pages.entry(id / 4).or_default();
        page.0 = self.next_rev;
        if value == 0 {
            page.1.remove(&id);
        } else {
            page.1.insert(id, value);
        }
        if page.1.is_empty() {
            self.pages.remove(&(id / 4));
        }
    }

    fn all(&self) -> Vec<(u64, u64)> {
        let each = self.pages.values().flat_map(|p| &p.1);
        each.map(|(k, v)| (*k, *v)).collect()
    }

    fn encode(&self, key: u64) -> Vec<u8> {
        let mut w = Writer::new();
        for (id, v) in &self.pages[&key].1 {
            w.u64(*id).u64(*v);
        }
        w.finish()
    }
}

impl PagedState for Records {
    fn pages(&self) -> Vec<(u64, u64)> {
        self.pages.iter().map(|(k, p)| (*k, p.0)).collect()
    }
    fn save_root(&self, _: &NameRemap) -> Vec<u8> {
        Writer::new().u64(self.next_rev).finish()
    }
    fn save_page(&self, key: u64, _: &NameRemap) -> Vec<u8> {
        self.encoded.fetch_add(1, Ordering::SeqCst);
        self.encode(key)
    }
}

impl System for Records {
    type Snapshot = Vec<(u64, u64)>;
    fn name(&self) -> &'static str {
        "base:records"
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn command(&mut self, _: u64, p: &[u8]) -> Result<Vec<u8>, String> {
        let mut r = Reader::new(p);
        self.set(r.u64()?, r.u64()?);
        Ok(vec![])
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.all()
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        for (id, v) in self.all() {
            w.u64(id).u64(v);
        }
        w.finish()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let mut next = Records {
            encoded: self.encoded.clone(),
            ..Default::default()
        };
        while !r.is_empty() {
            next.set(r.u64()?, r.u64()?);
        }
        Ok(next)
    }
    fn paged(&self) -> Option<&dyn PagedState> {
        Some(self)
    }
    fn restore_paged(
        &self,
        _: u32,
        root: &[u8],
        pages: &[SavedPage],
        _: &NameRemap,
    ) -> Result<Self, String> {
        let mut next = Records {
            next_rev: Reader::new(root).u64()?,
            encoded: self.encoded.clone(),
            ..Default::default()
        };
        for (key, rev, bytes) in pages {
            let page = next.pages.entry(*key).or_default();
            page.0 = *rev;
            let mut r = Reader::new(bytes);
            while !r.is_empty() {
                page.1.insert(r.u64()?, r.u64()?);
            }
        }
        Ok(next)
    }
}

struct Mod(Arc<AtomicUsize>);
impl Module for Mod {
    fn id(&self) -> &'static str {
        "base:paged"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Records {
            encoded: self.0.clone(),
            ..Default::default()
        })
    }
}

fn world(encoded: &Arc<AtomicUsize>) -> World {
    let mut set = ModuleSet::new();
    set.add(Mod(encoded.clone()));
    set.build(WorldConfig::default()).unwrap()
}

fn set(world: &mut World, id: u64, value: u64) {
    let payload = Writer::new().u64(id).u64(value).finish();
    let expected_revision = world.revision("base:records").unwrap();
    world
        .submit(RawCmd {
            player: 1,
            op: expected_revision + 1,
            expected_revision,
            target: "base:records".into(),
            payload,
        })
        .unwrap();
}

/// 按代提交的内存存储：分组内的改动要么整体生效，要么丢弃。
#[derive(Default)]
struct Gens {
    data: BTreeMap<String, Vec<u8>>,
    group: Option<BTreeMap<String, Vec<u8>>>,
    writes: Vec<String>,
}

impl StateStore for Gens {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.group.as_ref().unwrap_or(&self.data).get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), StoreError> {
        self.writes.push(d.into());
        let map = self.group.as_mut().unwrap_or(&mut self.data);
        map.insert(d.into(), b.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, d: &str) -> Result<(), StoreError> {
        self.group.as_mut().unwrap_or(&mut self.data).remove(d);
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        true
    }
    fn begin_group(&mut self) -> bool {
        let opened = self.group.is_none();
        self.group.get_or_insert_with(|| self.data.clone());
        opened
    }
    fn end_group(&mut self, opened: bool, commit: bool) -> Result<(), StoreError> {
        if opened {
            let group = self.group.take();
            if let Some(g) = group.filter(|_| commit) {
                self.data = g;
            }
        }
        Ok(())
    }
}

fn values(world: &World) -> Vec<(u64, u64)> {
    world
        .snapshot_of::<Vec<(u64, u64)>>("base:records")
        .unwrap()
        .1
        .clone()
}

const PAGE_2: &str = "pg--base-records--0000000000000002";

#[test]
fn only_changed_pages_are_encoded_and_everything_reloads() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    for id in 0..40 {
        set(&mut w, id, id + 1);
    }
    let count = |w: &World, store: &mut Gens| {
        let before = encoded.load(Ordering::SeqCst);
        w.save(store).unwrap();
        encoded.load(Ordering::SeqCst) - before
    };
    assert_eq!(count(&w, &mut store), 10);
    store.writes.clear();
    assert_eq!(count(&w, &mut store), 0);
    assert!(!store.writes.iter().any(|d| d.starts_with("pg--")));
    set(&mut w, 5, 99);
    assert_eq!(count(&w, &mut store), 1);
    // 删空一页，再在同一页键重建。
    for id in 8..12 {
        set(&mut w, id, 0);
    }
    assert_eq!(count(&w, &mut store), 0);
    assert!(!store.data.contains_key(PAGE_2));
    set(&mut w, 9, 7);
    assert_eq!(count(&w, &mut store), 1);

    let want = values(&w);
    let mut loaded = world(&encoded);
    loaded.load(&mut store).unwrap();
    assert_eq!(values(&loaded), want);
    assert_eq!(count(&loaded, &mut store), 0);
    set(&mut loaded, 1, 100);
    assert_eq!(count(&loaded, &mut store), 1);
}

#[test]
fn abandoned_group_is_rewritten_next_time() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    set(&mut w, 1, 1);
    w.save(&mut store).unwrap();
    set(&mut w, 1, 2);
    let opened = store.begin_group();
    w.save(&mut store).unwrap();
    store.end_group(opened, false).unwrap();
    w.save(&mut store).unwrap();
    let mut loaded = world(&encoded);
    loaded.load(&mut store).unwrap();
    assert_eq!(values(&loaded), vec![(1, 2)]);
}

#[test]
fn missing_or_swapped_page_refuses_to_load() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    set(&mut w, 8, 1);
    set(&mut w, 0, 1);
    w.save(&mut store).unwrap();
    let page = store.data[PAGE_2].clone();
    for damaged in [
        None,
        Some(store.data["pg--base-records--0000000000000000"].clone()),
    ] {
        match damaged {
            Some(other) => store.data.insert(PAGE_2.into(), other),
            None => store.data.remove(PAGE_2),
        };
        assert!(world(&encoded).load(&mut store).is_err());
    }
    store.data.insert(PAGE_2.into(), page);
    world(&encoded).load(&mut store).unwrap();
}
