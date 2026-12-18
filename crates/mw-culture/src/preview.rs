use crate::Ratio;
use mw_genome::{offspring_dist, AlleleIx, Genome, MutationTable, Schema, SiteView};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Expressed(AlleleIx),
    Contains(AlleleIx),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub locus: usize,
    pub want: Want,
}
#[derive(Clone, Copy)]
pub struct MutInput<'a> {
    pub table: &'a MutationTable,
    pub site: &'a dyn SiteView,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    Locked(Vec<usize>),
    Unreachable {
        needs_more_generations: bool,
    },
    Reach {
        ratio: Ratio,
        basis_points: u16,
        below_one_bp: bool,
        tries: u64,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasRow {
    pub row: usize,
    pub result: Option<AlleleIx>,
    pub chance: u16,
}

fn parents(s: &Schema, a: &Genome, b: &Genome, i: usize) -> (AlleleIx, AlleleIx) {
    (a.expressed(s, i), b.expressed(s, i))
}

pub fn atlas_rows(
    t: &MutationTable,
    s: &Schema,
    a: &Genome,
    b: &Genome,
    obtained: &BTreeSet<AlleleIx>,
) -> Vec<AtlasRow> {
    if !a.is_identified(t.locus) || !b.is_identified(t.locus) {
        return Vec::new();
    }
    let pair = parents(s, a, b, t.locus);
    t.rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.matches(pair))
        .map(|(row, r)| AtlasRow {
            row,
            result: obtained.contains(&r.result).then_some(r.result),
            chance: r.chance,
        })
        .collect()
}

fn branches(
    s: &Schema,
    a: &Genome,
    b: &Genome,
    i: usize,
    m: Option<MutInput>,
) -> Vec<(Option<AlleleIx>, Ratio)> {
    let mut paths = Vec::new();
    let mut left = Ratio::new(1, 1);
    if let Some(input) = m.filter(|v| v.table.locus == i) {
        let pair = parents(s, a, b, i);
        for row in &input.table.rules {
            if left.num == 0 {
                break;
            }
            if !row.matches(pair) || !row.missing(input.site).is_empty() {
                continue;
            }
            let chance = u128::from(row.chance);
            paths.push((Some(row.result), left.mul(Ratio::new(chance, 10000))));
            left = left.mul(Ratio::new(10000 - chance, 10000));
        }
    }
    paths.push((None, left));
    paths
}

pub fn preview(
    s: &Schema,
    mother: &Genome,
    father: &Genome,
    targets: &[Target],
    m: Option<MutInput>,
) -> Preview {
    let mut grouped = BTreeMap::new();
    for t in targets {
        grouped.entry(t.locus).or_insert_with(Vec::new).push(t.want);
    }
    let locked: Vec<_> = grouped
        .keys()
        .copied()
        .filter(|&i| !mother.is_identified(i) || !father.is_identified(i))
        .collect();
    if !locked.is_empty() {
        return Preview::Locked(locked);
    }
    let mut ratio = Ratio::new(1, 1);
    let mut all_present = true;
    let mut child = mother.clone();
    for (i, wants) in grouped {
        let mut exact = Ratio::new(0, 1);
        let mut present = false;
        for (replacement, p) in branches(s, mother, father, i, m) {
            if p.num == 0 {
                continue;
            }
            let mut paths = 0;
            for (mut g, weight) in offspring_dist(mother.genes[i], father.genes[i]) {
                if let Some(a) = replacement {
                    g.first = a;
                }
                let contains = |a| g.first == a || g.second == a;
                if !wants.iter().all(|w| match *w {
                    Want::Contains(a) | Want::Expressed(a) => contains(a),
                }) {
                    continue;
                }
                present = true;
                child.genes[i] = g;
                if wants.iter().all(|w| match *w {
                    Want::Contains(_) => true,
                    Want::Expressed(a) => child.expressed(s, i) == a,
                }) {
                    paths += weight;
                }
            }
            exact = exact.add(p.mul(Ratio::new(u128::from(paths), 4)));
        }
        ratio = ratio.mul(exact);
        all_present &= present;
    }
    if let Some(tries) = ratio.tries() {
        let basis_points = ratio.basis_points();
        Preview::Reach {
            ratio,
            basis_points,
            below_one_bp: basis_points == 0,
            tries,
        }
    } else {
        Preview::Unreachable {
            needs_more_generations: all_present,
        }
    }
}
