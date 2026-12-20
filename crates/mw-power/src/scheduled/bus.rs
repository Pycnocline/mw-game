//! Common bus with strictly increasing port sequences and equal requests.
//! The source prefix fixes all grants, independent of page completion order.

use super::PAGE;
use crate::{Allocation, Grid, LoadReq, LoadResult, PageExecutor, TermStatus, Wait};

pub(super) fn allocate(
    grid: &Grid,
    loads: &[LoadReq],
    pool: &impl PageExecutor,
) -> Option<Allocation> {
    let spec = grid.spec();
    let q = loads.first()?.demand;
    if q == 0 || !spec.stores.is_empty() {
        return None;
    }
    let mut order: Vec<usize> = (0..spec.sources.len())
        .filter(|&i| grid.topology().source_status[i] == TermStatus::Ok)
        .collect();
    order.sort_by_key(|&i| spec.sources[i].priority);
    let mut need = q.checked_mul(loads.len() as u64)?;
    let mut source_out = vec![0; spec.sources.len()];
    for &i in &order {
        let s = spec.sources[i];
        let taken = grid
            .source_available(i)
            .min(s.max_output)
            .min(s.port.capacity())
            .min(need);
        need -= taken;
        source_out[i] = taken;
        if need == 0 {
            break;
        }
    }
    // An incomplete batch must be rolled back to its exact source prefix.
    let mut rollback = (q - need % q) % q;
    need += rollback;
    for &i in order.iter().rev() {
        if rollback == 0 {
            break;
        }
        let unused = rollback.min(source_out[i]);
        source_out[i] -= unused;
        rollback -= unused;
    }
    let cutoff = loads.len() - (need / q) as usize;
    let mut results = vec![
        LoadResult {
            id: 0,
            granted: 0,
            wait: Wait::None
        };
        loads.len()
    ];
    pool.for_each(&mut results, PAGE, |base, page| {
        for (offset, out) in page.iter_mut().enumerate() {
            let id = base + offset;
            let req = &loads[id];
            if req.demand != q
                || req.port.capacity() < q
                || (id > 0 && loads[id - 1].port.seq >= req.port.seq)
                || grid.topology().load_status(req) != TermStatus::Ok
            {
                out.wait = Wait::PortLimit;
                return;
            }
            out.id = req.id;
            if id < cutoff {
                out.granted = q;
            } else {
                out.wait = Wait::SourceShort;
            }
        }
    });
    if results.iter().any(|r| r.wait == Wait::PortLimit) {
        return None;
    }
    Some(Allocation {
        loads: results,
        source_out,
        ..Default::default()
    })
}
