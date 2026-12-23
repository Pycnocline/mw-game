//! 掉落物集合：生成、推进、合并、拾取。

use crate::bytes::{decode, encode, DecodeError};
use crate::env::DropEnv;
use crate::loc::DropLocation;
use crate::physics::{step_with_env, Field};
use mw_coord::Coord;
use mw_physics::DEFAULT_BASE_GRAVITY;
use std::collections::BTreeMap;

/// 一个掉落物：一堆同种物品。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDrop {
    /// 本存档内唯一的编号，渲染可用来区分上下浮动的相位。
    pub id: u64,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    /// 物品编号，含义由物品表定义。
    pub item: u32,
    pub count: u32,
    /// 已存在的秒数，满 [`Params::lifetime`] 消失。
    pub age: f32,
    /// 还要多少秒才能被拾取。
    pub delay: f32,
}

/// 可调参数，默认值就是游戏里的手感。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub gravity: f32,
    pub terminal: f32,
    /// 水里上浮的速度。
    pub float_speed: f32,
    pub ground_friction: f32,
    /// 存在多久后消失（秒）。
    pub lifetime: f32,
    /// 玩家身体中心到这个距离内开始被吸过去。
    pub attract_radius: f32,
    pub attract_speed: f32,
    /// 玩家身体中心到这个距离内被拾取。
    pub pickup_radius: f32,
    /// 两个同类掉落物近到这个距离会合并。
    pub merge_radius: f32,
    /// 场上最多的掉落物个数，超过时最老的先消失。
    pub cap: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            gravity: DEFAULT_BASE_GRAVITY as f32,
            terminal: 30.0,
            float_speed: 0.8,
            ground_friction: 8.0,
            lifetime: 300.0,
            attract_radius: 1.8,
            attract_speed: 9.0,
            pickup_radius: 0.5,
            merge_radius: 0.75,
            cap: 512,
        }
    }
}

/// 世界里所有的掉落物。
#[derive(Clone, Debug, Default)]
pub struct Drops {
    pub(crate) list: Vec<ItemDrop>,
    pub(crate) next: u64,
    /// 掉落物编号到不透明数据号。无数据的掉落物不在表里，数据号 0 等同没有。
    pub(crate) data: BTreeMap<u64, u32>,
    /// 掉落物编号到所属维度、附着空间与参考系。普通世界默认位置不在表里，保持 v1/v2 字节兼容。
    pub(crate) locs: BTreeMap<u64, DropLocation>,
    pub params: Params,
}

impl Drops {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ItemDrop> {
        self.list.iter()
    }

    /// 在 `pos` 生成一个掉落物，带初速 `vel`，`delay` 秒内不能被拾取。返回它的编号。
    /// `count` 为零时什么也不生成，返回 `None`。不带附加数据。
    pub fn spawn(
        &mut self,
        pos: [f32; 3],
        vel: [f32; 3],
        item: u32,
        count: u32,
        delay: f32,
    ) -> Option<u64> {
        self.spawn_with(pos, vel, item, 0, count, delay)
    }

    /// 在方块中心附近落下一堆物品：按 `max_stack` 拆成几个掉落物，各带一点随机方向的小初速。
    /// 方向由 `id` 决定，同样的调用得到同样的结果，方便回放与测试。
    pub fn scatter(&mut self, pos: [f32; 3], item: u32, count: u32, max_stack: u32, delay: f32) {
        self.scatter_with(pos, item, 0, count, max_stack, delay);
    }

    /// 同 [`Drops::scatter`]，每堆带同一个数据号。
    pub fn scatter_with(
        &mut self,
        pos: [f32; 3],
        item: u32,
        data: u32,
        count: u32,
        max_stack: u32,
        delay: f32,
    ) {
        let max = max_stack.max(1);
        let mut left = count;
        while left > 0 {
            let n = left.min(max);
            left -= n;
            let id = self.next;
            let a = (id as f32) * 2.399_963;
            let v = [a.cos() * 1.2, 3.0, a.sin() * 1.2];
            self.spawn_with(pos, v, item, data, n, delay);
        }
    }

    /// 推进 `dt` 秒：运动、变老、合并、清掉过期的。`max_stack` 给出每种物品一堆最多多少。
    pub fn tick(&mut self, dt: f32, field: &dyn Field, max_stack: &dyn Fn(u32) -> u32) {
        let env = DropEnv::overworld(self.params.gravity, self.params.terminal);
        self.tick_with_env(dt, &env, field, max_stack);
    }

    /// 以显式物理环境推进全部掉落物 `dt` 秒。
    pub fn tick_with_env(
        &mut self,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
    ) {
        let p = self.params;
        for d in &mut self.list {
            d.age += dt;
            d.delay = (d.delay - dt).max(0.0);
            step_with_env(d, dt, field, env, p.float_speed);
        }
        self.list.retain(|d| d.age < p.lifetime);
        self.merge(max_stack);
        self.prune();
    }

    /// 仅推进指定空间/参考系内的掉落物（使用该空间的地形与参考系环境），不触碰其他空间。
    pub fn tick_in(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
    ) {
        self.tick_in_chunks(loc, dt, env, field, max_stack, &|_| true);
    }

    /// 仅推进指定空间且所在区块满足 `active` 的掉落物；范围外保持可见、不老化、不积分也不合并。
    pub fn tick_in_chunks(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
        active: &dyn Fn([Coord; 3]) -> bool,
    ) {
        let p = self.params;
        let locs = &self.locs;
        let is_target = |d: &ItemDrop| {
            let in_space = match locs.get(&d.id) {
                Some(l) => l.same_space(loc),
                None => loc.is_overworld(),
            };
            in_space && active(d.pos.map(|v| (v.floor() as Coord).div_euclid(16)))
        };
        for d in &mut self.list {
            if is_target(d) {
                d.age += dt;
                d.delay = (d.delay - dt).max(0.0);
                step_with_env(d, dt, field, env, p.float_speed);
            }
        }
        self.list.retain(|d| !is_target(d) || d.age < p.lifetime);
        self.merge_if(max_stack, Some(loc), active);
        self.prune();
    }

    /// 玩家身体中心在普通世界 `player`：仅吸附与拾取普通世界掉落物。
    pub fn collect(
        &mut self,
        player: [f32; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        self.collect_in(&DropLocation::overworld(), player, dt, accept)
    }

    /// 玩家身体中心在 `loc` 空间的 `player`：只吸附与拾取同一维度、空间与参考系内的掉落物。
    pub fn collect_in(
        &mut self,
        loc: &DropLocation,
        player: [f32; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let p = self.params;
        let locs = &self.locs;
        let mut got = Vec::new();
        self.list.retain_mut(|d| {
            let matches = match locs.get(&d.id) {
                Some(l) => l.same_space(loc),
                None => loc.is_overworld(),
            };
            if !matches || d.delay > 0.0 {
                return true;
            }
            let to = [
                player[0] - d.pos[0],
                player[1] - d.pos[1],
                player[2] - d.pos[2],
            ];
            let dist = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            if dist > p.attract_radius {
                return true;
            }
            if dist <= p.pickup_radius {
                let left = accept(d.item, d.count);
                if left < d.count {
                    got.push((d.item, d.count - left));
                }
                d.count = left;
                return left > 0;
            }
            // 背包放不下时不吸，免得一堆东西粘在身上抖。
            let pull = (p.attract_speed * dt / dist).min(1.0);
            for (k, t) in to.iter().enumerate() {
                d.pos[k] += t * pull;
                d.vel[k] = 0.0;
            }
            true
        });
        self.prune();
        got
    }

    /// 存成字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        encode(&self.list, self.next, &self.data, &self.locs)
    }

    /// 从字节还原，替换现有的掉落物，参数保持不变。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), DecodeError> {
        let (list, next, data, locs) = decode(bytes)?;
        self.list = list;
        self.next = next;
        self.data = data;
        self.locs = locs;
        Ok(())
    }
}
