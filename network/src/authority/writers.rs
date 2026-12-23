//! 服务端内部系统向世界提交命令时用的写者编号，集中登记。
//!
//! 世界按“写者 + 操作号”识别重复命令，每个写者只留最近一段回执，更早的操作号一律退役。
//! 两个系统共用一个编号时，操作号走得快的一方会让另一方的命令全部被当成过期而拒收，
//! 所以每个系统占一个编号。玩家编号从 1 往上分配，这里从最大值往下排。

/// 物理、爆炸、载具与工程单位成批写地形。四者共用 `land_bulk`，操作号取地形修订，不会互相抢先。
pub(super) const WORLD: u64 = u64::MAX;
/// 机器外观写回地形。
pub(super) const FACTORY: u64 = u64::MAX - 1;
/// 吸物箱收走掉落物。
pub(super) const VACUUM: u64 = u64::MAX - 2;
/// 工厂退回的物品落地。
pub(super) const RETURNS: u64 = u64::MAX - 3;
/// 漏斗搬运。
pub(super) const HOPPER: u64 = u64::MAX - 4;
/// 农田生长。
pub(super) const FARM: u64 = u64::MAX - 5;
/// 死亡散落。
pub(super) const DEATH: u64 = u64::MAX - 6;
/// 信号电路给开关件的读数，只进交接日志。
pub(super) const CIRCUIT: u64 = u64::MAX - 7;
/// 爆炸留下的掉落。
pub(super) const BLAST: u64 = u64::MAX - 8;
/// 载具撞碎的掉落。
pub(super) const FLEET: u64 = u64::MAX - 9;
/// 外域货运的发射与到货。
pub(super) const VOYAGE: u64 = u64::MAX - 10;
/// 树叶自然枯萎与失去支撑植物产生的掉落。
pub(super) const LEAVES: u64 = u64::MAX - 11;
/// 畜牧散养家禽产蛋掉落。
pub(super) const HUSBANDRY: u64 = u64::MAX - 12;
/// 砂床的改动与浇铸。
pub(super) const CASTING: u64 = u64::MAX - 13;

#[cfg(test)]
mod tests {
    #[test]
    fn every_system_has_its_own_writer() {
        let all = [
            super::WORLD,
            super::FACTORY,
            super::VACUUM,
            super::RETURNS,
            super::HOPPER,
            super::FARM,
            super::DEATH,
            super::CIRCUIT,
            super::BLAST,
            super::FLEET,
            super::VOYAGE,
            super::LEAVES,
            super::HUSBANDRY,
            super::CASTING,
        ];
        let unique: std::collections::BTreeSet<u64> = all.into_iter().collect();
        assert_eq!(unique.len(), all.len());
    }
}
