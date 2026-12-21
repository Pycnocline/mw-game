//! 个人路标与纯底座模式下的回家点回退存储。
//!
//! 启用 `claims` 玩法包时，个人回家点唯一由 `mw-mod-claims` 维护，`waypoints.txt` 只保存
//! 个人路标；未启用 `claims` 时，本结构的 `home` 字段作为纯底座回退。
//! 文本格式每行一条：`home x y z` 或 `wp 名字<TAB>x y z`。

/// 一个命名路标。
#[derive(Clone, Debug, PartialEq)]
pub struct Waypoint {
    /// 路标名。
    pub name: String,
    /// 路标的方块坐标。
    pub pos: [i32; 3],
}

/// 个人路标集合。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waypoints {
    /// 回家点（若已设置）。
    pub home: Option<[i32; 3]>,
    list: Vec<Waypoint>,
}

/// 路标名的最大长度。
pub const NAME_MAX: usize = 24;

fn clean(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect::<String>()
        .trim()
        .to_string()
}

fn pos(text: &str) -> Option<[i32; 3]> {
    let v: Vec<i32> = text.split(' ').filter_map(|t| t.parse().ok()).collect();
    <[i32; 3]>::try_from(v).ok()
}

impl Waypoints {
    /// 按添加顺序列出全部路标。
    pub fn list(&self) -> &[Waypoint] {
        &self.list
    }

    /// 新增或覆盖同名路标（不分大小写）。名字为空返回 `false`。
    pub fn add(&mut self, name: &str, at: [i32; 3]) -> bool {
        let name = clean(name);
        if name.is_empty() {
            return false;
        }
        match self.find_index(&name) {
            Some(i) => self.list[i] = Waypoint { name, pos: at },
            None => self.list.push(Waypoint { name, pos: at }),
        }
        true
    }

    /// 按名字删除路标，返回是否删到。
    pub fn remove(&mut self, name: &str) -> bool {
        self.find_index(name).map(|i| self.list.remove(i)).is_some()
    }

    /// 按名字查找路标。
    pub fn find(&self, name: &str) -> Option<&Waypoint> {
        self.find_index(name).map(|i| &self.list[i])
    }

    fn find_index(&self, name: &str) -> Option<usize> {
        let name = clean(name).to_lowercase();
        self.list.iter().position(|w| w.name.to_lowercase() == name)
    }

    /// 序列化为文本。
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        if let Some([x, y, z]) = self.home {
            s += &format!("home {x} {y} {z}\n");
        }
        for w in &self.list {
            let [x, y, z] = w.pos;
            s += &format!("wp {}\t{x} {y} {z}\n", w.name);
        }
        s
    }

    /// 读不懂的行直接跳过。
    pub fn from_text(text: &str) -> Self {
        let mut out = Self::default();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("home ") {
                out.home = pos(rest).or(out.home);
            } else if let Some((name, at)) =
                line.strip_prefix("wp ").and_then(|r| r.split_once('\t'))
            {
                if let Some(p) = pos(at) {
                    out.add(name, p);
                }
            }
        }
        out
    }
}
