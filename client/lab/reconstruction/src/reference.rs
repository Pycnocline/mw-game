//! 在未做色调映射的线性亮度上，按目标像素的方形面积积分。
use half::f16;

/// 输入为紧密排列的 RGBA16Float，丢弃透明度，输出小端 RGB32Float。
pub(super) fn resolve(raw: &[u8], display: [u32; 2], grid: u32) -> Result<Vec<u8>, String> {
    let [width, height] = display.map(|n| n as usize);
    let side = grid as usize;
    let stride = width * side * 8;
    if raw.len() != stride * height * side {
        return Err("参考画面与输出画幅不匹配".into());
    }
    let mut out = Vec::with_capacity(width * height * 12);
    for rows in raw.chunks_exact(stride * side) {
        for x in 0..width {
            let mut rgb = [0.; 3];
            for row in rows.chunks_exact(stride) {
                let start = x * side * 8;
                for px in row[start..start + side * 8].chunks_exact(8) {
                    for (sum, c) in rgb.iter_mut().zip(px.chunks_exact(2)) {
                        *sum += f16::from_le_bytes([c[0], c[1]]).to_f32();
                    }
                }
            }
            for c in rgb {
                if !c.is_finite() {
                    return Err("参考亮度不是有限值".into());
                }
                out.extend_from_slice(&(c / (side * side) as f32).to_le_bytes());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_in_linear_space_across_rows_not_neighbouring_pixels() {
        let raw: Vec<_> = (0..16)
            .flat_map(|i| {
                [i as f32, 0., 2., 99.]
                    .map(f16::from_f32)
                    .into_iter()
                    .flat_map(f16::to_le_bytes)
            })
            .collect();
        let want = [2.5f32, 0., 2., 4.5, 0., 2., 10.5, 0., 2., 12.5, 0., 2.];
        assert_eq!(
            resolve(&raw, [2, 2], 2).unwrap(),
            want.into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert!(resolve(&raw[8..], [2, 2], 2).is_err());
        let pixel = resolve(&raw, [1, 1], 4).unwrap();
        assert_eq!(pixel[..4], 7.5f32.to_le_bytes());
    }
}
