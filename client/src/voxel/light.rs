//! Ambient occlusion and smooth-light helpers shared by meshers.

/// Occlusion level of one quad corner from the three neighbours that touch it.
/// Two blocked sides hide the corner completely, even if the diagonal is open.
pub fn corner_ao(side1: bool, side2: bool, diagonal: bool) -> u8 {
    if side1 && side2 {
        3
    } else {
        side1 as u8 + side2 as u8 + diagonal as u8
    }
}

/// Brightness multiplier for an occlusion level.
pub fn ao_factor(level: u8) -> f32 {
    [1.0, 0.8, 0.62, 0.45][level.min(3) as usize]
}

/// Averages light levels (0..=15) of the open cells around a corner and scales
/// to 0..=255. `None` marks a blocked cell, which does not contribute.
pub fn smooth_light(samples: [Option<u8>; 4]) -> u8 {
    let (sum, n) = samples
        .iter()
        .flatten()
        .fold((0u32, 0u32), |(s, n), &l| (s + l.min(15) as u32, n + 1));
    if n == 0 {
        return 0;
    }
    ((sum * 255 + n * 15 / 2) / (n * 15)) as u8
}

/// True when the quad diagonal 1-3 gives smoother shading than 0-2, so the
/// mesher should rotate the quad to avoid the anisotropy artefact.
pub fn flip_diagonal(ao: [u8; 4]) -> bool {
    ao[0] + ao[2] > ao[1] + ao[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ao_levels() {
        assert_eq!(corner_ao(false, false, false), 0);
        assert_eq!(corner_ao(true, false, false), 1);
        assert_eq!(corner_ao(true, false, true), 2);
        assert_eq!(corner_ao(true, true, false), 3);
        assert_eq!(corner_ao(true, true, true), 3);
        assert!(ao_factor(0) > ao_factor(1) && ao_factor(2) > ao_factor(3));
    }

    #[test]
    fn light_ignores_blocked_cells() {
        assert_eq!(smooth_light([Some(15); 4]), 255);
        assert_eq!(smooth_light([Some(15), None, None, None]), 255);
        assert_eq!(smooth_light([Some(0), Some(15), None, None]), 128);
        assert_eq!(smooth_light([None; 4]), 0);
    }

    #[test]
    fn diagonal_flips_toward_the_darker_pair() {
        assert!(flip_diagonal([3, 0, 3, 0]));
        assert!(!flip_diagonal([0, 3, 0, 3]));
    }
}
