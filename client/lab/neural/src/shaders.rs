//! 拼出各条计算管线的着色器源码。通道数写成常量，让驱动能展开循环。

use crate::layout::{Conv, Widths};

/// 抖动映射、颜色映射等两步共用的部分。
const COMMON: &str = include_str!("shaders/common.wgsl");

/// 运动和深度的扩张。
pub fn dilate() -> String {
    include_str!("shaders/dilate.wgsl").to_string()
}

/// 网络输入。
pub fn features() -> String {
    format!("{COMMON}\n{}", include_str!("shaders/features.wgsl"))
}

/// 一层卷积。`split` 是第一路输入的通道数，其余来自缩小一层的第二路。
pub fn conv(layer: &Conv, split: usize, activate: bool) -> String {
    let (first, second) = (split / 4, (layer.inputs - split) / 4);
    let taps = layer.kernel * layer.kernel;
    let leaky = if activate { "0.1" } else { "1.0" };
    format!(
        "const IN0: u32 = {first}u;\nconst IN1: u32 = {second}u;\nconst OUT: u32 = {}u;\n\
         const TAPS: u32 = {taps}u;\nconst LEAKY: f32 = {leaky};\n{}",
        layer.outputs / 4,
        include_str!("shaders/conv.wgsl")
    )
}

/// 缩小一层。
pub fn pool(channels: usize) -> String {
    format!(
        "const GROUPS: u32 = {}u;\n{}",
        channels / 4,
        include_str!("shaders/pool.wgsl")
    )
}

/// 输出头和合成。
pub fn compose(widths: Widths) -> String {
    format!(
        "const LAST: u32 = {}u;\n{COMMON}\n{}",
        widths.0[0] / 4,
        include_str!("shaders/compose.wgsl")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout, Weights};

    #[test]
    fn every_shader_validates() {
        let weights = Weights::parse(crate::BUILTIN).unwrap();
        for widths in [Widths([12, 24, 32]), Widths([8, 16, 24])] {
            let [a, b, c] = widths.0;
            let mut sources = vec![dilate(), features(), pool(a), pool(b), compose(widths)];
            let (_, convs) = layout::load(&weights).unwrap();
            sources.extend(convs.iter().map(|l| conv(l, l.inputs, true)));
            let merged = Conv {
                inputs: b + c,
                outputs: b,
                kernel: 1,
                data: Vec::new(),
            };
            sources.push(conv(&merged, b, true));
            for (i, source) in sources.iter().enumerate() {
                if let Err(e) = mw_graphics::shader_check::validate(source) {
                    panic!("第 {i} 段着色器：{e}");
                }
            }
        }
    }
}
