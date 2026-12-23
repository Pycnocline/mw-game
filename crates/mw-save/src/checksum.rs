//! 存档校验和：保留旧格式 32 位逐字节 FNV-1a，并新增零外部依赖、跨平台确定性的
//! 64 位分块快速校验和。
//!
//! 新格式（区域 v2、状态 v2、清单 v4）统一使用 [`ChecksumAlgo::Fast64`]；旧格式继续通过
//! [`ChecksumAlgo::Fnv1a32`] 双读校验，保证既有存档无需转换即可读取。

/// 校验和算法标识。数值会写入文件头或清单，只增不改。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ChecksumAlgo {
    /// 旧格式：32 位逐字节 FNV-1a。
    Fnv1a32 = 1,
    /// 新格式：64 位 4 通道分块快速校验和（纯 Rust、零外部依赖、跨平台确定）。
    Fast64 = 2,
}

impl ChecksumAlgo {
    /// 写入二进制头部的算法编号。
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// 从二进制头部编号解析算法。未知编号返回 `None`。
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(Self::Fnv1a32),
            2 => Some(Self::Fast64),
            _ => None,
        }
    }

    /// 清单文本中的算法名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fnv1a32 => "fnv1a32",
            Self::Fast64 => "fast64",
        }
    }

    /// 从清单文本名解析算法。
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "fnv1a32" => Some(Self::Fnv1a32),
            "fast64" => Some(Self::Fast64),
            _ => None,
        }
    }

    /// 用本算法计算校验值；32 位算法零扩展到 `u64`。
    pub fn compute(self, bytes: &[u8]) -> u64 {
        match self {
            Self::Fnv1a32 => u64::from(fnv1a_32(bytes)),
            Self::Fast64 => fast_checksum64(bytes),
        }
    }

    /// 格式化为定长小写十六进制（FNV-1a 为 8 位，Fast64 为 16 位）。
    pub fn format_hex(self, sum: u64) -> String {
        match self {
            Self::Fnv1a32 => format!("{sum:08x}"),
            Self::Fast64 => format!("{sum:016x}"),
        }
    }

    /// 解析定长小写十六进制校验值：8 位视为 FNV-1a-32，16 位视为 Fast64。
    pub fn parse_hex(s: &str) -> Option<(Self, u64)> {
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        match s.len() {
            8 => u32::from_str_radix(s, 16)
                .ok()
                .map(|v| (Self::Fnv1a32, u64::from(v))),
            16 => u64::from_str_radix(s, 16).ok().map(|v| (Self::Fast64, v)),
            _ => None,
        }
    }
}

/// 旧格式 32 位逐字节 FNV-1a 校验和。
pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

const M1: u64 = 0x9e37_79b1_85eb_ca87;
const M2: u64 = 0xc2b2_ae3d_27d4_eb4f;
const M3: u64 = 0x1656_67b1_9e37_79f9;
const M4: u64 = 0x85eb_ca77_c2b2_ae63;
const M5: u64 = 0x27d4_eb2f_1656_67c5;
const SEED: u64 = 0x517c_c1b7_2722_0a95;

#[inline(always)]
fn read_u64_le(chunk: &[u8]) -> u64 {
    u64::from_le_bytes([
        chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
    ])
}

#[inline(always)]
fn read_u32_le(chunk: &[u8]) -> u32 {
    u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
}

#[inline(always)]
fn round_lane(acc: u64, lane: u64) -> u64 {
    acc.wrapping_add(lane.wrapping_mul(M2))
        .rotate_left(31)
        .wrapping_mul(M1)
}

#[inline(always)]
fn avalanche(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(M2);
    h ^= h >> 29;
    h = h.wrapping_mul(M3);
    h ^= h >> 32;
    h
}

/// 64 位 4 通道分块快速校验和。
///
/// 每轮以小端序处理 32 字节（4 个独立通道），无 `unsafe`、无外部依赖，
/// 在大小端与 32/64 位平台上输出完全一致。
pub fn fast_checksum64(bytes: &[u8]) -> u64 {
    let len = bytes.len() as u64;
    let mut h: u64;
    let mut rest = bytes;

    if bytes.len() >= 32 {
        let mut v1 = SEED.wrapping_add(M1).wrapping_add(M2);
        let mut v2 = SEED.wrapping_add(M2);
        let mut v3 = SEED;
        let mut v4 = SEED.wrapping_sub(M1);
        let mut blocks = bytes.chunks_exact(32);
        for b in blocks.by_ref() {
            v1 = round_lane(v1, read_u64_le(&b[0..8]));
            v2 = round_lane(v2, read_u64_le(&b[8..16]));
            v3 = round_lane(v3, read_u64_le(&b[16..24]));
            v4 = round_lane(v4, read_u64_le(&b[24..32]));
        }
        h = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        h = (h ^ round_lane(0, v1)).wrapping_mul(M1).wrapping_add(M4);
        h = (h ^ round_lane(0, v2)).wrapping_mul(M1).wrapping_add(M4);
        h = (h ^ round_lane(0, v3)).wrapping_mul(M1).wrapping_add(M4);
        h = (h ^ round_lane(0, v4)).wrapping_mul(M1).wrapping_add(M4);
        rest = blocks.remainder();
    } else {
        h = SEED.wrapping_add(M5);
    }

    h = h.wrapping_add(len);
    let mut words = rest.chunks_exact(8);
    for w in words.by_ref() {
        h ^= round_lane(0, read_u64_le(w));
        h = h.rotate_left(27).wrapping_mul(M1).wrapping_add(M4);
    }
    rest = words.remainder();
    if let Some((w, tail)) = rest.split_at_checked(4) {
        h ^= u64::from(read_u32_le(w)).wrapping_mul(M1);
        h = h.rotate_left(23).wrapping_mul(M2).wrapping_add(M3);
        rest = tail;
    }
    for &b in rest {
        h ^= u64::from(b).wrapping_mul(M5);
        h = h.rotate_left(11).wrapping_mul(M1);
    }
    avalanche(h)
}
