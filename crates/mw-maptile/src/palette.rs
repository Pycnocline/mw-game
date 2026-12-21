//! A fixed 252-colour palette (6 x 7 x 6 cube). Index 0 means "no data".

/// Palette index of a cell without data.
pub const UNKNOWN: u8 = 0;

const R: u32 = 6;
const G: u32 = 7;
const B: u32 = 6;

/// Nearest palette index (1..=252) for an RGB colour.
pub fn quantize(rgb: [u8; 3]) -> u8 {
    let q = |v: u8, n: u32| (u32::from(v) * (n - 1) + 127) / 255;
    (1 + q(rgb[0], R) * G * B + q(rgb[1], G) * B + q(rgb[2], B)) as u8
}

/// Colour of a palette index, `None` for [`UNKNOWN`] and unused indices.
pub fn unquantize(index: u8) -> Option<[u8; 3]> {
    let i = u32::from(index).checked_sub(1)?;
    if i >= R * G * B {
        return None;
    }
    let up = |v: u32, n: u32| ((v * 255 + (n - 1) / 2) / (n - 1)) as u8;
    Some([up(i / (G * B), R), up(i / B % G, G), up(i % B, B)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_close_and_stable() {
        for rgb in [[0, 0, 0], [255, 255, 255], [96, 148, 64], [48, 92, 168]] {
            let q = quantize(rgb);
            assert!((1..=252).contains(&q));
            let back = unquantize(q).unwrap();
            for (a, b) in rgb.iter().zip(back) {
                assert!(i32::from(*a).abs_diff(i32::from(b)) <= 26);
            }
            assert_eq!(quantize(back), q);
        }
        assert_eq!(unquantize(UNKNOWN), None);
        assert_eq!(unquantize(253), None);
    }
}
