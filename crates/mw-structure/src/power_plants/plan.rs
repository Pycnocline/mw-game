//! 蓝图 JSON 的拼装小工具：外壳格、口格与方块列表。

use std::collections::BTreeSet;

/// 观察窗，可选的外壳替身：方块表里没有就不收（名字前的 `?` 见 `data::blocks`）。
pub const WINDOW: &str = "?base:shell_window";

/// `prefix_t1` 至 `prefix_t7` 的方块名。
pub fn tiers(prefix: &str) -> Vec<String> {
    (1..=7).map(|t| format!("{prefix}_t{t}")).collect()
}

fn list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",")
}

/// 一份蓝图的格子，按加入顺序输出。
pub(super) struct Plan {
    id: String,
    controllers: Vec<String>,
    cells: Vec<String>,
    used: BTreeSet<[i32; 3]>,
}

impl Plan {
    pub(super) fn new(id: &str, controllers: &[String]) -> Self {
        Self {
            id: id.to_owned(),
            controllers: controllers.to_vec(),
            cells: Vec::new(),
            used: BTreeSet::new(),
        }
    }

    /// 外壳格，`blocks` 里任一方块都可以。
    pub(super) fn shell(&mut self, at: [i32; 3], blocks: &[String]) {
        assert!(self.used.insert(at), "格子 {at:?} 重复");
        self.cells.push(format!(
            r#"{{"at":[{},{},{}],"blocks":[{}]}}"#,
            at[0],
            at[1],
            at[2],
            list(blocks)
        ));
    }

    /// 外壳墙格：外壳之外还可以换成观察窗（方块表里有才算，见 [`WINDOW`]），窗不影响成形。
    pub(super) fn wall(&mut self, at: [i32; 3], blocks: &[String]) {
        let mut all = blocks.to_vec();
        all.push(WINDOW.to_owned());
        self.shell(at, &all);
    }

    /// 口格：口方块排在外壳前面，缺口方块时该格放外壳也成形；`optional` 的口可空着（空气）。
    pub(super) fn port(
        &mut self,
        at: [i32; 3],
        port_blocks: &[String],
        fallback: &[String],
        kind: &str,
        optional: bool,
    ) {
        assert!(self.used.insert(at), "格子 {at:?} 重复");
        let mut all = port_blocks.to_vec();
        all.extend_from_slice(fallback);
        self.cells.push(format!(
            r#"{{"at":[{},{},{}],"blocks":[{}],"port":"{kind}","optional":{optional}}}"#,
            at[0],
            at[1],
            at[2],
            list(&all)
        ));
    }

    pub(super) fn taken(&self, at: [i32; 3]) -> bool {
        self.used.contains(&at)
    }

    pub(super) fn json(&self) -> String {
        format!(
            r#"{{"id":"{}","controllers":[{}],"cells":[{}]}}"#,
            self.id,
            list(&self.controllers),
            self.cells.join(",")
        )
    }
}

/// 长方体表面上的全部格（含棱与角），不含 `skip`。
pub(super) fn surface(min: [i32; 3], max: [i32; 3]) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                let edge = |v: i32, lo: i32, hi: i32| v == lo || v == hi;
                if edge(x, min[0], max[0]) || edge(y, min[1], max[1]) || edge(z, min[2], max[2]) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}
