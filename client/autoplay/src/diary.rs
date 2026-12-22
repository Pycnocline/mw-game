//! 记账：每个里程碑花了多少游戏时间、各花在哪、点了几下，以及卡住和受伤的记录。

use std::collections::BTreeMap;

/// 游戏时间花在哪。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Doing {
    /// 走路和找路。
    Walk,
    /// 按着左键挖。
    Dig,
    /// 点窗口、摆方块、转头。
    Hands,
    /// 干等机器或熔炉。
    Wait,
    /// 打怪和逃命。
    Fight,
}

impl Doing {
    /// 报告里的名字。
    pub fn label(self) -> &'static str {
        match self {
            Self::Walk => "赶路",
            Self::Dig => "挖掘",
            Self::Hands => "操作",
            Self::Wait => "干等",
            Self::Fight => "战斗",
        }
    }
}

/// 一段流水。
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// 各项用掉的秒数。
    pub secs: BTreeMap<Doing, f64>,
    /// 鼠标点击次数，按住算一次。
    pub clicks: u64,
    /// 走了几格。
    pub steps: f64,
    /// 挖掉几块。
    pub dug: u64,
    /// 背包太满，丢掉过几格东西。
    pub dropped: u32,
    /// 死了几次。
    pub deaths: u32,
}

impl Tally {
    /// 总秒数。
    pub fn total(&self) -> f64 {
        self.secs.values().sum()
    }

    fn minus(&self, old: &Tally) -> Tally {
        Tally {
            secs: self
                .secs
                .iter()
                .map(|(k, v)| (*k, v - old.secs.get(k).copied().unwrap_or(0.0)))
                .collect(),
            clicks: self.clicks - old.clicks,
            steps: self.steps - old.steps,
            dug: self.dug - old.dug,
            dropped: self.dropped - old.dropped,
            deaths: self.deaths - old.deaths,
        }
    }
}

/// 一个里程碑的结果。
#[derive(Clone, Debug)]
pub struct Leg {
    /// 时代或阶段。
    pub era: String,
    /// 里程碑名。
    pub name: String,
    /// 这一段的流水。
    pub tally: Tally,
    /// 没做到时的原因。
    pub stuck: Option<String>,
}

/// 一局的全部记录。
#[derive(Debug)]
pub struct Diary {
    /// 现在在干什么。
    pub doing: Doing,
    /// 从开局起的累计。
    pub all: Tally,
    /// 已经结束的里程碑。
    pub legs: Vec<Leg>,
    /// 值得一提的事：死亡、绕不过去的路、被拒的操作。带发生时的秒数，同样的话只记次数。
    pub notes: BTreeMap<String, (f64, u32)>,
    mark: Tally,
    /// 逐条打到标准错误，调试用。
    pub loud: bool,
}

impl Default for Diary {
    fn default() -> Self {
        Self {
            doing: Doing::Hands,
            all: Tally::default(),
            legs: Vec::new(),
            notes: BTreeMap::new(),
            mark: Tally::default(),
            loud: false,
        }
    }
}

impl Diary {
    /// 过了 `dt` 秒。
    pub fn pass(&mut self, dt: f64) {
        *self.all.secs.entry(self.doing).or_default() += dt;
    }

    /// 记一件事。
    pub fn note(&mut self, text: impl Into<String>) {
        let (text, now) = (text.into(), self.all.total());
        if self.loud {
            eprintln!("    [{now:.0} 秒] {text}");
        }
        self.notes.entry(text).or_insert((now, 0)).1 += 1;
    }

    /// 结束一个里程碑。
    pub fn close(&mut self, era: &str, name: &str, stuck: Option<String>) -> &Leg {
        let tally = self.all.minus(&self.mark);
        self.mark = self.all.clone();
        self.legs.push(Leg {
            era: era.to_owned(),
            name: name.to_owned(),
            tally,
            stuck,
        });
        &self.legs[self.legs.len() - 1]
    }

    /// 整局写成 Markdown 报告。
    pub fn report(&self, seed: i64) -> String {
        let mut out = format!(
            "# 自动通关记录\n\n种子 {seed}，共 {}。\n\n",
            clock(self.all.total())
        );
        out += "| 阶段 | 里程碑 | 用时 | 赶路 | 挖掘 | 操作 | 干等 | 战斗 | 点击 | 挖掉 | 腾背包 | 死亡 | 结果 |\n";
        out += "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n";
        for l in &self.legs {
            let part = |d| clock(l.tally.secs.get(&d).copied().unwrap_or(0.0));
            out += &format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                l.era,
                l.name,
                clock(l.tally.total()),
                part(Doing::Walk),
                part(Doing::Dig),
                part(Doing::Hands),
                part(Doing::Wait),
                part(Doing::Fight),
                l.tally.clicks,
                l.tally.dug,
                l.tally.dropped,
                l.tally.deaths,
                l.stuck.as_deref().unwrap_or("做到"),
            );
        }
        out += "\n## 途中的事\n\n";
        let mut notes: Vec<_> = self.notes.iter().collect();
        notes.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
        for (text, (at, n)) in notes {
            let times = if *n > 1 {
                format!("（共 {n} 次）")
            } else {
                String::new()
            };
            out += &format!("- {}：{text}{times}\n", clock(*at));
        }
        out
    }
}

/// 秒数写成“分:秒”。
pub fn clock(secs: f64) -> String {
    let s = secs.round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}
