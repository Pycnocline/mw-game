//! 仪式祭台站点：环境谐能储量、供奉台上的供奉物、按法阵阶启动仪式，随方块独立存档。
//!
//! 规则取自 `mw-rites::magic_ritual_circles_1`（阶与半径、启动先核对后一次扣除、预览不扣东西）。
//! 储量上限是植物评分的 100 倍、每秒回复评分点，评分由宿主扫描周围植物后喂入。
//! 仪式的成本与供奉物清单登记册没有给出，由宿主按配方传入。
//! 仪式对世界的效果（生长、安宁、灌溉等）不在站点内：站点只做扣费并记下“第几次、哪种”，
//! 世界一侧的效果系统读视图执行。
//!
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `plants 数量 权重 …`：重新喂入周围植物评分，成对给出；空参数表示没有植物；
//! - `offer 物品 数量`：供奉台放入供奉物；
//! - `preview 仪式 成本 [物品 数量 …]`：只读检查，不扣；缺项写进错误；
//! - `grow`：生长仪式，成本与供奉物固定，要半径 3 以上的法阵，催长法阵里的作物一阶；
//! - `echo`：谐场回涌，要半径 7 的法阵，只耗供奉物，储量立即回补上限的 25%，有冷却；
//! - `store 物品 件数`：玩家把供奉物放上供奉台；
//! - `world 编号 方块名…`、`done 编号 0|1`：宿主答复扫描与写方块请求（见 `altar_field`）；
//! - `launch 仪式 半径 供奉台数 成本 [物品 数量 …]`：启动，失败不扣任何东西。

use crate::altar_field::{Field, GROWTH_COST, GROWTH_OFFERING, SCAN_MS};
use crate::altar_view::AltarView;
use crate::rite_codec::{decode_altar, encode_altar};
use crate::tuning::MAX_OFFERING_KINDS;
use mw_rites::magic_ritual_circles_1::{launch, preview, ECHO_COOLDOWN_MS, ECHO_PCT};
use mw_rites::{EnvAltar, Plant};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{next_second, parse, Site};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const ALTAR_ID: &str = "base:ritual_altar_site";

/// 生长仪式的标识。
const GROWTH: &str = "base:ritual_growth";

/// 谐场回涌的标识。
const ECHO: &str = "base:ritual_field_echo";

/// 谐场回涌耗的药草束件数。规则没有给供奉物清单，暂定，待平衡。
const ECHO_OFFERING: u32 = 2;

/// 储量上限是评分的 100 倍、每秒回复评分点，所以回补上限的百分之几就是攒几秒。
const ECHO_CHARGE_MS: u64 = ECHO_PCT as u64 * 1_000;

/// 一座仪式祭台。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiteAltar {
    pub(crate) env: EnvAltar,
    pub(crate) offerings: BTreeMap<String, u32>,
    pub(crate) launched: u32,
    pub(crate) last: Option<String>,
    pub(crate) echo_wait_ms: u64,
    pub(crate) field: Field,
}

fn pairs(words: &[&str]) -> Result<Vec<(String, u32)>, String> {
    if words.len() % 2 != 0 {
        return Err("物品与数量应成对".into());
    }
    words
        .chunks_exact(2)
        .map(|p| {
            let n: u32 = parse(p[1])?;
            if n == 0 || !mw_runtime::valid_id(p[0]) {
                return Err("物品标识无效或数量为零".to_owned());
            }
            Ok((p[0].to_owned(), n))
        })
        .collect()
}

fn plants(words: &[&str]) -> Result<Vec<Plant>, String> {
    if words.len() % 2 != 0 {
        return Err("植物应为 数量 权重 成对".into());
    }
    words
        .chunks_exact(2)
        .map(|p| {
            Ok(Plant {
                count: parse(p[0])?,
                weight: parse(p[1])?,
            })
        })
        .collect()
}

impl Site for RiteAltar {
    const ID: &'static str = ALTAR_ID;
    type View = AltarView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self {
            env: EnvAltar::new(&[]),
            offerings: BTreeMap::new(),
            launched: 0,
            last: None,
            echo_wait_ms: 0,
            field: Field::default(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("plants", words) => {
                self.env.update(&plants(words)?);
                Ok(Vec::new())
            }
            ("offer", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || !mw_runtime::valid_id(item) {
                    return Err("物品标识无效或数量为零".into());
                }
                if !self.offerings.contains_key(*item) && self.offerings.len() >= MAX_OFFERING_KINDS
                {
                    return Err("供奉物种类已满".into());
                }
                let slot = self.offerings.entry((*item).to_owned()).or_insert(0);
                *slot = slot.checked_add(n).ok_or("数量溢出")?;
                Ok(Vec::new())
            }
            ("preview", [_ritual, cost, rest @ ..]) => {
                let p = preview(&self.env, parse(cost)?, &self.offerings, &pairs(rest)?);
                if p.missing_env == 0 && p.missing_offerings.is_empty() {
                    return Ok(Vec::new());
                }
                let items: Vec<String> = p
                    .missing_offerings
                    .iter()
                    .map(|(i, n)| format!("{i}={n}"))
                    .collect();
                Err(format!(
                    "缺储量 {}；缺供奉 {}",
                    p.missing_env,
                    items.join(",")
                ))
            }
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || u64::from(n) > self.view().accepts(item) {
                    return Err("供奉台放不下".into());
                }
                *self.offerings.entry(format!("base:{item}")).or_default() += n;
                Ok(Vec::new())
            }
            ("grow", []) => {
                let mut field = self.field.clone();
                let radius = field.circle();
                field.start_growth(radius as i32)?;
                let mut env = self.env.clone();
                let mut have = self.offerings.clone();
                let need = [(format!("base:{}", GROWTH_OFFERING.0), GROWTH_OFFERING.1)];
                launch(&mut env, radius, GROWTH, GROWTH_COST, 1, &mut have, &need)
                    .map_err(|e| e.to_string())?;
                have.retain(|_, n| *n > 0);
                (self.env, self.offerings, self.field) = (env, have, field);
                self.launched = self.launched.checked_add(1).ok_or("次数溢出")?;
                self.last = Some(GROWTH.to_owned());
                Ok(self.launched.to_le_bytes().to_vec())
            }
            ("echo", []) => {
                if self.echo_wait_ms > 0 {
                    let left = self.echo_wait_ms.div_ceil(60_000);
                    return Err(format!("谐场回涌还要冷却 {left} 分钟"));
                }
                let mut env = self.env.clone();
                let mut have = self.offerings.clone();
                let need = [(format!("base:{}", GROWTH_OFFERING.0), ECHO_OFFERING)];
                launch(&mut env, self.field.circle(), ECHO, 0, 1, &mut have, &need)
                    .map_err(|e| e.to_string())?;
                env.step(ECHO_CHARGE_MS);
                have.retain(|_, n| *n > 0);
                (self.env, self.offerings) = (env, have);
                self.echo_wait_ms = ECHO_COOLDOWN_MS;
                self.launched = self.launched.checked_add(1).ok_or("次数溢出")?;
                self.last = Some(ECHO.to_owned());
                Ok(self.launched.to_le_bytes().to_vec())
            }
            ("world", words) => {
                if let Some(plants) = self.field.on_read(words)? {
                    self.env.update(&plants);
                }
                Ok(Vec::new())
            }
            ("done", words) => {
                self.field.on_done(words)?;
                Ok(Vec::new())
            }
            ("launch", [ritual, radius, stands, cost, rest @ ..]) => {
                let need = pairs(rest)?;
                let mut env = self.env.clone();
                let mut have = self.offerings.clone();
                launch(
                    &mut env,
                    parse(radius)?,
                    ritual,
                    parse(cost)?,
                    parse(stands)?,
                    &mut have,
                    &need,
                )
                .map_err(|e| e.to_string())?;
                have.retain(|_, n| *n > 0);
                (self.env, self.offerings) = (env, have);
                self.launched = self.launched.checked_add(1).ok_or("次数溢出")?;
                self.last = Some((*ritual).to_owned());
                Ok(self.launched.to_le_bytes().to_vec())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let list: Vec<String> = self
            .offerings
            .iter()
            .map(|(i, n)| format!("{i}={n}"))
            .collect();
        Ok(format!("offerings:{}", list.join(",")).into_bytes())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        let charging = self.env.regen_per_s() > 0 && self.env.cur() < self.env.cap();
        let tick = charging.then(|| next_second(now)).flatten();
        // 事务没做完时等答复，不靠时间唤醒。
        let idle = self.field.out.pending().is_empty() && self.field.queue.is_empty();
        let scan = idle
            .then(|| NonZeroU64::new(self.field.wait_ms.clamp(1, SCAN_MS)))
            .flatten();
        tick.into_iter().chain(scan).min()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let before = self.env.cur();
        self.env.step(to - from);
        self.echo_wait_ms = self.echo_wait_ms.saturating_sub(to - from);
        let scanning = self.field.tick(to - from);
        scanning || self.env.cur() != before
    }

    fn view(&self) -> AltarView {
        AltarView {
            cur: self.env.cur(),
            cap: self.env.cap(),
            regen_per_s: self.env.regen_per_s(),
            offerings: self.offerings.clone(),
            launched: self.launched,
            last: self.last.clone(),
            circle: self.field.circle(),
            echo_wait_ms: self.echo_wait_ms,
            requests: self.field.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        encode_altar(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode_altar(bytes)
    }
}
