//! 持久名称表只增不改：在已有名称前插入新名称后，存档槽位不变，句柄正确重映射。
use mw_runtime::{
    BuildError, Builder, Context, Handle, MemoryStore, Module, ModuleSet, NameRemap, System, Wake,
    World, WorldConfig,
};
use std::sync::{Arc, Mutex};

/// 状态是一个运行期方块句柄；持久化时写存档槽位。读档结果记在共享槽里供测试检查。
#[derive(Clone)]
struct Holder {
    block: Option<Handle>,
    out: Arc<Mutex<Option<Option<Handle>>>>,
}
impl System for Holder {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:holder"
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        unreachable!("使用 save_mapped")
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        unreachable!("使用 restore_mapped")
    }
    fn save_mapped(&self, slots: &NameRemap) -> Vec<u8> {
        let slot = self.block.and_then(|h| slots.slot("block", h)).unwrap();
        slot.to_le_bytes().to_vec()
    }
    fn restore_mapped(&self, _: u32, bytes: &[u8], remap: &NameRemap) -> Result<Self, String> {
        let slot = u32::from_le_bytes(bytes.try_into().map_err(|_| "长度")?);
        *self.out.lock().unwrap() = Some(remap.runtime("block", slot));
        Ok(self.clone())
    }
}

struct Blocks(
    Vec<&'static str>,
    Arc<Mutex<Option<Option<Handle>>>>,
    Handle,
);
impl Module for Blocks {
    fn id(&self) -> &'static str {
        "base:blocks"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("block");
        b.registry()
            .ids("block", self.0.iter().map(|s| s.to_string()))?;
        b.system(Holder {
            block: Some(self.2),
            out: self.1.clone(),
        })
    }
}

fn world(names: Vec<&'static str>, hold: Handle, out: Arc<Mutex<Option<Option<Handle>>>>) -> World {
    ModuleSet::new()
        .add(Blocks(names, out, hold))
        .build(WorldConfig::default())
        .unwrap()
}

#[test]
fn inserting_name_before_existing_keeps_slot_and_remaps_handle() {
    let out = Arc::new(Mutex::new(None));
    let mut store = MemoryStore::default();
    // 旧版本只有 base:b，句柄 0。
    let a = world(vec!["base:b"], Handle(0), out.clone());
    assert_eq!(a.handle("block", "base:b"), Some(Handle(0)));
    a.save(&mut store).unwrap();
    // 新版本在前面插入 base:a，base:b 的运行期句柄变成 1。
    let mut b = world(vec!["base:a", "base:b"], Handle(1), out.clone());
    assert_eq!(b.handle("block", "base:b"), Some(Handle(1)));
    b.load(&mut store).unwrap();
    assert_eq!(*out.lock().unwrap(), Some(Some(Handle(1))));
    // 再存档：base:b 仍占槽 0，base:a 追加在尾部。
    b.save(&mut store).unwrap();
    let c = world(vec!["base:a", "base:b"], Handle(1), out.clone());
    let mut c = c;
    c.load(&mut store).unwrap();
    assert_eq!(*out.lock().unwrap(), Some(Some(Handle(1))));
    let names = c.persisted_names("block").unwrap();
    assert_eq!(names, ["base:b", "base:a"]);
}

#[test]
fn missing_old_name_is_none_not_slot_zero() {
    let out = Arc::new(Mutex::new(None));
    let mut store = MemoryStore::default();
    world(vec!["base:a", "base:b"], Handle(1), out.clone())
        .save(&mut store)
        .unwrap();
    let mut w = world(vec!["base:a"], Handle(0), out.clone());
    w.load(&mut store).unwrap();
    // 存档里的 base:b（槽 1）本次未装配：得到 None，而不是槽 0 的 base:a。
    assert_eq!(*out.lock().unwrap(), Some(None));
    // 停用的名称留在持久表里，重新保存不丢。
    assert_eq!(w.persisted_names("block").unwrap(), ["base:a", "base:b"]);
}
