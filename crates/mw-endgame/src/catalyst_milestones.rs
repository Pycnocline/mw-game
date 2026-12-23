//! 催化熔炉的里程碑与节点（暂定数值）：长期开一座熔炉攒点数，点数换这一座自己的加成。
//!
//! 三条轨道各三级，每过一级给 1 点，共 9 点；节点每个 2 点，可随时换。
//! 批数和累计喂入的催化液从熔炉账本读，满汇聚时长由这里记。

/// 批数的三级。
pub const BATCH_STEPS: [u64; 3] = [100, 1_000, 10_000];
/// 累计喂入催化液的三级，毫升。
pub const FED_STEPS: [u64; 3] = [100_000, 1_000_000, 10_000_000];
/// 满汇聚开工时长的三级，毫秒（1、5、20 小时）。
pub const FULL_STEPS: [u64; 3] = [3_600_000, 18_000_000, 72_000_000];
/// 一个节点的点数。
pub const NODE_COST: u32 = 2;

/// 可点的节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// 汇聚度攒得快一倍。
    Build,
    /// 停机 10 分钟内汇聚度不掉。
    Hold,
    /// 加工功率少一成。
    Power,
    /// 每批催化液与残液都少一成。
    Thrift,
    /// 每批时长少两成。
    Fast,
}

impl Node {
    pub const ALL: [Node; 5] = [
        Node::Build,
        Node::Hold,
        Node::Power,
        Node::Thrift,
        Node::Fast,
    ];

    /// 稳定键，页面按钮和语言条目用。
    pub fn key(self) -> &'static str {
        match self {
            Node::Build => "build",
            Node::Hold => "hold",
            Node::Power => "power",
            Node::Thrift => "thrift",
            Node::Fast => "fast",
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// 一座熔炉点了哪些节点、满汇聚开过多久。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nodes {
    pub picked: u8,
    pub full_ms: u64,
}

impl Nodes {
    pub fn has(&self, node: Node) -> bool {
        self.picked & node.bit() != 0
    }

    pub fn spent(&self) -> u32 {
        self.picked.count_ones() * NODE_COST
    }

    /// 已得的点数。
    pub fn earned(&self, batches: u64, fed_ml: u64) -> u32 {
        let passed = |v: u64, steps: &[u64; 3]| steps.iter().filter(|&&s| v >= s).count() as u32;
        passed(batches, &BATCH_STEPS)
            + passed(fed_ml, &FED_STEPS)
            + passed(self.full_ms, &FULL_STEPS)
    }

    /// 点上或退掉一个节点；点数不够时不动并返回假。
    pub fn toggle(&mut self, node: Node, batches: u64, fed_ml: u64) -> bool {
        if !self.has(node) && self.earned(batches, fed_ml) < self.spent() + NODE_COST {
            return false;
        }
        self.picked ^= node.bit();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_points_buy_one_node_and_dropping_it_refunds_them() {
        let mut n = Nodes::default();
        assert!(!n.toggle(Node::Fast, 100, 0));
        // 100 批 1 点，喂入 10 万毫升 1 点。
        assert_eq!(n.earned(100, 100_000), 2);
        assert!(n.toggle(Node::Fast, 100, 100_000));
        assert!(!n.toggle(Node::Hold, 100, 100_000));
        assert!(n.toggle(Node::Fast, 100, 100_000));
        assert_eq!(n.spent(), 0);
    }
}
