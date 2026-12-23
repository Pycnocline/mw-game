//! 站点与出货盘之间的接口。

/// 视图实现它，宿主据此把站点做出的东西搬进出货盘（命令 `unload 物品 件数`）。
pub trait Stocked {
    /// 现在可以交出的物品名（不带 `base:`）与件数，顺序固定。
    fn stock(&self) -> Vec<(String, u64)>;
    /// 还能从玩家背包收几件这种物品（命令 `store 物品 件数`）；默认不收。
    fn accepts(&self, _item: &str) -> u64 {
        0
    }
    /// 站点里还没进出货盘的物品：方块拆掉时随盘里的东西一起掉出来。
    fn held(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
}
