//! 定时跨区交接。每条线路复用物流段的容量、背压和在途规则。
//! 每个服务点先推进工场，再按登记顺序到货和发货。空闲区间不访问端口。
use super::{resident::WIDTH, write_lock, Machine, Plant};
use mw_logistics::{
    belt::{Line, Segment},
    store::{Chest, ItemStore},
    Stack,
};

struct Lane {
    from: usize,
    to: usize,
    item: u32,
    line: Line,
}

/// 单个工场的定时货运组。线路和在途货物由调用方持有，与工场一起推进。
/// 只用于普通计数物品。端点是稳定的机器编号，拆机不会把货转给新机器。
pub struct RegionalFreight {
    routes: Vec<Lane>,
    segment: Segment,
    next: Option<u64>,
    delivered: u64,
}

impl RegionalFreight {
    /// 从当前游戏时刻起每隔 service_ms 毫秒交接一次，每段至多携带 packet 件。
    pub fn new(plant: &Plant, service_ms: u32, packet: u32) -> Result<Self, &'static str> {
        if service_ms == 0 || packet == 0 {
            return Err("货运周期和载量必须大于零");
        }
        Ok(Self {
            routes: Vec::new(),
            segment: Segment { service_ms, packet },
            next: plant.now.checked_add(u64::from(service_ms)),
            delivered: 0,
        })
    }

    /// 增加一条由多个等速段组成的定向线路。返回用于拆线的稳定编号。
    pub fn connect(
        &mut self,
        from: usize,
        to: usize,
        item: u32,
        segments: u16,
    ) -> Result<usize, &'static str> {
        if segments == 0
            || self
                .segment
                .packet
                .checked_mul(u32::from(segments))
                .is_none()
        {
            return Err("无效的货运段数或总载量");
        }
        let id = self.routes.len();
        self.routes.push(Lane {
            from,
            to,
            item,
            line: Line::new(vec![self.segment; usize::from(segments)]),
        });
        Ok(id)
    }

    /// 关闭线路，退还仍在途或因背压滞留的货物。重复关闭不会重复退货。
    pub fn disconnect(&mut self, id: usize) -> Option<Vec<Stack>> {
        let lane = self.routes.get_mut(id)?;
        lane.from = usize::MAX;
        Some(lane.line.drain())
    }

    /// 下一次交接的绝对游戏时刻。时钟范围耗尽时返回空。
    pub fn next_ms(&self) -> Option<u64> {
        self.next
    }

    /// 当前在途数量，含等待接收的货物。
    pub fn in_transit(&self) -> u64 {
        self.routes
            .iter()
            .map(|l| u64::from(l.line.in_transit()))
            .sum()
    }

    /// 累计送达数量，计数达到上限后饱和。
    pub fn delivered(&self) -> u64 {
        self.delivered
    }

    /// 工场恰好推进至下一服务点后调用一次。拒绝漏结算或重复结算。
    pub fn exchange(&mut self, plant: &mut Plant) -> Result<(), &'static str> {
        if self.next != Some(plant.now) {
            return Err("工场未在货运交接时刻");
        }
        let dt = u64::from(self.segment.service_ms);
        let mut empty = Chest::new(0, 1);
        let mut closed = Chest::new(0, 1);
        for lane in &mut self.routes {
            if lane.from == usize::MAX {
                continue;
            }
            let mut target = Target(plant, lane.to, &mut self.delivered);
            // 目的端在本服务点才有的空位不能倒算到上一服务点。
            lane.line.advance(dt, &mut empty, &mut closed);
            lane.line.advance(0, &mut empty, &mut target);
            if lane.line.entry_free() {
                let count = plant.move_stock(lane.from, lane.item, self.segment.packet, false);
                if count > 0 {
                    lane.line
                        .try_insert(Stack {
                            item: lane.item,
                            count,
                        })
                        .expect("已核对入口容量");
                }
            }
        }
        self.next = plant.now.checked_add(dt);
        Ok(())
    }
}

struct Target<'a>(&'a mut Plant, usize, &'a mut u64);

impl ItemStore for Target<'_> {
    fn give(&mut self, s: Stack) -> u32 {
        let n = self.0.move_stock(self.1, s.item, s.count, true);
        *self.2 = self.2.saturating_add(u64::from(n));
        n
    }

    fn take(&mut self, _: u32, _: &dyn Fn(u32) -> bool) -> Option<Stack> {
        None
    }
}

impl Plant {
    fn move_stock(&mut self, id: usize, item: u32, n: u32, receive: bool) -> u32 {
        let change = |m: &mut Machine| {
            if receive {
                m.input.insert(item, n)
            } else {
                m.output.extract(item, n)
            }
        };
        if self.resident.is_none() || self.parallel.exposed() {
            if !self.machines.contains_key(&id) {
                return 0;
            }
            return change(&mut self.machine_mut(id));
        }
        let Some(cell) = self.parallel.cells.get(id) else {
            return 0;
        };
        // 线路只碰当前端口。单行发布以已入账能耗去重，随后再读取整块也不会多开工。
        let mut m = write_lock(cell);
        let r = self.resident.as_ref().unwrap();
        r.pages[id / WIDTH].publish(id % WIDTH, r.elapsed, &mut m);
        let actual = change(&mut m);
        if actual != 0 {
            // 绕过了端口，副本要在离开连续窗口时补一次。
            self.ports.mark_stale();
            if let Some(r) = &mut self.resident {
                std::sync::Arc::make_mut(&mut r.controls);
                r.pages[id / WIDTH].transferred(id % WIDTH, item, actual, receive);
            }
        }
        actual
    }
}
