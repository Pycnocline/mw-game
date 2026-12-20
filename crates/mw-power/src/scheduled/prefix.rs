//! 在制和新开工混排时，端口编号不一定递增。若整个支路的总需求都能通过
//! 该支路最窄的端口和电缆，即使所有请求复用一个端口，也只剩电源的全局优先前缀。
use super::PAGE;
use crate::{Allocation, Grid, LoadReq, LoadResult, PageExecutor, TermStatus, Wait};

#[derive(Clone, Default)]
struct Branch {
    requested: u64,
    granted: u64,
    limit: Option<u64>,
}

pub(super) fn allocate(
    grid: &Grid,
    loads: &[LoadReq],
    pool: &impl PageExecutor,
) -> Option<Allocation> {
    let q = loads.first()?.demand;
    let count = grid.spec().links.len();
    if q == 0 || count > PAGE {
        return None;
    }
    let links = grid.star_links(q)?;
    let source = grid.spec().sources[0];
    let supply = grid
        .source_available(0)
        .min(source.max_output)
        .min(source.port.capacity());
    let cutoff = (supply / q).min(loads.len() as u64) as usize;
    // 每页至多 PAGE 条支路，总临时空间与请求量成正比。
    let mut sums = vec![Some(vec![Branch::default(); count]); loads.len().div_ceil(PAGE)];
    pool.for_each(&mut sums, 1, |p, slot| {
        let start = p * PAGE;
        let Some(mut totals) = slot[0].take() else {
            return;
        };
        for (i, load) in loads[start..].iter().take(PAGE).enumerate() {
            if load.demand != q || grid.topology().load_status(load) != TermStatus::Ok {
                return;
            }
            let Some(branch) = totals.get_mut(links[load.port.node]) else {
                return;
            };
            let cap = load.port.capacity();
            branch.limit = Some(branch.limit.map_or(cap, |old| old.min(cap)));
            let Some(total) = branch.requested.checked_add(q) else {
                return;
            };
            branch.requested = total;
            if start + i < cutoff {
                branch.granted += q;
            }
        }
        slot[0] = Some(totals);
    });
    let mut used = vec![0; count];
    let mut requested = vec![0u64; count];
    let mut limits: Vec<_> = grid.spec().links.iter().map(|l| l.capacity).collect();
    for partial in sums {
        for (link, branch) in partial?.into_iter().enumerate() {
            let Some(cap) = branch.limit else { continue };
            limits[link] = limits[link].min(cap);
            requested[link] = requested[link].checked_add(branch.requested)?;
            if requested[link] > limits[link] {
                return None;
            }
            used[link] += branch.granted;
        }
    }
    Some(Allocation {
        source_out: vec![cutoff as u64 * q],
        link_used: used,
        loads: pool.generate(loads.len(), PAGE, |i| LoadResult {
            id: loads[i].id,
            granted: if i < cutoff { q } else { 0 },
            wait: if i < cutoff {
                Wait::None
            } else {
                Wait::SourceShort
            },
        }),
        ..Default::default()
    })
}
