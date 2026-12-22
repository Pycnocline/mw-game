//! 推进一步：装地形、攒力、交给求解器、处理撞击。
use crate::body::{Frame, Water};
use crate::cell::Cell3;
use crate::craft::{Craft, CraftId};
use crate::damage;
use crate::skin;
use crate::terrain::{chunk_of, Ground};
use crate::wheel::{self, Touch};
use crate::world::{Event, World};
use rapier3d::prelude as rp;
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;

/// 每步最多提前装几块地形。
const AHEAD: usize = 6;

fn cover(lo: Vector, hi: Vector, out: &mut BTreeSet<Cell3>) {
    let f = |v: Vector| chunk_of([v.x, v.y, v.z].map(|v| v.floor() as i32));
    let (a, b) = (f(lo), f(hi));
    for x in a[0]..=b[0] {
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                out.insert([x, y, z]);
            }
        }
    }
}

fn water_at(c: &Craft, p: Vector, ground: &dyn Ground) -> Water {
    let level = ground.water(
        [p.x, p.y, p.z].map(|v| v.floor() as i32),
        c.reach.ceil() as i32 + 1,
    );
    Water {
        level: level.unwrap_or(f32::MIN),
        near: level.is_some_and(|l| p.y - c.reach < l + 1.0),
    }
}

impl World {
    fn query_broad(&self) -> rp::DefaultBroadPhase {
        let handles: Vec<_> = self.colliders.iter().map(|(h, _)| h).collect();
        let mut bp = rp::DefaultBroadPhase::new();
        let params = rp::IntegrationParameters {
            dt: self.dt,
            ..Default::default()
        };
        bp.update(
            &params,
            &self.colliders,
            &self.bodies,
            &handles,
            &[],
            &mut Vec::new(),
        );
        bp
    }

    /// 推进一个固定步长，返回这一步发生的事。
    pub fn step(&mut self, ground: &dyn Ground) -> Vec<Event> {
        self.now += 1;
        let fresh_terrain = self.load(ground);
        // 仅当本步刚装入地形时用只读临时粗筛供车轮射线查询，不提前改动窄筛或休眠岛状态。
        let temp_bp = fresh_terrain.then(|| self.query_broad());
        let ids: Vec<CraftId> = self.crafts.keys().copied().collect();
        for &id in &ids {
            self.push(id, ground, temp_bp.as_ref());
        }
        for &id in &ids {
            self.press(id);
        }
        let set = rp::IntegrationParameters {
            dt: self.dt,
            ..Default::default()
        };
        let g = self.gravity_sample([0.0; 3], self.time_ms).accel;
        self.pipeline.step(
            Vector::new(g[0] as f32, g[1] as f32, g[2] as f32),
            &set,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            &mut self.soft,
            &mut self.ccd,
            &(),
            &(),
        );
        let mut events = self.crash(ground);
        for &id in &ids {
            self.limit(id, &mut events);
        }
        self.record_step_motion(&ids);
        events
    }

    /// 压住太快的速度和转速，移除掉出世界的。
    fn limit(&mut self, id: CraftId, events: &mut Vec<Event>) {
        let Some(c) = self.crafts.get(&id) else {
            return;
        };
        let b = &mut self.bodies[c.body];
        let (v, w) = (b.linvel(), b.angvel());
        if v.length() > self.tune.top_speed {
            b.set_linvel(v.clamp_length_max(self.tune.top_speed), false);
        }
        if w.length() > self.tune.top_spin {
            b.set_angvel(w.clamp_length_max(self.tune.top_spin), false);
        }
        if b.center_of_mass().y < self.tune.floor {
            self.remove(id);
            events.push(Event::Gone(id));
        }
    }

    /// 装地形：脚下的马上装，半秒后才到的分几步装。返回本步是否新装或替换了地形碰撞体。
    fn load(&mut self, ground: &dyn Ground) -> bool {
        let (now, dt) = (self.now, self.dt);
        let mut spare = AHEAD;
        let mut changed = false;
        let mut crafts = std::mem::take(&mut self.crafts);
        for c in crafts.values_mut() {
            let b = &self.bodies[c.body];
            if b.is_sleeping() {
                continue;
            }
            c.slack -= (b.linvel().length() + b.angvel().length() * c.reach) * dt;
            if c.slack <= 0.0 {
                c.slack = 1.0;
                let (at, turn, v) = (b.translation(), *b.rotation(), b.linvel() * 0.5);
                let (mut near, mut want) = (BTreeSet::new(), BTreeSet::new());
                let axes = [Vector::X, Vector::Y, Vector::Z].map(|a| (turn * a).abs());
                for &(mid, half) in &c.pieces {
                    let p = at + turn * mid;
                    let h = axes[0] * half.x + axes[1] * half.y + axes[2] * half.z;
                    let h = h + Vector::splat(3.0);
                    cover(p - h, p + h, &mut near);
                    cover(p.min(p + v) - h, p.max(p + v) + h, &mut want);
                }
                let (terrain, mut parts) = self.parts();
                c.todo = want.difference(&near).copied().collect();
                want.extend(&near);
                terrain.hold(&mut c.chunks, want, now);
                for &k in &near {
                    changed |= terrain.fill(&mut parts, ground, k);
                }
            }
            let (terrain, mut parts) = self.parts();
            while spare > 0 {
                let Some(k) = c.todo.pop() else { break };
                let filled = terrain.fill(&mut parts, ground, k);
                changed |= filled;
                spare -= usize::from(filled);
            }
        }
        self.crafts = crafts;
        let (terrain, mut parts) = self.parts();
        terrain.tidy(&mut parts, ground, now);
        changed
    }

    /// 把车轮压在别的载具上的力交给那辆。
    fn press(&mut self, id: CraftId) {
        let Some(c) = self.crafts.get(&id) else {
            return;
        };
        for p in &c.presses {
            let asleep = self.bodies.get(c.body).is_none_or(|b| b.is_sleeping());
            let still = |b: &rp::RigidBody| b.linvel().length() + b.angvel().length() < 0.1;
            let calm = asleep || still(&self.bodies[c.body]);
            let Some(under) = self.bodies.get_mut(p.body) else {
                continue;
            };
            if under.is_sleeping() && calm {
                continue;
            }
            let moved = !still(under);
            under.add_force_at_point(p.force, p.at, true);
            if asleep && moved {
                self.bodies[c.body].wake_up(true);
            }
        }
    }

    fn push(&mut self, id: CraftId, ground: &dyn Ground, temp_bp: Option<&rp::DefaultBroadPhase>) {
        let dt = self.dt;
        let tune = self.crafts.get(&id).map_or(self.tune, |c| {
            let com = self.bodies[c.body].center_of_mass();
            self.effective_tune([f64::from(com.x), f64::from(com.y), f64::from(com.z)])
        });
        let Some(c) = self.crafts.get_mut(&id) else {
            return;
        };
        let ctl = c.controls;
        let body = &self.bodies[c.body];
        if body.is_sleeping() {
            if ctl.idle() {
                return;
            }
            self.bodies[c.body].wake_up(true);
        }
        let body = &self.bodies[c.body];
        let mut f = Frame::new(body, water_at(c, body.center_of_mass(), ground));
        let weight = c.mass * tune.gravity;
        c.heat = c.works.heat(&f, weight, c.full_lift(&tune), &ctl);
        let mut holds = std::mem::take(&mut c.holds);
        skin::lift(&mut f, &c.solids, &mut holds, c.heat, dt, &tune);
        c.holds = holds;
        skin::drag(&mut f, &c.faces, &tune);
        c.works.apply(&mut f, &ctl, (c.mass, dt), &tune);
        if !c.wheels.is_empty() {
            let filter = rp::QueryFilter::default().exclude_rigid_body(c.body);
            let dispatch = self.narrow.query_dispatcher();
            let broad = temp_bp.unwrap_or(&self.broad);
            let query = broad.as_query_pipeline(dispatch, &self.bodies, &self.colliders, filter);
            let bodies = &self.bodies;
            let colliders = &self.colliders;
            let push = c.works.wheel_push(&tune);
            c.presses = wheel::apply(
                &mut c.wheels,
                &mut f,
                &ctl,
                (c.mass, push, dt),
                &tune,
                |ray, far| {
                    let (h, hit) = query.cast_ray_and_get_normal(&ray, far, true)?;
                    let at = ray.origin + ray.dir * hit.time_of_impact;
                    let under = colliders.get(h).and_then(|c| c.parent());
                    let body = under.and_then(|b| bodies.get(b));
                    Some(Touch {
                        far: hit.time_of_impact,
                        normal: hit.normal,
                        velocity: body.map_or(Vector::ZERO, |b| b.velocity_at_point(at)),
                        body: under.zip(body.map(|b| b.mass())),
                    })
                },
            );
        }
        let b = &mut self.bodies[c.body];
        b.reset_forces(false);
        b.reset_torques(false);
        b.add_force(f.force, false);
        b.add_torque(f.torque, false);
    }

    /// 撞碎的格子拿掉。碎掉的部分吸收一部分冲击，剩下的还给双方，看起来是撞穿而不是弹开。
    fn crash(&mut self, ground: &dyn Ground) -> Vec<Event> {
        let tune = self.effective_tune([0.0; 3]);
        let hit = damage::find(&damage::Scene {
            narrow: &self.narrow,
            colliders: &self.colliders,
            crafts: &self.crafts,
            owners: &self.owners,
            ground,
            tune: &tune,
            dt: self.dt,
            strain: &self.strain,
        });
        self.strain = hit.strain;
        let mut events: Vec<Event> = Vec::new();
        let mut hurt: Vec<CraftId> = Vec::new();
        for &(id, cell) in &hit.craft {
            let Some(c) = self.crafts.get_mut(&id) else {
                continue;
            };
            let Some(was) = c.grid.remove(cell) else {
                continue;
            };
            let b = &self.bodies[c.body];
            let at = b.translation() + *b.rotation() * skin::point(crate::grid::mid(cell));
            events.push(Event::CellBroken {
                craft: id,
                cell,
                was,
                at: at.into(),
            });
            if !hurt.contains(&id) {
                hurt.push(id);
            }
        }
        for r in &hit.refund {
            for (who, push) in [(r.to, r.push), (r.from, -r.push)] {
                if let Some(c) = who.and_then(|id| self.crafts.get(&id)) {
                    self.bodies[c.body].apply_impulse_at_point(push, r.at, true);
                }
            }
        }
        for id in hurt {
            self.settle(id, &mut events);
        }
        events.extend(hit.ground.iter().map(|&c| Event::GroundBroken(c)));
        events
    }
}
