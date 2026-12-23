//! 服务端执行成功后回给发令者的那一行。

use crate::Cheat;

/// 执行结果。
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    /// 指令照原样生效了（切换类的带着切换后的值）。
    Applied(Cheat),
    /// 世界种子与生成器。
    Seed {
        /// 种子。
        seed: i64,
        /// 生成器版本。
        version: u32,
        /// 预设名。
        preset: String,
    },
    /// 饮食状态：饱食、上限、饱和（千分）、四类营养与多样性。
    Diet([u32; 8]),
    /// 拆掉了几座大环。
    RingCleared(u32),
}

impl Done {
    /// 编成回执里的一行。
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Applied(c) => c.line(),
            Self::Seed {
                seed,
                version,
                preset,
            } => format!("/seed {seed} {version} {preset}"),
            Self::Diet(v) => format!("/diet {}", v.map(|n| n.to_string()).join(" ")),
            Self::RingCleared(n) => format!("/ring cleared {n}"),
        }
    }

    /// [`Done::line`] 的逆；别的回执文字返回 `None`。
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let mut words = line.strip_prefix('/')?.split_ascii_whitespace();
        let name = words.next()?;
        let args: Vec<&str> = words.collect();
        match (name, args.as_slice()) {
            ("seed", [seed, version, preset]) => Some(Self::Seed {
                seed: seed.parse().ok()?,
                version: version.parse().ok()?,
                preset: (*preset).to_owned(),
            }),
            ("diet", [_, ..]) => {
                let v: Vec<u32> = args.iter().map(|a| a.parse().ok()).collect::<Option<_>>()?;
                Some(Self::Diet(v.try_into().ok()?))
            }
            ("ring", ["cleared", n]) => n.parse().ok().map(Self::RingCleared),
            _ => Cheat::parse(name, &args).flatten().map(Self::Applied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_read_back() {
        let all = [
            Done::Applied(Cheat::Speed(3.0)),
            Done::Applied(Cheat::Seed),
            Done::Seed {
                seed: -7,
                version: 2,
                preset: "base:default".into(),
            },
            Done::Diet([20, 20, 5000, 1, 2, 3, 4, 5]),
            Done::RingCleared(2),
        ];
        for d in all {
            assert_eq!(Done::read(&d.line()), Some(d));
        }
        assert_eq!(Done::read("gave stone x1"), None);
    }
}
