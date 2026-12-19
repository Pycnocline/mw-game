//! 同网和多网共用的有序生产读数。每页独立读取，最后按机器编号拼接。
use mw_headless::Pages;
use mw_machine::ProductionRow;
use mw_power::PageExecutor;
use std::ops::Range;

const BASE: u64 = 16_777_619;
pub(super) const READ_PAGE: usize = 512;

/// 按机器编号依次混合四项读数，手算核验用同一顺序。
pub(super) fn mix(sum: u64, energy: u64, input: u32, output: u32, remaining: u64) -> u64 {
    [energy, u64::from(input), u64::from(output), remaining]
        .into_iter()
        .fold(sum, |acc, value| acc.wrapping_mul(BASE).wrapping_add(value))
}

// 每台机器依次追加四个值。拼接右片时先将左片乘以 BASE 的右片项数次方。
// 保留末片的实际长度，按片号归并后的值与整段顺序扫描相同。
pub(super) fn parallel_read(
    len: usize,
    page_sum: impl Fn(Range<usize>) -> u64 + Send + Sync,
) -> u64 {
    let pages = Pages.generate(len.div_ceil(READ_PAGE), 1, |page| {
        let start = page * READ_PAGE;
        let end = (start + READ_PAGE).min(len);
        (end - start, page_sum(start..end))
    });
    join(pages)
}

pub(super) fn join(pages: Vec<(usize, u64)>) -> u64 {
    pages.into_iter().fold(0u64, |sum, (rows, partial)| {
        sum.wrapping_mul(BASE.wrapping_pow(4 * rows as u32))
            .wrapping_add(partial)
    })
}

pub(super) fn rows_sum(rows: &[ProductionRow]) -> u64 {
    parallel_read(rows.len(), |ids| {
        rows[ids].iter().fold(0, |sum, row| {
            mix(
                sum,
                row.energy_used,
                row.input,
                row.output,
                row.remaining_batches,
            )
        })
    })
}
