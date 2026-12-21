//! 温室控制器模块：生长加速与收获。数值取自 `mw_crops::bio_cls_module_later`。
//! 施肥模块不在这里：本温室的生长规则本就按需从库存取肥，装它没有任何变化。
use crate::FarmSystem;
use mw_crops::bio_cls_module_later::{
    greenhouse_extra_power_w, growth_pacing_percent, GreenhouseModule, YIELD_BONUS_POINTS,
};

/// 已装入的温室模块。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GhModules {
    /// 生长加速模块个数，至多 2。
    pub growth: u8,
    /// 是否装了收获模块（需要 4 档控制器）。
    pub harvest: bool,
}

impl GhModules {
    pub(super) fn pacing_percent(self) -> u32 {
        growth_pacing_percent(self.growth)
    }
    pub(super) fn yield_bonus(self) -> u32 {
        if self.harvest {
            YIELD_BONUS_POINTS
        } else {
            0
        }
    }
    pub(super) fn power_w(self) -> u32 {
        greenhouse_extra_power_w(self.growth, 0, u8::from(self.harvest))
    }
    /// 档位与上限是否允许这组模块。
    pub(super) fn fits(self, tier: u8) -> bool {
        self.growth <= GreenhouseModule::Growth.max_count() && (!self.harvest || tier >= 4)
    }
}

impl FarmSystem {
    /// `gh_module add|remove growth|harvest`；不属于这里的命令返回 `None`。
    pub(super) fn module_command(&mut self, args: &[&str]) -> Option<Result<(), String>> {
        let ["gh_module", op, kind] = args else {
            return None;
        };
        Some(self.set_module(op, kind))
    }
    fn set_module(&mut self, op: &str, kind: &str) -> Result<(), String> {
        let add = match op {
            "add" => true,
            "remove" => false,
            _ => return Err("模块操作只有 add 与 remove".into()),
        };
        let mut m = self.gh_modules;
        match kind {
            "growth" => {
                m.growth = if add {
                    m.growth.checked_add(1)
                } else {
                    m.growth.checked_sub(1)
                }
                .ok_or("没有这种模块可取")?;
            }
            "harvest" => {
                if m.harvest == add {
                    return Err(if add {
                        "收获模块已装满"
                    } else {
                        "没有这种模块可取"
                    }
                    .into());
                }
                m.harvest = add;
            }
            _ => return Err("未知温室模块".into()),
        }
        if !m.fits(self.house.tier()) {
            return Err("模块超过上限或控制器档位不够".into());
        }
        self.gh_modules = m;
        Ok(())
    }
}
