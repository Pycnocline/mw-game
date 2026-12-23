//! 清单文本的解析：版本闸门、校验和双读（FNV-1a-32 / Fast64）与条目解析。

use super::manifest::{bad, FileRef, Manifest, MAGIC, MAX_VERSION};
use super::names::Pos3;
use crate::checksum::ChecksumAlgo;
use crate::error::SaveError;
use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

fn put<K: Ord, V>(map: &mut BTreeMap<K, V>, k: K, v: V) -> Result<(), SaveError> {
    match map.insert(k, v) {
        None => Ok(()),
        Some(_) => Err(bad("重复的记录")),
    }
}

fn once<T>(slot: &mut Option<T>, v: T) -> Result<(), SaveError> {
    match slot.replace(v) {
        None => Ok(()),
        Some(_) => Err(bad("重复的头部行")),
    }
}

impl Manifest {
    /// 解析并校验。版本高于本程序支持的返回 [`SaveError::Version`]（调用方必须拒绝打开，
    /// 不能退回上一代）；其余任何不一致都按损坏处理。
    pub fn from_text(text: &str) -> Result<Self, SaveError> {
        // 版本先于校验和判断：将来的格式可以连尾行都不同。
        let head = text.lines().next().unwrap_or("");
        let version: u32 = head
            .strip_prefix(MAGIC)
            .and_then(|r| r.strip_prefix(' '))
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| bad("文件头不对"))?;
        if version > MAX_VERSION {
            return Err(SaveError::Version(version));
        }
        if version < 2 {
            return Err(bad("版本无效"));
        }
        let cut = text.rfind("checksum ").ok_or_else(|| bad("缺少校验和行"))?;
        let (body, tail) = text.split_at(cut);
        let hex = tail
            .trim_end()
            .strip_prefix("checksum ")
            .ok_or_else(|| bad("校验和行不对"))?;
        let expected_algo = if version >= 4 {
            ChecksumAlgo::Fast64
        } else {
            ChecksumAlgo::Fnv1a32
        };
        let (tail_algo, want) =
            ChecksumAlgo::parse_hex(hex).ok_or_else(|| bad("校验和行格式不对"))?;
        if tail_algo != expected_algo || expected_algo.compute(body.as_bytes()) != want {
            return Err(bad("校验不符"));
        }
        let m = Self::parse_body(version, expected_algo, body.lines().skip(1))?;
        m.validate(version)?;
        Ok(m)
    }

    fn parse_body<'a>(
        version: u32,
        default_algo: ChecksumAlgo,
        lines: impl Iterator<Item = &'a str>,
    ) -> Result<Self, SaveError> {
        let (mut gen, mut prev, mut time, mut meta) = (None, None, None, None);
        let mut algo_line: Option<ChecksumAlgo> = None;
        let mut m = Manifest {
            gen: 0,
            prev: None,
            time_ms: 0,
            algo: default_algo,
            meta: FileRef {
                name: String::new(),
                len: 0,
                sum: 0,
                algo: default_algo,
            },
            regions: BTreeMap::new(),
            region_deltas: BTreeMap::new(),
            domains: BTreeMap::new(),
            dims: BTreeSet::new(),
            dim_regions: BTreeMap::new(),
            dim_region_deltas: BTreeMap::new(),
            dim_domains: BTreeMap::new(),
        };
        for line in lines {
            let w: Vec<&str> = line.split(' ').collect();
            let num = |s: &str| s.parse::<u64>().map_err(|_| bad("数字不对"));
            let file = |n: &str, l: &str, s: &str| -> Result<FileRef, SaveError> {
                let (algo, sum) = ChecksumAlgo::parse_hex(s).ok_or_else(|| bad("校验和不对"))?;
                if version < 4 && algo != ChecksumAlgo::Fnv1a32 {
                    return Err(bad("旧版本清单不应包含 64 位校验和"));
                }
                Ok(FileRef {
                    name: n.into(),
                    len: num(l)?,
                    sum,
                    algo,
                })
            };
            let pos = |x: &str, y: &str, z: &str| -> Result<Pos3, SaveError> {
                let p = [x, y, z].map(|v| v.parse::<Coord>());
                let [Ok(x), Ok(y), Ok(z)] = p else {
                    return Err(bad("区域坐标不对"));
                };
                Ok([x, y, z])
            };
            match w.as_slice() {
                ["gen", n] => once(&mut gen, num(n)?)?,
                ["prev", "none"] => once(&mut prev, None)?,
                ["prev", n] => once(&mut prev, Some(num(n)?))?,
                ["time_ms", n] => once(&mut time, num(n)?)?,
                ["algo", a] if version >= 4 => {
                    let parsed = ChecksumAlgo::from_name(a).ok_or_else(|| bad("未知校验和算法"))?;
                    if parsed != ChecksumAlgo::Fast64 {
                        return Err(bad("清单 v4 须使用 fast64"));
                    }
                    once(&mut algo_line, parsed)?;
                }
                ["dim", d] => {
                    if !m.dims.insert((*d).to_string()) {
                        return Err(bad("重复声明维度"));
                    }
                }
                ["meta", n, l, s] => once(&mut meta, file(n, l, s)?)?,
                ["region", x, y, z, n, l, s] => put(&mut m.regions, pos(x, y, z)?, file(n, l, s)?)?,
                ["region", d, x, y, z, n, l, s] => {
                    put(
                        &mut m.dim_regions,
                        ((*d).into(), pos(x, y, z)?),
                        file(n, l, s)?,
                    )?;
                }
                ["region_delta", x, y, z, n, l, s] if version >= 4 => {
                    m.region_deltas
                        .entry(pos(x, y, z)?)
                        .or_default()
                        .push(file(n, l, s)?);
                }
                ["region_delta", d, x, y, z, n, l, s] if version >= 4 => {
                    m.dim_region_deltas
                        .entry(((*d).into(), pos(x, y, z)?))
                        .or_default()
                        .push(file(n, l, s)?);
                }
                ["domain", d, n, l, s] => put(&mut m.domains, (*d).into(), file(n, l, s)?)?,
                ["domain", dim, d, n, l, s] => {
                    put(
                        &mut m.dim_domains,
                        ((*dim).into(), (*d).into()),
                        file(n, l, s)?,
                    )?;
                }
                _ => return Err(bad("未知行")),
            }
        }
        if version >= 4 && algo_line.is_none() {
            return Err(bad("缺 algo 行"));
        }
        m.gen = gen.ok_or_else(|| bad("缺 gen"))?;
        m.prev = prev.ok_or_else(|| bad("缺 prev"))?;
        m.time_ms = time.ok_or_else(|| bad("缺 time_ms"))?;
        m.meta = meta.ok_or_else(|| bad("缺 meta"))?;
        Ok(m)
    }
}
