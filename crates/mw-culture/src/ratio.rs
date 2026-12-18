#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    pub num: u128,
    pub den: u128,
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
// The public method names are part of the shared interface. Both also
// implement the corresponding operator below.
#[allow(clippy::should_implement_trait)]
impl Ratio {
    pub fn new(n: u128, d: u128) -> Self {
        assert_ne!(d, 0, "zero ratio denominator");
        let g = gcd(n, d);
        Self {
            num: n / g,
            den: d / g,
        }
    }
    pub fn mul(self, o: Self) -> Self {
        self * o
    }
    pub fn add(self, o: Self) -> Self {
        self + o
    }
    pub fn tries(self) -> Option<u64> {
        if self.num == 0 {
            return None;
        }
        Some(self.den.div_ceil(self.num).min(u128::from(u64::MAX)) as u64)
    }
    pub fn basis_points(self) -> u16 {
        // q/10000 <= n/d iff ceil(q*d/10000) <= n. Split d before
        // multiplying so even a denominator near u128::MAX remains exact.
        let mut lo: u128 = 0;
        let mut hi: u128 = 10_000;
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let threshold =
                (self.den / 10_000) * mid + ((self.den % 10_000) * mid).div_ceil(10_000);
            if threshold <= self.num {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        lo as u16
    }
}

impl std::ops::Mul for Ratio {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let a = gcd(self.num, o.den);
        let b = gcd(o.num, self.den);
        let n = (self.num / a)
            .checked_mul(o.num / b)
            .expect("ratio numerator exceeds u128");
        let d = (self.den / b)
            .checked_mul(o.den / a)
            .expect("ratio denominator exceeds u128");
        Self::new(n, d)
    }
}

impl std::ops::Add for Ratio {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let g = gcd(self.den, o.den);
        let a = self.den / g;
        let b = o.den / g;
        let n = self
            .num
            .checked_mul(b)
            .and_then(|x| x.checked_add(o.num.checked_mul(a)?))
            .expect("ratio numerator exceeds u128");
        let c = gcd(n, g);
        let d = a
            .checked_mul(o.den / c)
            .expect("ratio denominator exceeds u128");
        Self::new(n / c, d)
    }
}
