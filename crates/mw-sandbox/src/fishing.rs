//! 钓鱼规则：抛竿后等多久咬钩、能提竿多久。单机和服务端共用这一份。
//!
//! 只用游戏时间；每一竿的随机数由调用方给。

/// 鱼竿的物品标识，写在 items.json。
pub const ROD_ITEM: &str = "fishing_rod";
/// 渔获的物品标识。
pub const CATCH_ITEM: &str = "raw_fish";

/// 咬钩前至少与最多再等的毫秒数。
const WAIT_MIN_MS: u64 = 5_000;
const WAIT_SPREAD_MS: u64 = 10_000;
/// 咬钩后可提竿的时间。
const BITE_MS: u64 = 2_000;

/// 水里的一根线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// 鱼咬钩的游戏时刻（毫秒）。
    pub bite_at_ms: u64,
}

impl Line {
    /// 在 `now_ms` 下钩，`roll` 决定这次等多久。
    pub fn new(roll: u64, now_ms: u64) -> Self {
        Line {
            bite_at_ms: now_ms + WAIT_MIN_MS + roll % WAIT_SPREAD_MS,
        }
    }

    /// 现在提竿能不能钓上来。
    pub fn biting(&self, now_ms: u64) -> bool {
        (self.bite_at_ms..self.bite_at_ms + BITE_MS).contains(&now_ms)
    }

    /// 这一口已经错过。
    pub fn missed(&self, now_ms: u64) -> bool {
        now_ms >= self.bite_at_ms + BITE_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bite_comes_after_a_wait_and_only_lasts_a_moment() {
        let c = Line::new(1234, 1_000);
        assert_eq!(c, Line::new(1234, 1_000));
        assert!((6_000..16_000).contains(&c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms - 1));
        assert!(c.biting(c.bite_at_ms));
        assert!(!c.biting(c.bite_at_ms + BITE_MS));
        assert!(c.missed(c.bite_at_ms + BITE_MS));
    }
}
