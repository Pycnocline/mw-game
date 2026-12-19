//! Sites：停用重开后逾期预约只结算一次、显式拆除、认证调用者透传。

use mw_runtime::sites::{Site, SiteViews, Sites};
use mw_runtime::{BlockPos, BuildError, Builder, Module, ModuleSet, RawCmd, WorldConfig};
use mw_save::StateStore;
use std::collections::BTreeMap;
use std::num::NonZeroU64;

#[derive(Default)]
struct MemStore(BTreeMap<String, Vec<u8>>);
impl StateStore for MemStore {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), mw_save::SaveError> {
        self.0.insert(d.to_owned(), b.to_vec());
        Ok(())
    }
}

/// 每次 advance 计一次，并记录放置者与最近一次编辑者。
#[derive(Clone)]
struct Ticker {
    settles: u64,
    owner: u64,
    last_editor: u64,
}
impl Site for Ticker {
    const ID: &'static str = "base:ticker";
    type View = (u64, u64, u64);
    fn place(_: &[&str]) -> Result<Self, String> {
        Err("需要认证身份".into())
    }
    fn place_by(player: Option<u64>, _: &[&str]) -> Result<Self, String> {
        let owner = player.ok_or("需要认证身份")?;
        Ok(Self {
            settles: 0,
            owner,
            last_editor: owner,
        })
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Err("需要认证身份".into())
    }
    fn edit_by(&mut self, player: Option<u64>, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        let p = player.ok_or("需要认证身份")?;
        if p != self.owner {
            return Err("不是所有者".into());
        }
        self.last_editor = p;
        Ok(vec![])
    }
    fn dismantle(&mut self, player: Option<u64>) -> Result<Vec<u8>, String> {
        (player == Some(self.owner))
            .then(Vec::new)
            .ok_or("不是所有者".into())
    }
    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        mw_runtime::sites::next_second(now)
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        self.settles += 1;
        true
    }
    fn view(&self) -> Self::View {
        (self.settles, self.owner, self.last_editor)
    }
    fn encode(&self) -> Vec<u8> {
        [self.settles, self.owner, self.last_editor]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        let n = |i: usize| -> Result<u64, String> {
            Ok(u64::from_le_bytes(
                b.get(i * 8..i * 8 + 8).ok_or("长度")?.try_into().unwrap(),
            ))
        };
        Ok(Self {
            settles: n(0)?,
            owner: n(1)?,
            last_editor: n(2)?,
        })
    }
}

struct Mod;
impl Module for Mod {
    fn id(&self) -> &'static str {
        "base:ticker"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Ticker>::new(b.seed()))
    }
}

fn world(enabled: bool) -> mw_runtime::World {
    let mut set = ModuleSet::new();
    if enabled {
        set.add(Mod);
    }
    set.build(WorldConfig {
        tick_ms: 1000,
        threads: 1,
        seed: 1,
    })
    .unwrap()
}

fn cmd(w: &mut mw_runtime::World, player: u64, op: u64, text: &str) -> Result<(), String> {
    let rev = w.revision("base:ticker").unwrap();
    w.submit(RawCmd {
        player,
        op,
        expected_revision: rev,
        target: "base:ticker".into(),
        payload: text.as_bytes().to_vec(),
    })
    .map(|_| ())
    .map_err(|e| format!("{e:?}"))
}

fn view(w: &mw_runtime::World) -> BTreeMap<BlockPos, std::sync::Arc<(u64, u64, u64)>> {
    w.snapshot::<SiteViews<(u64, u64, u64)>>()
        .unwrap()
        .1
        .clone()
}

#[test]
fn overdue_after_reopen_settles_once() {
    let mut store = MemStore::default();
    let mut a = world(true);
    cmd(&mut a, 7, 1, "place 1 2 3").unwrap();
    a.save(&mut store).unwrap();
    // 模块停用期间世界走过一千万毫秒，停用域原样保留。
    let mut b = world(false);
    b.load(&mut store).unwrap();
    b.advance(10_000_000).unwrap();
    b.save(&mut store).unwrap();
    let mut c = world(true);
    c.load(&mut store).unwrap();
    c.advance(5_000).unwrap();
    let (settles, ..) = *view(&c)[&BlockPos::new(1, 2, 3)];
    // 重开当刻最多补一次，之后每秒一次，绝不是一千万次。
    assert!((1..=7).contains(&settles), "settles = {settles}");
}

#[test]
fn dismantle_clears_state_and_checks_owner() {
    let mut w = world(true);
    cmd(&mut w, 7, 1, "place 0 0 0").unwrap();
    w.advance(3_000).unwrap();
    assert!(cmd(&mut w, 8, 2, "dismantle 0 0 0").is_err());
    assert_eq!(view(&w).len(), 1);
    cmd(&mut w, 7, 3, "dismantle 0 0 0").unwrap();
    assert!(view(&w).is_empty());
    // 队列项已清除：休眠、再推进不会触碰已拆站点，同位置可重新放置。
    w.advance(5_000).unwrap();
    assert!(view(&w).is_empty());
    assert_eq!(w.next_wake_ms(), None);
    cmd(&mut w, 9, 4, "place 0 0 0").unwrap();
    assert_eq!(view(&w)[&BlockPos::new(0, 0, 0)].1, 9);
}

#[test]
fn authenticated_player_reaches_site() {
    let mut w = world(true);
    cmd(&mut w, 7, 1, "place 4 4 4").unwrap();
    assert!(cmd(&mut w, 8, 2, "touch 4 4 4").is_err());
    cmd(&mut w, 7, 3, "touch 4 4 4").unwrap();
    assert_eq!(view(&w)[&BlockPos::new(4, 4, 4)].2, 7);
}
