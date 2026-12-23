//! 设备之间的连接：端口连终端、端口贴谐罐或工作台、工作台贴箱子。

use crate::net::EssenceNet;
use crate::net_port::PortKind;
use crate::tuning::LINK_RANGE;
use mw_runtime::delta3;
use mw_runtime::sites::parse;
use mw_runtime::BlockPos;

fn adjacent(a: BlockPos, b: BlockPos) -> bool {
    i64::from(a.x).abs_diff(b.x.into())
        + i64::from(a.y).abs_diff(b.y.into())
        + i64::from(a.z).abs_diff(b.z.into())
        == 1
}

impl EssenceNet {
    pub(crate) fn link(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        let [x, y, z] = args else {
            return Err("连线要三个终端坐标".into());
        };
        let to = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        if !self.terminals.contains_key(&to) {
            return Err("那里没有存储终端".into());
        }
        let far = delta3([pos.x, pos.y, pos.z], [to.x, to.y, to.z])
            .iter()
            .any(|d| d.unsigned_abs() > LINK_RANGE as u32);
        if far {
            return Err(format!("超出连线距离（{LINK_RANGE} 格）"));
        }
        if let Some(p) = self.ports.get_mut(&pos) {
            p.link = Some(to);
        } else {
            let b = self.benches.get_mut(&pos).ok_or("此位置没有端口或工作台")?;
            b.link = Some(to);
        }
        Ok(())
    }

    /// `set tank|bench x y z` 把端口贴到相邻的谐罐或工作台上，`none` 拆开。
    pub(crate) fn attach(
        &mut self,
        pos: BlockPos,
        what: &str,
        args: &[&str],
    ) -> Result<(), String> {
        let to = match args {
            ["none"] => None,
            [x, y, z] => Some(BlockPos::new(parse(x)?, parse(y)?, parse(z)?)),
            _ => return Err("接设备要三个坐标或 none".into()),
        };
        let port = self.ports.get_mut(&pos).ok_or("此位置没有端口")?;
        if let Some(t) = to {
            let supply = port.kind == PortKind::Supply;
            match what {
                "tank" if supply => return Err("供给口贴在设备上，不接谐罐".into()),
                "tank" if !self.tanks.contains_key(&t) => return Err("那里没有谐罐".into()),
                "bench" if !supply => return Err("只有供给口能给工作台送料".into()),
                "bench" if !self.benches.contains_key(&t) => return Err("那里没有工作台".into()),
                _ => {}
            }
            if !adjacent(pos, t) {
                return Err("端口要贴着设备".into());
            }
        }
        port.tank = to;
        Ok(())
    }

    /// `set chest x y z` 指定工作台取料出货的相邻箱子，`none` 取消。
    pub(crate) fn chest(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        let to = match args {
            ["none"] => None,
            [x, y, z] => Some(BlockPos::new(parse(x)?, parse(y)?, parse(z)?)),
            _ => return Err("接箱子要三个坐标或 none".into()),
        };
        if to.is_some_and(|c| !adjacent(pos, c)) {
            return Err("工作台要贴着箱子".into());
        }
        self.benches.get_mut(&pos).ok_or("此位置没有工作台")?.chest = to;
        Ok(())
    }
}
