//! 培养罐和实验室共享站点仓库、分路限功率，批次输入由规则库一次扣除。
//! 操作后跟 x y z。place 建站，inoculate 菌种，store 物品 件数（从背包放入，菌种即接种），stock/take 物品 数量，power 罐瓦数 实验室瓦数，
//! temp 温度，nutrient 开关。实验个体是蜂（十六进制基因组，记作 g）：sample g 位点，inject g 位点 性状，
//! load queen|drone g 放入个体，eject 取出第一只。next_target 换注入目标，inject_first 与 acclimate_first 位点 改造第一只。acclimate g 位点，mutagen 母 父，grow 各位点性状 性别，incubate 菌种。collect 序号 返回基因组字节。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod io;
mod persist;
mod rules;
mod specimen;
mod supply;
use io::Inventory;
use mw_culture::{Done, JobKind, Lab, StallReason, Vat, VatStall};
use mw_genome::{GeneBank, Genome};
use mw_runtime::{
    sites::{parse, Site, SiteViews, Sites},
    BuildError, Builder, Module,
};
use rules::Rules;
use std::{collections::BTreeMap, num::NonZeroU64};
pub use supply::{SUPPLY_BATCH, SUPPLY_ITEMS};
/// 培养站点系统及存档域。
pub const CULTURE_ID: &str = "base:culture";
/// 按坐标访问独立培养站点。
pub type CultureSnapshot = SiteViews<CultureView>;
/// 每个站点各有一台培养罐、一个实验台和一个基因库。
pub struct CultureModule;
impl Module for CultureModule {
    fn id(&self) -> &'static str {
        CULTURE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let r = Rules::get().map_err(BuildError::Invalid)?;
        let reg = b.registry();
        reg.kind("block");
        reg.kind("item");
        reg.ids(
            "block",
            [
                "base:ferment_vat",
                "base:culture_vat_t3",
                "base:sampler_t2",
                "base:gene_bank_t2",
                "base:injector_t2",
                "base:mutagen_chamber_t4",
                "base:acclimator_t3",
                "base:incubator_t2",
                "base:growth_vat_t5",
            ]
            .map(String::from),
        )?;
        reg.ids(
            "item",
            r.vat
                .strains
                .iter()
                .map(|d| format!("base:strain_{}", d.id)),
        )?;
        b.system(Sites::<Station>::new(b.seed()))
    }
}
/// 一次原子结算后的可见账目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CultureView {
    /// 活菌数量。
    pub colony: u32,
    /// 罐的停机原因。
    pub vat_stall: Option<VatStall>,
    /// 实验室停机原因。
    pub lab_stall: Option<StallReason>,
    /// 是否有尚未交付的实验。
    pub busy: bool,
    /// 已登记等位基因数与总数。
    pub bank: (u32, u32),
    /// 产出的个体，按交付顺序排列。
    pub genomes: Vec<Genome>,
    /// 与 `genomes` 一一对应的性别，蜂王为真。
    pub female: Vec<bool>,
    /// 当前选中的注入目标（位点，性状）。
    pub target: Option<(String, String)>,
    /// 可取库存，不含已开工投入。
    pub stock: BTreeMap<String, u32>,
    /// 累计耗电，瓦毫秒。
    pub energy: u64,
}
#[derive(Clone)]
struct Station {
    r: &'static Rules,
    vat: Vat,
    lab: Lab,
    bank: GeneBank,
    genomes: Vec<Genome>,
    female: Vec<bool>,
    /// 实验台上这批产出的性别。
    pending_female: bool,
    pick: u32,
    io: Inventory,
    at: u64,
    energy: u64,
    serial: u64,
    vat_stall: Option<VatStall>,
    lab_stall: Option<StallReason>,
}
impl Station {
    fn settle(&mut self) {
        let v = self.vat.advance_to(self.at, &self.r.vat, &mut self.io);
        self.energy = self.energy.saturating_add(v.power_ms);
        self.vat_stall = v.stall;
        let l = self
            .lab
            .advance_to(self.at, &self.r.lab, &self.r.ctx(&self.bank), &mut self.io);
        self.energy = self.energy.saturating_add(l.power_ms);
        self.lab_stall = l.stall;
        for (_, key, n) in l.byproducts {
            self.io.credit(key, n);
        }
        for (_, out) in l.done {
            match out {
                Done::Sample { locus, allele } => {
                    self.bank.register(self.r.schema, locus, allele);
                }
                Done::Genome(g) => {
                    self.genomes.push(g);
                    self.female.push(self.pending_female);
                }
                Done::Strain(id) => self.io.credit(id, 1),
            }
        }
        // 罐产物在当前时刻才可用于下一笔实验，不能补算上个时间段。
        if !v.produced.is_empty() {
            for (key, n) in v.produced {
                self.io.credit(key, n);
            }
            if matches!(self.lab_stall, Some(StallReason::Supply { .. })) {
                self.lab_stall = self
                    .lab
                    .advance_to(self.at, &self.r.lab, &self.r.ctx(&self.bank), &mut self.io)
                    .stall;
            }
        }
    }
}
impl Station {
    /// 开一批实验；实验台忙或条件不符时不改变任何东西。
    fn submit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        if self.lab.queued() != 0 || self.genomes.len() >= 256 {
            return Err("实验台忙或个体槽满".into());
        }
        let (kind, order) = self.r.order(op, args)?;
        // 培育命令末位是性别；其余实验默认产出蜂王。
        self.pending_female = op != "grow" || args.last() != Some(&"false");
        self.serial = self.serial.checked_add(1).ok_or("实验序号耗尽")?;
        self.lab = Lab::new(kind, self.serial, 0, 1);
        let ctx = self.r.ctx(&self.bank);
        self.lab
            .advance_to(self.at, &self.r.lab, &ctx, &mut self.io);
        self.lab.submit(order, &ctx).map_err(|e| format!("{e:?}"))?;
        Ok(())
    }
}
impl Site for Station {
    const ID: &'static str = CULTURE_ID;
    type View = CultureView;
    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("建站无需额外参数".into());
        }
        Ok(Self {
            r: Rules::get()?,
            vat: Vat::new(false),
            lab: Lab::new(JobKind::Sample, 0, 0, 1),
            bank: GeneBank::new(),
            genomes: vec![],
            female: vec![],
            pending_female: true,
            pick: 0,
            io: Inventory::new(),
            at: 0,
            energy: 0,
            serial: 0,
            vat_stall: Some(VatStall::NoStrain),
            lab_stall: None,
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("inoculate", [key]) => self.vat.inoculate(self.r.strain(key)?, self.at)?,
            ("store", [id, n]) => match id.strip_prefix(supply::STRAIN_PREFIX) {
                Some(strain) if parse::<u32>(n)? == 1 => {
                    self.vat.inoculate(self.r.strain(strain)?, self.at)?
                }
                Some(_) => return Err("一次接种一份菌种".into()),
                None => self.io.transfer(id, parse(n)?, true, self.r)?,
            },
            ("load", [sex, hex]) => self.load_specimen(sex, hex)?,
            ("eject", []) => return self.eject_specimen(),
            ("next_target", []) => self.next_target()?,
            ("inject_first", []) => self.rework(None)?,
            ("acclimate_first", [locus]) => self.rework(Some(locus))?,
            ("remove", []) => {
                let id = self.vat.remove_strain()?;
                self.settle();
                return Ok(id.into_bytes());
            }
            ("stock" | "take", [id, n]) => {
                self.io.transfer(id, parse(n)?, op == "stock", self.r)?
            }
            ("power", [vat, lab]) => {
                self.io.vat_w = parse(vat)?;
                self.io.lab_w = parse(lab)?;
            }
            ("nutrient", [flag]) => self.io.nutrient = parse(flag)?,
            ("temp", [t]) => {
                let n = parse(t)?;
                if n > 4 {
                    return Err("温度超出档位".into());
                }
                self.vat.set_target_temp(Some(n));
            }
            ("collect", [n]) => {
                let i = parse::<usize>(n)?;
                if i >= self.genomes.len() {
                    return Err("个体不存在".into());
                }
                let g = self.genomes.remove(i);
                self.female.remove(i);
                let mut e = mw_genome::Enc::new();
                mw_genome::write_genome(&mut e, self.r.schema, &g);
                return Ok(e.finish());
            }
            _ => {
                self.submit(op, args)?;
            }
        }
        self.settle();
        Ok(vec![])
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        self.at += to - from;
        self.settle();
        true
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.next_cycle().and_then(NonZeroU64::new)
    }
    fn view(&self) -> CultureView {
        CultureView {
            colony: self.vat.colony(),
            vat_stall: self.vat_stall.clone(),
            lab_stall: self.lab_stall.clone(),
            busy: self.lab.queued() != 0,
            bank: self.bank.progress(self.r.schema),
            genomes: self.genomes.clone(),
            female: self.female.clone(),
            target: self.target(),
            stock: self.io.stock.clone(),
            energy: self.energy,
        }
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::load(bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "culture",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["culture"],
    domains: &[CULTURE_ID],
};
