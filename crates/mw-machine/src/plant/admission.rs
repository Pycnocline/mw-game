//! 新装的一整批同相机器可在注册时顺序收集请求。
//! 仅缓存请求和共同边界，实际配电仍在推进时按当时的拓扑完成。
use super::parallel::Window;
use super::{Machine, ProductionRow};
use mw_power::LoadReq;

pub(super) struct Admission {
    pub(super) extra_stock: bool,
    pub(super) rows: Vec<ProductionRow>,
    pub(super) loads: Vec<LoadReq>,
    pub(super) window: Window,
}

impl Admission {
    pub(super) fn append(previous: Option<Self>, m: &Machine, id: usize) -> Option<Self> {
        if id != 0 && previous.is_none() {
            return None;
        }
        let req = m.request_window(id)??;
        if req.running {
            return None;
        }
        let safe = (u64::MAX - m.energy_used) / req.load.demand;
        let mut batch = previous.unwrap_or_else(|| Self {
            extra_stock: false,
            rows: Vec::new(),
            loads: Vec::new(),
            window: Window {
                common: Some(req.cycle),
                first: req.first_ms,
                left: req.boundary_ms,
                safe,
                limit: 0,
            },
        });
        // 任意获电前缀必须有相同的安全边界，否则走逐页归约。
        let w = &batch.window;
        if w.common != Some(req.cycle) || w.left != req.boundary_ms || w.safe != safe {
            return None;
        }
        batch
            .rows
            .push(ProductionRow::read(id, m, req.cycle.items()));
        batch.extra_stock |= ProductionRow::has_other_stock(m, req.cycle.items());
        batch.loads.push(req.load);
        Some(batch)
    }
}
