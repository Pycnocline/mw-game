//! 画面比较用的几个数：信噪比、细节量、闪烁和拖影。图都是 RGB 字节，按行排列。
use std::path::Path;

/// 一幅画面，`rgb` 每像素三个数，0 到 255。
pub struct Image {
    pub rgb: Vec<f32>,
    pub size: [usize; 2],
}

pub fn load(path: &Path) -> Image {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let channels = data.len() / (info.width * info.height) as usize;
    let rgb = data
        .chunks(channels)
        .flat_map(|p| [p[0], p[1], p[2]].map(f32::from));
    Image {
        rgb: rgb.collect(),
        size: [info.width as usize, info.height as usize],
    }
}

impl Image {
    /// 每 `k`×`k` 块合成一个像素。先换算成屏幕发出的光再平均，与眼睛远看时一致；
    /// 直接平均编码值会把细的亮线压暗。
    pub fn shrink(&self, k: usize) -> Self {
        let [w, h] = self.size;
        let (sw, sh) = (w / k, h / k);
        let light: Vec<f32> = (0..256).map(|v| (v as f32 / 255.).powf(2.2)).collect();
        let mut rgb = vec![0f32; sw * sh * 3];
        for y in 0..sh * k {
            for x in 0..sw * k {
                for c in 0..3 {
                    rgb[(y / k * sw + x / k) * 3 + c] +=
                        light[self.rgb[(y * w + x) * 3 + c] as usize];
                }
            }
        }
        for v in &mut rgb {
            *v = (*v / (k * k) as f32).powf(1. / 2.2) * 255.;
        }
        Self {
            rgb,
            size: [sw, sh],
        }
    }

    pub fn luma(&self) -> Vec<f32> {
        let weigh = |p: &[f32]| p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722;
        self.rgb.chunks(3).map(weigh).collect()
    }
}

/// 与参考图的信噪比，分贝，越高越接近。
pub fn psnr(want: &Image, got: &Image) -> f32 {
    let pairs = want.rgb.iter().zip(&got.rgb);
    let sum: f64 = pairs.map(|(a, b)| f64::from(a - b).powi(2)).sum();
    (10. * (255f64.powi(2) / (sum / want.rgb.len() as f64)).log10()) as f32
}

/// 相邻像素的起伏是参考图的几倍：小于 1 是糊，大于 1 是锯齿或过度锐化。
pub fn detail(want: &Image, got: &Image) -> f32 {
    let busy = |i: &Image| {
        let (l, [w, h]) = (i.luma(), i.size);
        let mut sum = 0f64;
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let at = y * w + x;
                let around = (l[at - 1] + l[at + 1] + l[at - w] + l[at + w]) / 4.;
                sum += f64::from((l[at] - around).abs());
            }
        }
        sum
    };
    (busy(got) / busy(want)) as f32
}

/// 静止画面里各像素亮度随时间的标准差：平均值，以及最闪的百分之一从多少起。
pub fn flicker(frames: &[Vec<f32>]) -> [f32; 2] {
    let n = frames.len() as f32;
    let mut each: Vec<f32> = (0..frames[0].len())
        .map(|i| {
            let mean = frames.iter().map(|f| f[i]).sum::<f32>() / n;
            (frames.iter().map(|f| (f[i] - mean).powi(2)).sum::<f32>() / n).sqrt()
        })
        .collect();
    let mean = each.iter().sum::<f32>() / each.len() as f32;
    let at = each.len() * 99 / 100;
    let (_, top, _) = each.select_nth_unstable_by(at, f32::total_cmp);
    [mean, *top]
}

/// 物体刚离开的地方与参考图平均差多少级亮度。`passed` 是之前几帧、`now` 是这一帧，
/// 都不带历史；两者差得多的像素才算。
pub fn ghost(want: &Image, got: &Image, passed: &[Image], now: &Image) -> f32 {
    let (want, got, now) = (want.luma(), got.luma(), now.luma());
    let passed: Vec<_> = passed.iter().map(Image::luma).collect();
    let (mut sum, mut count) = (0f32, 0u32);
    for i in 0..now.len() {
        if passed.iter().any(|p| (p[i] - now[i]).abs() > 12.) {
            sum += (want[i] - got[i]).abs();
            count += 1;
        }
    }
    sum / count.max(1) as f32
}

/// 移动时抖不抖：相邻两帧之间，亮度变化与参考图的变化差多少（均方根）。两组画面按同样的顺序排。
/// 单帧信噪比看不出锯齿爬动，这个数能。
pub fn crawl(want: &[Vec<f32>], got: &[Vec<f32>]) -> f32 {
    let (mut sum, mut count) = (0f64, 0usize);
    for (w, g) in want.windows(2).zip(got.windows(2)) {
        for i in 0..w[0].len() {
            let off = (g[1][i] - g[0][i]) - (w[1][i] - w[0][i]);
            sum += f64::from(off).powi(2);
            count += 1;
        }
    }
    (sum / count.max(1) as f64).sqrt() as f32
}
