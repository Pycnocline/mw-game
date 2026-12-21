//! 链路和领域输入，数字溢出和通行失败不扣账。
use super::*;
use mw_gates::{address_text, allocate_address, check_clearance, dial, Accept, Clearance};
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "坐标、数量或编号无效".into())
}
fn flag(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("开关应为 0 或 1".into()),
    }
}

impl Gates {
    pub(super) fn execute(
        &mut self,
        player: u64,
        now: u64,
        bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(bytes)
            .map_err(|_| "门命令格式无效")?
            .split_ascii_whitespace()
            .collect();
        match args.as_slice() {
            ["gate", level, label] if label.len() <= 80 => {
                let required = num(level)?;
                let address =
                    allocate_address(self.seed as i64, self.view.destinations.len() as u64);
                self.book
                    .add(address, label)
                    .map_err(|e| format!("地址簿拒绝 {e:?}"))?;
                self.view.destinations.push((address, required));
                Ok(address_text(address).into_bytes())
            }
            ["supply", energy, count, capacity] => {
                let e = self
                    .view
                    .energy
                    .checked_add(num(energy)?)
                    .ok_or("门能量溢出")?;
                let ends = &mut self.view.ends;
                let n = ends
                    .sender_stock
                    .checked_add(num(count)?)
                    .ok_or("发送数量溢出")?;
                n.checked_add(ends.in_transit).ok_or("需保留退货空间")?;
                let room = ends
                    .receiver_free
                    .checked_add(num(capacity)?)
                    .ok_or("接收容量溢出")?;
                room.checked_add(ends.receiver_stock)
                    .ok_or("接收总量溢出")?;
                self.view.energy = e;
                ends.sender_stock = n;
                ends.receiver_free = room;
                Ok(vec![])
            }
            ["dial", id, dist] => {
                let (address, _) = self
                    .view
                    .destinations
                    .get(num::<usize>(id)?)
                    .ok_or("未知门地址")?;
                if self
                    .link
                    .as_ref()
                    .is_some_and(|l| l.phase() != LinkPhase::Closed)
                {
                    return Err("链路已占用".into());
                }
                let rules = Rules::default();
                self.link = Some(
                    dial(
                        &rules,
                        &mut self.view.energy,
                        &self.book,
                        *address,
                        num(dist)?,
                        now,
                    )
                    .map_err(|e| format!("拨号失败 {e:?}"))?,
                );
                self.due = now.checked_add(rules.dial_ms);
                self.last_phase = Some(LinkPhase::Dialing);
                Ok(vec![])
            }
            ["accept", people, cargo] => {
                let accept = Accept {
                    people: flag(people)?,
                    cargo: flag(cargo)?,
                };
                self.link.as_mut().ok_or("没有链路")?.set_accept(accept);
                Ok(vec![])
            }
            ["close"] => {
                self.link
                    .as_mut()
                    .ok_or("没有链路")?
                    .close(&mut self.view.ends)?;
                self.due = None;
                self.sig_at = Some(now + 1);
                Ok(vec![])
            }
            ["entrance"] => Ok(self.activate_entrance()),
            ["pass", level] => {
                let l = self
                    .link
                    .as_ref()
                    .filter(|l| l.allows_people())
                    .ok_or("通行门未开放")?;
                let (_, min) = self
                    .view
                    .destinations
                    .iter()
                    .find(|(a, _)| *a == l.target())
                    .ok_or("未知地址")?;
                check_clearance(num(level)?, Clearance(*min)).map_err(|_| "区域通行等级不足")?;
                self.view.passages.insert(player, l.target());
                Ok(address_text(l.target()).into_bytes())
            }
            ["trial", z, qty] => {
                let zone = num(z)?;
                let n = num(qty)?;
                let t = Trial::for_zone(zone).ok_or("未知试炼")?;
                if n == 0
                    || zone > 1
                        && !self
                            .view
                            .trials
                            .get(&(zone - 1))
                            .is_some_and(|(p, _)| p.unlocked)
                {
                    return Err("数量为零或前一区域尚未解封".into());
                }
                let expiry = now.checked_add(t.window_ms).ok_or("窗口越界")?;
                let unlocked = self.view.trials.get(&zone).is_some_and(|(p, _)| p.unlocked);
                let progress = self.update_trial(zone, now, n)?;
                self.expiry.insert((expiry, zone));
                if !unlocked && progress.unlocked {
                    self.unlocked.insert(zone);
                    self.notify = Some(now + 1);
                }
                Ok(progress.remaining.to_le_bytes().to_vec())
            }
            _ => Err("未知门命令".into()),
        }
    }
}
