//! 固定格式的乙模型。随客户端嵌入，只在明确选择实验算法后解码并上传。
use crate::voxel::surface_array::guarded;
use std::io::Read;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{Buffer, BufferUsages, Device};

const INCLUDED: &str = include_str!("model.txt");
const FILTER: usize = 1036;
const VALUES: usize = FILTER * 2 + 100;
const LIMIT: u64 = 20 * 1024;
const INVALID: &str = "实验超分模型版本或内容不符";

pub(super) struct Weights {
    pub filters: [Buffer; 2],
    pub gate: Buffer,
}

impl Weights {
    pub fn load(device: &Device) -> Result<Self, String> {
        let values = match std::env::var_os("MW_AI_WEIGHTS") {
            None => decode(INCLUDED)?,
            Some(path) => {
                let mut text = String::new();
                std::fs::File::open(path)
                    .and_then(|file| file.take(LIMIT + 1).read_to_string(&mut text))
                    .map_err(|e| format!("无法读取实验超分参数：{e}"))?;
                decode(&text)?
            }
        };
        let upload = |part: &[f32]| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("upscale ai weights"),
                contents: bytemuck::cast_slice(part),
                usage: BufferUsages::UNIFORM,
            })
        };
        let (still, rest) = values.split_at(FILTER);
        let (motion, gate) = rest.split_at(FILTER);
        guarded(device, || Self {
            filters: [upload(still), upload(motion)],
            gate: upload(gate),
        })
    }
}

/// 每行 16 字节小端位模式，末行是原始字节的 Adler-32。仅用于检测文件损坏。
fn decode(text: &str) -> Result<Vec<f32>, &'static str> {
    if text.len() as u64 > LIMIT || !text.is_ascii() {
        return Err(INVALID);
    }
    let mut lines = text.lines();
    if lines.next() != Some("MWAIB1") {
        return Err(INVALID);
    }
    let mut values = Vec::with_capacity(VALUES);
    let (mut a, mut b) = (1u32, 0u32);
    for _ in 0..VALUES / 4 {
        let line = lines.next().filter(|s| s.len() == 32).ok_or(INVALID)?;
        for i in (0..32).step_by(8) {
            let bytes = u32::from_str_radix(&line[i..i + 8], 16)
                .map_err(|_| INVALID)?
                .to_be_bytes();
            for byte in bytes {
                a = (a + u32::from(byte)) % 65521;
                b = (b + a) % 65521;
            }
            let value = f32::from_le_bytes(bytes);
            if !value.is_finite() || value.abs() > 64. {
                return Err(INVALID);
            }
            values.push(value);
        }
    }
    let sum = format!("{:08x}", b << 16 | a);
    if lines.next() != Some(&sum) || lines.next().is_some() || values[VALUES - 3..] != [0.; 3] {
        return Err(INVALID);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_has_expected_layout_and_is_checked() {
        let values = decode(INCLUDED).unwrap();
        assert_eq!(values.len(), 2172);
        assert_eq!(values[0].to_le_bytes(), [0xfa, 0x67, 0xfc, 0xbc]);
        assert_ne!(values[..FILTER], values[FILTER..2 * FILTER]);
        assert_eq!(INCLUDED.lines().last(), Some("3ac7935e"));
        assert!(decode(&INCLUDED.replace("MWAIB1", "MWAIB2")).is_err());
        assert!(decode(&INCLUDED.replace("fa67fcbc", "fa67fcbb")).is_err());
        assert!(decode(&INCLUDED.replace("fa67fcbc", "0000807f")).is_err());
        assert!(decode(&INCLUDED[..100]).is_err());
        assert!(decode(&format!("{INCLUDED}extra")).is_err());
    }
}
