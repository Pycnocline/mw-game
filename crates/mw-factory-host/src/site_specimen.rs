//! 个体进出站点：窗口核对与落差量用。站点视图实现 [`Specimens`] 并在这里登记。
//! 差量里记的是 `specimen-op:<put|take>:<物品>:<十六进制附加数据>`，重放只靠这条文本与站点状态。

use crate::SiteHost;
use mw_runtime::sites::specimen::{Command, Specimens};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;
use std::sync::Arc;

/// 可取出的个体：物品名、附加数据和站点命令。
type Taken = (&'static str, Vec<u8>, Command);

/// 登记过的个体站点。
#[derive(Clone, Copy)]
pub(crate) struct SpecimenWatch {
    take: fn(&SiteHost, BlockPos, Option<bool>) -> Option<Taken>,
    put: fn(&SiteHost, BlockPos, &str, &[u8]) -> Option<Command>,
    target: &'static str,
}

fn view<V: Specimens + Send + Sync + 'static>(host: &SiteHost, pos: BlockPos) -> Option<Arc<V>> {
    let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
    host.snapshot::<SiteViews<V>>()?.get(&at).cloned()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）可以与背包交换个体。
    pub fn watch_specimens<V: Specimens + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.specimens.push(SpecimenWatch {
            take: |h, p, f| view::<V>(h, p)?.specimen_take(f),
            put: |h, p, i, d| view::<V>(h, p)?.specimen_put(i, d),
            target,
        });
    }

    /// `pos` 处现在能取出的个体：物品名与附加数据。
    pub(crate) fn specimen(
        &self,
        pos: BlockPos,
        female: Option<bool>,
    ) -> Option<(String, Vec<u8>)> {
        self.specimens
            .iter()
            .find_map(|w| (w.take)(self, pos, female))
            .map(|(item, data, _)| (item.to_owned(), data))
    }

    /// 差量文本对应的站点命令；站点现状不符（换了一只、放不下）为 `None`。
    fn specimen_command(&self, pos: BlockPos, spec: &str) -> Option<(&'static str, Command)> {
        let mut parts = spec.splitn(3, ':');
        let (way, item, data) = (parts.next()?, parts.next()?, unhex(parts.next()?)?);
        self.specimens.iter().find_map(|w| {
            let cmd = match way {
                "put" => (w.put)(self, pos, item, &data)?,
                "take" => {
                    let female = Some(item == "bee_queen");
                    let (have, bytes, cmd) = (w.take)(self, pos, female)?;
                    (have == item && bytes == data).then_some(cmd)?
                }
                _ => return None,
            };
            Some((w.target, cmd))
        })
    }

    pub(crate) fn specimen_ready(&self, pos: BlockPos, spec: &str) -> bool {
        self.specimen_command(pos, spec).is_some()
    }

    /// 落一条已核对的个体差量。
    pub(crate) fn apply_specimen(&mut self, pos: BlockPos, spec: &str) -> Result<(), String> {
        let (target, (op, args)) = self
            .specimen_command(pos, spec)
            .ok_or_else(|| format!("{pos:?} 处的个体与差量不符"))?;
        self.command(target, &op, pos, &args).map(drop)
    }
}
