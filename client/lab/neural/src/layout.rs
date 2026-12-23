//! 从权重里读出通道数，并把各层卷积的权重排成着色器要的顺序。

use crate::{Weights, ARCH};

/// 网络输入的通道数，补到 4 的倍数后是 36。
pub const INPUTS: usize = 33;
/// 输出头的通道数：36 个滤波系数加三种候选各 4 个子像素。
pub const HEAD: usize = 48;

/// 三层的通道数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Widths(pub [usize; 3]);

/// 一层卷积。
#[derive(Debug)]
pub struct Conv {
    /// 输入通道，4 的倍数；有两路输入时是两路之和。
    pub inputs: usize,
    /// 输出通道，4 的倍数。
    pub outputs: usize,
    /// 1 或 3。
    pub kernel: usize,
    /// 先每个输出的偏置，后权重；都按 `vec4` 对齐。
    pub data: Vec<f32>,
}

/// 读出通道数和全部卷积层，顺序见 [`NAMES`]。
pub fn load(weights: &Weights) -> Result<(Widths, Vec<Conv>), String> {
    if weights.arch != ARCH {
        return Err(format!("权重是 {} 结构，这里只认 {ARCH}", weights.arch));
    }
    let width = |name: &str| match weights.shape(name) {
        Some(&[n, ..]) if n > 0 && n % 4 == 0 && n <= 64 => Ok(n),
        _ => Err(format!("权重里 {name} 的通道数不是 4 到 64 的 4 的倍数")),
    };
    let [a, b, c] = [
        width("first.0.0.weight")?,
        width("second.0.0.weight")?,
        width("third.0.0.weight")?,
    ];
    let layers: [(usize, usize, usize); 11] = [
        (INPUTS, a, 3),
        (a, a, 3),
        (a, b, 3),
        (b, b, 3),
        (b, c, 3),
        (c, c, 3),
        (b + c, b, 1),
        (b, b, 3),
        (a + b, a, 1),
        (a, a, 3),
        (a, HEAD, 1),
    ];
    let names: Vec<(String, String)> = NAMES
        .iter()
        .map(|n| (format!("{n}.weight"), format!("{n}.bias")))
        .collect();
    let shapes: Vec<([usize; 4], [usize; 1])> = layers
        .iter()
        .map(|&(i, o, k)| ([o, i, k, k], [o]))
        .collect();
    let want: Vec<(&str, &[usize])> = names
        .iter()
        .zip(&shapes)
        .flat_map(|((w, b), (ws, bs))| [(w.as_str(), &ws[..]), (b.as_str(), &bs[..])])
        .collect();
    let flat = weights.flatten(&want)?;
    let mut at = 0;
    let mut take = |n: usize| {
        at += n;
        flat[at - n..at].to_vec()
    };
    let convs = layers
        .iter()
        .map(|&(inputs, outputs, kernel)| {
            let w = take(outputs * inputs * kernel * kernel);
            let bias = take(outputs);
            pack(inputs, outputs, kernel, &w, bias)
        })
        .collect();
    Ok((Widths([a, b, c]), convs))
}

/// 权重文件里各层的名字，与 [`load`] 的返回顺序一致。
pub const NAMES: [&str; 11] = [
    "first.0.0",
    "first.1.0",
    "second.0.0",
    "second.1.0",
    "third.0.0",
    "third.1.0",
    "merge2.0",
    "merge2.2.0",
    "merge1.0",
    "merge1.2.0",
    "head",
];

/// `(输出, 输入, 高, 宽)` 改排成 `[邻域][输入组][输出组]` 的 4×4 矩阵，列是输入。
/// 输入不足 4 的倍数时补零。
fn pack(inputs: usize, outputs: usize, kernel: usize, w: &[f32], bias: Vec<f32>) -> Conv {
    let padded = inputs.next_multiple_of(4);
    let taps = kernel * kernel;
    let mut data = bias;
    for tap in 0..taps {
        for group in 0..padded / 4 {
            for out in 0..outputs / 4 {
                for col in 0..4 {
                    for row in 0..4 {
                        let (i, o) = (group * 4 + col, out * 4 + row);
                        data.push(match i < inputs {
                            true => w[(o * inputs + i) * taps + tap],
                            false => 0.,
                        });
                    }
                }
            }
        }
    }
    Conv {
        inputs: padded,
        outputs,
        kernel,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_weights_load() {
        let weights = Weights::parse(crate::BUILTIN).unwrap();
        let (widths, convs) = load(&weights).unwrap();
        assert_eq!(widths, Widths([12, 24, 32]));
        assert_eq!(convs.len(), NAMES.len());
        assert_eq!(convs[0].inputs, 36);
        assert_eq!(convs[0].data.len(), 12 + 9 * 9 * 3 * 16);
    }

    #[test]
    fn packed_matrices_keep_every_weight_in_place() {
        // 2 个输入、4 个输出、逐点：第 o 个输出对第 i 个输入的权重记为 10o+i。
        let w: Vec<f32> = (0..4)
            .flat_map(|o| (0..2).map(move |i| (10 * o + i) as f32))
            .collect();
        let conv = pack(2, 4, 1, &w, vec![0.; 4]);
        assert_eq!(&conv.data[4..12], [0., 10., 20., 30., 1., 11., 21., 31.]);
        assert_eq!(&conv.data[12..], [0.; 8]);
    }
}
