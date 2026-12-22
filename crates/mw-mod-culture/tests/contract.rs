//! 验证命令去重、快照、跨线程分段时间和禁用恢复。
use mw_genome::{Gene, Genome};
use mw_husbandry::{bee_genome_bytes, bee_schema};
use mw_mod_culture::{CultureModule, CultureSnapshot, CULTURE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(CultureModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: CULTURE_ID.into(),
        player: 1,
        op,
        expected_revision: w.snapshot::<CultureSnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &CultureView {
    &w.snapshot::<CultureSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)]
}
fn compare(commands: &[&str], split: u64, end: u64) -> World {
    let mut first: Option<World> = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, cmd) in commands.iter().enumerate() {
            assert!(run(&mut w, i as u64 + 1, cmd), "{cmd}");
        }
        if threads == 1 {
            w.advance(end).unwrap();
        } else {
            w.advance(split).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(CultureModule)
                .disable(CULTURE_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(end - split).unwrap();
            w = b;
        }
        if let Some(reference) = &first {
            assert_eq!(w.digest(), reference.digest());
        } else {
            first = Some(w);
        }
    }
    first.unwrap()
}
use mw_mod_culture::CultureView;

/// 纯合蜂的十六进制基因组：指定蜂种与劳作，其余位点取第一个性状。
fn bee(species: &str, work: &str) -> String {
    let s = bee_schema();
    let mut genes = vec![Gene::pure(0); s.loci.len()];
    for (locus, name) in [("species", species), ("work", work)] {
        let i = s.locus(locus).unwrap();
        genes[i] = Gene::pure(s.allele(i, name).unwrap());
    }
    let g = Genome {
        genes,
        identified: (1 << s.loci.len()) - 1,
    };
    bee_genome_bytes(&g)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
#[test]
fn vat_and_sample_then_inject() {
    // 蜂的基因表共 22+4+3+3+3+3 = 38 个性状；劳作位的 work100 是第 2 个（下标 1）。
    let sample = format!("sample 0 0 0 {} work", bee("field", "work100"));
    let mut w = compare(
        &[
            "place 0 0 0",
            "inoculate 0 0 0 yeast",
            "stock 0 0 0 fruit_puree 40",
            "stock 0 0 0 water 40",
            "stock 0 0 0 fluid_extract 4",
            &sample,
        ],
        15321,
        180000,
    );
    assert_eq!(snap(&w).bank, (1, 38));
    assert_eq!(snap(&w).colony, 160);
    assert_eq!(snap(&w).stock["ethanol"], 2);
    // 水走管路，手动存进去的 40 份不被消耗。
    assert_eq!(snap(&w).stock["water"], 40);
    assert!(!snap(&w).stock.contains_key("fluid_extract"));
    let before = w.digest();
    let target = bee("shade", "work70");
    let unregistered = format!("inject 0 0 0 {target} work work130");
    assert!(!run(&mut w, 7, &unregistered));
    assert_eq!(before, w.digest());
    assert!(run(
        &mut w,
        8,
        &format!("inject 0 0 0 {target} work work100")
    ));
    assert!(snap(&w).lab_stall.is_some());
    assert!(run(&mut w, 9, "stock 0 0 0 culture_medium 4"));
    w.advance(60000).unwrap();
    assert_eq!(snap(&w).genomes[0].genes[1].first, 1);
}
#[test]
fn pause_does_not_double_charge() {
    let mut w = world(1);
    // 原野 × 林荫在湿度 1 处的突变行给花蜜（蜂种第 3 个，下标 2）。
    let cross = format!(
        "mutagen 0 0 0 {} {}",
        bee("field", "work70"),
        bee("shade", "work100")
    );
    for (i, c) in ["place 0 0 0", "stock 0 0 0 mutagen 120", &cross]
        .iter()
        .enumerate()
    {
        assert!(run(&mut w, i as u64 + 1, c));
    }
    w.advance(4123).unwrap();
    assert!(run(&mut w, 4, "power 0 0 0 32 0"));
    w.advance(140000).unwrap();
    assert!(snap(&w).busy);
    assert!(snap(&w).stock.is_empty());
    assert!(run(&mut w, 5, "power 0 0 0 32 64"));
    w.advance(115876).unwrap();
    assert!(snap(&w).busy);
    w.advance(1).unwrap();
    assert_eq!(snap(&w).genomes[0].genes[0].first, 2);
    assert_eq!(snap(&w).energy, 64 * 120000);
}

/// 页面用的改造命令：台上那只开工即取走，做完带原性别放回；开不了工就留着。
#[test]
fn rework_consumes_the_specimen_and_returns_it_with_its_sex() {
    let mut w = world(1);
    let drone = bee("shade", "work70");
    let load = format!("load 0 0 0 drone {drone}");
    for (i, cmd) in ["place 0 0 0", &load].iter().enumerate() {
        assert!(run(&mut w, i as u64 + 1, cmd), "{cmd}");
    }
    // 基因库是空的，注不了，个体还在。
    assert!(!run(&mut w, 3, "inject_first 0 0 0"));
    assert_eq!(snap(&w).genomes.len(), 1);
    // 驯化剂还没放：开工即取走，停在缺料。驯化分 4 步，每步吃 4 份。
    assert!(run(&mut w, 4, "acclimate_first 0 0 0 temp_tol"));
    assert!(snap(&w).genomes.is_empty() && snap(&w).lab_stall.is_some());
    assert!(run(&mut w, 5, "stock 0 0 0 acclimation_temp 16"));
    w.advance(4 * 600_000).unwrap();
    assert_eq!(snap(&w).female, [false]);
    let temp = bee_schema().locus("temp_tol").unwrap();
    assert_eq!(snap(&w).genomes[0].genes[temp].first, 1);
}
