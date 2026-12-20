//! 测试用假域：三个域实现 `Domain`，接线按操作表驱动。
#![allow(dead_code, missing_docs)]

use mw_actions::table::{CONTAINERS, DROPS, PLAYER, TERRAIN};
use mw_actions::{Lookup, Part, Request, Wiring};
use mw_runtime::action::{
    Checked, Domain, Ledger, Pin, Place, Reason, Reject, ResKey, Scope, ScopeKey, Stage,
};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct View {
    pub revs: BTreeMap<Scope, u64>,
    pub stock: BTreeMap<(Place, ResKey), i64>,
    pub room: Option<i64>,
    pub reason: Option<Reason>,
    pub give: i64,
    pub player_writes_block: bool,
}

impl View {
    pub fn new() -> Self {
        Self {
            give: 1,
            reason: Some(Reason::BlockDrop),
            ..Self::default()
        }
    }
    pub fn rev(&self, scope: &Scope) -> u64 {
        self.revs.get(scope).copied().unwrap_or(0)
    }
}

impl Lookup for View {
    fn revision(&self, scope: &Scope) -> Option<u64> {
        Some(self.rev(scope))
    }
    fn stock(&self, place: &Place, key: &ResKey) -> Option<i64> {
        self.stock.get(&(*place, key.clone())).copied()
    }
    fn room(&self, _: &Place, _: &ResKey) -> Option<i64> {
        self.room
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Trace(pub Vec<u8>);

impl Stage for Trace {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(bytes.to_vec()))
    }
}

pub fn block(pos: [i32; 3]) -> Scope {
    Scope {
        domain: TERRAIN,
        key: ScopeKey::Block(pos),
    }
}
pub fn player(id: u64) -> Scope {
    Scope {
        domain: PLAYER,
        key: ScopeKey::Player(id),
    }
}

pub fn stone() -> ResKey {
    ResKey::plain("stone")
}

pub struct Terrain;
pub struct Player;
pub struct Chest;

impl Domain for Terrain {
    const ID: &'static str = TERRAIN;
    type Intent = [i32; 3];
    type Plan = [i32; 3];
    type View = View;
    type Stage = Trace;
    fn check(v: &View, pos: &[i32; 3]) -> Result<Checked<[i32; 3]>, Reject> {
        let scope = block(*pos);
        let mut ledger = Ledger::default();
        if let Some(r) = v.reason {
            ledger.push(stone(), Place::Mint(r), -1);
        }
        Ok(Checked {
            plan: *pos,
            reads: vec![Pin {
                scope,
                rev: v.rev(&scope),
            }],
            writes: vec![Pin {
                scope,
                rev: v.rev(&scope),
            }],
            ledger,
        })
    }
    fn apply(_: &View, s: &mut Trace, _: &[i32; 3]) -> Result<(), Reject> {
        s.0.push(b'T');
        Ok(())
    }
}

impl Domain for Player {
    const ID: &'static str = PLAYER;
    type Intent = (u64, [i32; 3]);
    type Plan = u64;
    type View = View;
    type Stage = Trace;
    fn check(v: &View, &(id, pos): &(u64, [i32; 3])) -> Result<Checked<u64>, Reject> {
        let scope = player(id);
        let mut ledger = Ledger::default();
        if v.give != 0 {
            ledger.push(stone(), Place::Inventory(id), v.give);
        }
        let mut writes = vec![Pin {
            scope,
            rev: v.rev(&scope),
        }];
        if v.player_writes_block {
            let b = block(pos);
            writes.push(Pin {
                scope: b,
                rev: v.rev(&b),
            });
        }
        Ok(Checked {
            plan: id,
            reads: writes.clone(),
            writes,
            ledger,
        })
    }
    fn apply(_: &View, s: &mut Trace, _: &u64) -> Result<(), Reject> {
        s.0.push(b'P');
        Ok(())
    }
}

impl Domain for Chest {
    const ID: &'static str = CONTAINERS;
    type Intent = [i32; 3];
    type Plan = ();
    type View = View;
    type Stage = Trace;
    fn check(_: &View, _: &[i32; 3]) -> Result<Checked<()>, Reject> {
        Ok(Checked {
            plan: (),
            reads: vec![],
            writes: vec![],
            ledger: Ledger::default(),
        })
    }
    fn apply(_: &View, s: &mut Trace, _: &()) -> Result<(), Reject> {
        s.0.push(b'C');
        Ok(())
    }
}

#[derive(Default)]
pub struct Plans {
    pub terrain: Option<[i32; 3]>,
    pub player: Option<u64>,
    pub chest: Option<()>,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stages {
    pub terrain: Trace,
    pub player: Trace,
    pub chest: Trace,
    pub order: Vec<&'static str>,
}

pub struct Fake;

fn pos(req: &Request) -> [i32; 3] {
    match req.action {
        mw_actions::Action::Break { pos, .. } | mw_actions::Action::UseBlock { pos, .. } => pos,
        _ => [0; 3],
    }
}

impl Wiring for Fake {
    type Views = View;
    type Stages = Stages;
    type Plans = Plans;

    fn check(
        &self,
        v: &View,
        req: &Request,
        domain: &'static str,
        p: &mut Plans,
    ) -> Result<Part, Reject> {
        match domain {
            TERRAIN => {
                let c = Terrain::check(v, &pos(req))?;
                p.terrain = Some(c.plan);
                Ok(Part::of::<Terrain>(&c))
            }
            PLAYER => {
                let c = Player::check(v, &(req.player, pos(req)))?;
                p.player = Some(c.plan);
                Ok(Part::of::<Player>(&c))
            }
            CONTAINERS => {
                let c = Chest::check(v, &pos(req))?;
                let () = c.plan;
                p.chest = Some(());
                Ok(Part::of::<Chest>(&c))
            }
            // 掉落域在挖掘里只在“掉落落地”时有活，其余是空部件。
            DROPS => Ok(Part {
                domain: DROPS,
                reads: Vec::new(),
                writes: Vec::new(),
                ledger: Ledger::default(),
            }),
            _ => Err(Reject::Invalid("未知域")),
        }
    }

    fn apply(
        &self,
        v: &View,
        _: &Request,
        domain: &'static str,
        p: &Plans,
        s: &mut Stages,
    ) -> Result<(), Reject> {
        match domain {
            TERRAIN => Terrain::apply(
                v,
                &mut s.terrain,
                p.terrain.as_ref().ok_or(Reject::Missing)?,
            )?,
            PLAYER => Player::apply(v, &mut s.player, p.player.as_ref().ok_or(Reject::Missing)?)?,
            CONTAINERS => Chest::apply(v, &mut s.chest, p.chest.as_ref().ok_or(Reject::Missing)?)?,
            DROPS => {}
            _ => return Err(Reject::Invalid("未知域")),
        }
        s.order.push(domain);
        Ok(())
    }
}

pub fn request(action: mw_actions::Action) -> Request {
    Request {
        player: 7,
        op: 1,
        now_ms: 1000,
        seq: 1,
        action,
        expect: vec![],
    }
}
