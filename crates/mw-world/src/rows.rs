//! 区块按 x 方向每 16 格一行切成 256 行，相同的行只留一份。
//!
//! 方块编号与光照共用这一步：调用方给出每行的位内容，得到“行表 + 不重复的行”。

/// 一个区块的行数，行号为 `y * 16 + z`，与 [`crate::LocalPos::index`] 的高位一致。
pub(crate) const ROWS: usize = 256;
/// 每行格数。
pub(crate) const ROW: usize = 16;

/// 各行对应的不重复行下标。不重复的行至多 256 种，一字节够用。
pub(crate) type RowIndex = [u8; ROWS];

/// 探测表大小，2 的幂，装填率不超过一半。
const SLOTS: usize = 2 * ROWS;

/// 去重。不重复的行按首次出现的顺序排列，所以同样的内容总得到同样的结果。
pub(crate) fn dedupe(row: impl Fn(usize) -> u128) -> (RowIndex, Vec<u128>) {
    let mut index = [0u8; ROWS];
    let mut unique: Vec<u128> = Vec::new();
    // 开放寻址表，存“下标 + 1”，0 为空位。
    let mut table = [0u16; SLOTS];
    for (r, slot) in index.iter_mut().enumerate() {
        let key = row(r);
        let folded = (key as u64) ^ ((key >> 64) as u64).rotate_left(29);
        let mut at = (folded.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 55) as usize;
        *slot = loop {
            match table[at] {
                0 => {
                    unique.push(key);
                    table[at] = unique.len() as u16;
                    break (unique.len() - 1) as u8;
                }
                n if unique[n as usize - 1] == key => break (n - 1) as u8,
                _ => at = (at + 1) % SLOTS,
            }
        };
    }
    (index, unique)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_reads_back_and_order_is_first_seen() {
        for kinds in [1u128, 2, 7, 256] {
            let row = |r: usize| ((r as u128 % kinds) << 100) | 5;
            let (index, unique) = dedupe(row);
            assert_eq!(unique.len(), kinds as usize);
            for r in 0..ROWS {
                assert_eq!(unique[index[r] as usize], row(r));
            }
            assert_eq!(unique[0], row(0));
        }
    }
}
