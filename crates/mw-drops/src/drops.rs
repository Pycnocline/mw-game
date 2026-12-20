//! 掉落物集合：生成、推进、合并、拾取。

use crate::bytes::{decode, encode, DecodeError};
use crate::physics::{step, Field};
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
            gravity: 20.0,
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
        let p = self.params;
        for d in &mut self.list {
            d.age += dt;
            d.delay = (d.delay - dt).max(0.0);
            step(d, dt, field, &p);
        }
        self.list.retain(|d| d.age < p.lifetime);
        self.merge(max_stack);
        self.prune();
    }

    /// 相邻的同种掉落物合并到较老的那个里，不超过堆叠上限。
    fn merge(&mut self, max_stack: &dyn Fn(u32) -> u32) {
        let r2 = self.params.merge_radius * self.params.merge_radius;
        let mut i = 0;
        while i < self.list.len() {
            let mut j = i + 1;
            while j < self.list.len() {
                let (a, b) = (self.list[i], self.list[j]);
                let close = (0..3).map(|k| (a.pos[k] - b.pos[k]).powi(2)).sum::<f32>() <= r2;
                let room = max_stack(a.item).saturating_sub(a.count);
                if a.item == b.item && self.data_of(a.id) == self.data_of(b.id) && close && room > 0
                {
                    let moved = room.min(b.count);
                    self.list[i].count += moved;
                    // 合并后沿用更晚的拾取冷却和更小的年龄，避免刚丢出的东西被立刻吸回。
                    self.list[i].delay = a.delay.max(b.delay);
                    self.list[i].age = a.age.min(b.age);
                    if moved == b.count {
                        self.list.swap_remove(j);
                        continue;
                    }
                    self.list[j].count -= moved;
                }
                j += 1;
            }
            i += 1;
        }
    }

    /// 玩家身体中心在 `player`：近处的被吸过来，够近且冷却过了的交给 `accept(物品, 件数)`，
    /// 它返回没收下的件数。返回本次拾取的 `(物品, 件数)` 列表，供提示和统计。
    pub fn collect(
        &mut self,
        player: [f32; 3],
        dt: f32,
        accept: &mut dyn FnMut(u32, u32) -> u32,
    ) -> Vec<(u32, u32)> {
        let p = self.params;
        let mut got = Vec::new();
        self.list.retain_mut(|d| {
            if d.delay > 0.0 {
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
        encode(&self.list, self.next, &self.data)
    }

    /// 从字节还原，替换现有的掉落物，参数保持不变。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), DecodeError> {
        let (list, next, data) = decode(bytes)?;
        self.list = list;
        self.next = next;
        self.data = data;
        Ok(())
    }
}
