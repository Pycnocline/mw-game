//! 小型发生器站点：烧各产线的副产物给电网供能，一格一台。
//!
//! 站点不碰电网：宿主按视图开燃料型电源，用掉多少发 `burned 毫单位`，站点这时才按件点燃燃料，
//! 余下的能量记作储备。衰谐堆从贴着它的析谐炉取谐质；温差桩不吃料，每 2 秒看一次四周的冷热流体。
//!
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `store 物品 件数`：放入燃料，一次只放一种；
//! - `fill 谐质 数量`：衰谐堆收谐质；
//! - `burned 毫单位`：电网用掉的能量；
//! - `world 编号 方块名…`：温差桩邻格读取的答复。
//!
//! 拆除回执 `items:物品*件数`，已点燃的储备随方块消失。

use crate::generator_kind::{thermal_output, GeneratorKind, DECAY_CAP, GENERATOR_FUEL_CAP};
use crate::generator_view::{GeneratorView, MILLI};
use mw_magic::Essence;
use mw_runtime::sites::world_link::{Outbox, Stocked};
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const GENERATOR_ID: &str = "base:flower_generator_site";

/// 温差桩两次读取邻格的间隔。
const LOOK_MS: u64 = 2000;
const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一台发生器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowerGenerator {
    kind: GeneratorKind,
    item: String,
    items: u32,
    reserve_mu: u64,
    /// 温差桩现在的功率。
    thermal: u64,
    turn: u32,
    out: Outbox,
}

impl FlowerGenerator {
    fn new(kind: GeneratorKind) -> Self {
        let mut s = Self {
            kind,
            item: String::new(),
            items: 0,
            reserve_mu: 0,
            thermal: 0,
            turn: 0,
            out: Outbox::default(),
        };
        s.look();
        s
    }

    fn look(&mut self) {
        if self.kind == GeneratorKind::Thermal && self.out.pending().is_empty() {
            let _ = self.out.read(SIDES.to_vec());
        }
    }

    /// 从储备扣，不够就整件点燃。
    fn burn(&mut self, mu: u64) -> Result<(), String> {
        if self.kind == GeneratorKind::Thermal {
            return Ok(());
        }
        let unit = self.kind.energy_per_item() * MILLI;
        let lit = mu.saturating_sub(self.reserve_mu).div_ceil(unit);
        let lit = u32::try_from(lit)
            .ok()
            .filter(|&n| n <= self.items)
            .ok_or("用掉的能量超过存量")?;
        self.items -= lit;
        self.reserve_mu = self.reserve_mu + u64::from(lit) * unit - mu;
        if self.items == 0 {
            self.item.clear();
        }
        Ok(())
    }
}

impl Site for FlowerGenerator {
    const ID: &'static str = GENERATOR_ID;
    type View = GeneratorView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let [kind] = args else {
            return Err("放置要带发生器种类".into());
        };
        GeneratorKind::ALL
            .into_iter()
            .find(|k| k.key() == *kind)
            .map(Self::new)
            .ok_or_else(|| "未知发生器".into())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if n == 0 || u64::from(n) > self.view().accepts(item) {
                    return Err("装不下或烧不了".into());
                }
                self.item = (*item).to_owned();
                self.items += n;
            }
            ("fill", [essence, n]) => {
                let n: u32 = parse(n)?;
                let room = DECAY_CAP.saturating_sub(self.items);
                if self.kind != GeneratorKind::Decay
                    || Essence::from_key(essence).is_none()
                    || n > room
                {
                    return Err("收不下这些谐质".into());
                }
                self.items += n;
            }
            ("burned", [mu]) => self.burn(parse(mu)?)?,
            ("world", _) => {
                let (_, names) = self.out.take_read(args)?;
                self.thermal = thermal_output(&names);
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let items = if self.item.is_empty() {
            String::new()
        } else {
            format!("{}*{}", self.item, self.items)
        };
        Ok(format!("items:{items}").into_bytes())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        match self.kind {
            GeneratorKind::Thermal => NonZeroU64::new(LOOK_MS - now % LOOK_MS),
            GeneratorKind::Decay if self.items < DECAY_CAP => next_second(now),
            _ => None,
        }
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        // 换一种谐质去问邻格；取料本身由宿主做。
        self.turn = self.turn.wrapping_add(1);
        self.look();
        true
    }

    fn view(&self) -> GeneratorView {
        let fuel = (self.items > 0).then(|| (self.item.clone(), self.items));
        let output = match self.kind {
            GeneratorKind::Thermal => self.thermal,
            k => k.rated_output(),
        };
        GeneratorView {
            kind: self.kind,
            fuel,
            reserve_mu: self.reserve_mu,
            output,
            turn: self.turn,
            requests: self.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let kind = GeneratorKind::ALL.iter().position(|k| *k == self.kind);
        let mut out = vec![1, kind.unwrap_or(0) as u8, self.item.len() as u8];
        out.extend(self.item.as_bytes());
        out.extend(self.items.to_le_bytes());
        out.extend(self.reserve_mu.to_le_bytes());
        out.extend(self.thermal.to_le_bytes());
        out.extend(self.turn.to_le_bytes());
        self.out.encode_into(&mut out);
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "发生器存档无效";
        let [1, kind, len, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let kind = *GeneratorKind::ALL.get(usize::from(*kind)).ok_or(BAD)?;
        let len = usize::from(*len);
        if rest.len() < len + 24 {
            return Err(BAD.into());
        }
        let (item, rest) = rest.split_at(len);
        let (nums, mut tail) = rest.split_at(24);
        let word = |at: usize| u64::from_le_bytes(nums[at..at + 8].try_into().unwrap());
        let half = |at: usize| u32::from_le_bytes(nums[at..at + 4].try_into().unwrap());
        let out = Outbox::decode_from(&mut tail)?;
        let item = std::str::from_utf8(item).map_err(|_| BAD)?.to_owned();
        let items = half(0);
        let item_ok = match kind {
            GeneratorKind::Decay => item.is_empty() && items <= DECAY_CAP,
            _ if items == 0 => item.is_empty(),
            _ => kind.fuels().contains(&item.as_str()) && items <= GENERATOR_FUEL_CAP,
        };
        if !item_ok || !tail.is_empty() {
            return Err(BAD.into());
        }
        Ok(Self {
            kind,
            item,
            items,
            reserve_mu: word(4),
            thermal: word(12),
            turn: half(20),
            out,
        })
    }
}
