//! 蜂后代与个体物品的往返：从蜂箱站点取进玩家背包，或把背包里的个体放回去。
use crate::game::VoxelGame;
use mw_items::PlayerInv;
use mw_mod_husbandry::{bee_from_item, bee_item, APIARY_SITES_ID};
use mw_packs::LAB_ID;
use mw_world::BlockPos;

fn role(female: bool) -> &'static str {
    if female {
        "queen"
    } else {
        "drone"
    }
}

impl VoxelGame {
    /// 从 `pos` 处蜂箱取一只雌蜂或雄蜂后代进背包。背包没有空格时不动蜂箱。
    pub fn apiary_take_bee(
        &mut self,
        pos: BlockPos,
        female: bool,
        inv: &mut PlayerInv,
    ) -> Result<(), String> {
        if inv.inv.slots().iter().all(Option::is_some) {
            return Err("背包已满".into());
        }
        let cmd = format!("take {}", role(female));
        let bytes = self.site_command(APIARY_SITES_ID, "bees", pos, &cmd)?;
        let stack = bee_item(self.items(), female, &bytes)?;
        match inv.give(self.items(), stack) {
            None => Ok(()),
            Some(_) => Err("背包放不下".into()),
        }
    }

    /// 把背包第 `slot` 格的一只蜂个体放回 `pos` 处蜂箱。蜂箱拒收时背包不变。
    pub fn apiary_put_bee(
        &mut self,
        pos: BlockPos,
        slot: usize,
        inv: &mut PlayerInv,
    ) -> Result<(), String> {
        let stack = inv.inv.get(slot).ok_or("该格为空")?;
        let (female, genome) = bee_from_item(self.items(), stack)?;
        let cmd = format!("put {} {genome}", role(female));
        self.site_command(APIARY_SITES_ID, "bees", pos, &cmd)?;
        inv.inv.take_from(slot, 1);
        Ok(())
    }

    /// 把背包里第一只蜂王（`female`）或雄蜂放进 `pos` 处基因实验室。
    pub fn lab_put_bee(
        &mut self,
        pos: BlockPos,
        female: bool,
        inv: &mut PlayerInv,
    ) -> Result<(), String> {
        let found = (0..inv.inv.len()).find_map(|slot| {
            let (f, genome) = bee_from_item(self.items(), inv.inv.get(slot)?).ok()?;
            (f == female).then_some((slot, genome))
        });
        let (slot, genome) = found.ok_or("背包里没有这种蜂")?;
        let cmd = format!("{} {genome}", role(female));
        self.site_command(LAB_ID, "load", pos, &cmd)?;
        inv.inv.take_from(slot, 1);
        Ok(())
    }

    /// 从基因实验室取出第一只个体进背包。背包没有空格时不动实验室。
    pub fn lab_take_bee(&mut self, pos: BlockPos, inv: &mut PlayerInv) -> Result<(), String> {
        if inv.inv.slots().iter().all(Option::is_some) {
            return Err("背包已满".into());
        }
        let bytes = self.site_command(LAB_ID, "eject", pos, "")?;
        let (&female, genome) = bytes.split_first().ok_or("实验室没有返回个体")?;
        let stack = bee_item(self.items(), female == 1, genome)?;
        match inv.give(self.items(), stack) {
            None => Ok(()),
            Some(_) => Err("背包放不下".into()),
        }
    }
}
