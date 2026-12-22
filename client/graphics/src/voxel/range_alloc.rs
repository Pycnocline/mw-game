//! First-fit allocator over a linear range, with coalescing on free. Pure
//! bookkeeping: it hands out offsets and knows nothing about GPU buffers.

#[derive(Debug)]
pub struct RangeAlloc {
    size: u32,
    /// Free `(start, len)` ranges, sorted by start, never adjacent.
    free: Vec<(u32, u32)>,
}

impl RangeAlloc {
    pub fn new(size: u32) -> Self {
        Self {
            size,
            free: vec![(0, size)],
        }
    }

    /// Units in the whole range.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Units currently handed out.
    pub fn used(&self) -> u32 {
        self.size - self.free.iter().map(|r| r.1).sum::<u32>()
    }

    /// Free units at the very end.
    pub fn tail(&self) -> u32 {
        let last = self.free.last().filter(|r| r.0 + r.1 == self.size);
        last.map_or(0, |r| r.1)
    }

    /// Extends the range to `size` units; the new ones are free.
    pub fn grow(&mut self, size: u32) {
        let old = std::mem::replace(&mut self.size, size);
        self.free(old, size - old);
    }

    /// Offset of a free run of `len` units, or `None` when no run is long enough.
    pub fn alloc(&mut self, len: u32) -> Option<u32> {
        if len == 0 {
            return Some(0);
        }
        let i = self.free.iter().position(|r| r.1 >= len)?;
        let (start, have) = self.free[i];
        if have == len {
            self.free.remove(i);
        } else {
            self.free[i] = (start + len, have - len);
        }
        Some(start)
    }

    /// Returns a run to the pool, merging it with free neighbours.
    pub fn free(&mut self, start: u32, len: u32) {
        if len == 0 {
            return;
        }
        let at = self.free.partition_point(|r| r.0 < start);
        self.free.insert(at, (start, len));
        if at + 1 < self.free.len() && self.free[at].0 + self.free[at].1 == self.free[at + 1].0 {
            self.free[at].1 += self.free[at + 1].1;
            self.free.remove(at + 1);
        }
        if at > 0 && self.free[at - 1].0 + self.free[at - 1].1 == self.free[at].0 {
            self.free[at - 1].1 += self.free[at].1;
            self.free.remove(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_extends_the_tail_and_keeps_what_is_handed_out() {
        let mut a = RangeAlloc::new(10);
        assert_eq!((a.alloc(8), a.tail()), (Some(0), 2));
        a.grow(20);
        assert_eq!((a.size(), a.used(), a.tail()), (20, 8, 12));
        assert_eq!((a.alloc(12), a.tail()), (Some(8), 0));
        a.grow(24);
        a.free(0, 8);
        assert_eq!((a.tail(), a.alloc(8), a.alloc(4)), (4, Some(0), Some(20)));
    }

    #[test]
    fn allocates_in_order_and_refuses_when_full() {
        let mut a = RangeAlloc::new(10);
        assert_eq!(a.alloc(4), Some(0));
        assert_eq!(a.alloc(4), Some(4));
        assert_eq!(a.alloc(4), None);
        assert_eq!(a.alloc(2), Some(8));
        assert_eq!(a.used(), 10);
    }

    #[test]
    fn freed_neighbours_merge_back_into_one_run() {
        let mut a = RangeAlloc::new(12);
        let (x, y, z) = (
            a.alloc(4).unwrap(),
            a.alloc(4).unwrap(),
            a.alloc(4).unwrap(),
        );
        a.free(y, 4);
        assert_eq!(a.alloc(8), None, "middle hole alone is only 4 long");
        a.free(x, 4);
        a.free(z, 4);
        assert_eq!(a.used(), 0);
        assert_eq!(a.alloc(12), Some(0));
    }

    #[test]
    fn reuses_holes_first_fit() {
        let mut a = RangeAlloc::new(20);
        let ids: Vec<u32> = (0..4).map(|_| a.alloc(5).unwrap()).collect();
        a.free(ids[1], 5);
        assert_eq!(a.alloc(3), Some(ids[1]));
        assert_eq!(a.alloc(2), Some(ids[1] + 3));
    }
}
