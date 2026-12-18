//! 方格下标从零开始。库存注入受整批校验和整数上限约束。
use super::{e, f, u, Unit};
use mw_runtime::sites::parse;
fn add(stock: &mut u64, s: &str) -> Result<(), String> {
    *stock = stock.checked_add(parse(s)?).ok_or("机组存量溢出")?;
    Ok(())
}

impl Unit {
    pub fn create(args: &[&str]) -> Result<Self, String> {
        match args {
            ["fission"] | ["fission", _] => {
                let mut layout = f::Layout::default();
                if let Some(pattern) = args.get(1) {
                    if pattern.len() != 25 {
                        return Err("棋盘需要 25 格".into());
                    }
                    for (cell, symbol) in layout.cells.iter_mut().flatten().zip(pattern.bytes()) {
                        *cell = match symbol {
                            b'.' => f::Cell::Empty,
                            b'R' => f::Cell::Rod,
                            b'S' => f::Cell::Sink,
                            b'M' => f::Cell::Moderator,
                            _ => return Err("未登记的棋盘部件".into()),
                        };
                    }
                }
                Ok(Self::Board(Box::new(f::Core::new(layout))))
            }
            ["enriched", grade, switch] => {
                let tier = parse::<usize>(grade)?;
                if !(1..=e::FUELS.len()).contains(&tier) {
                    return Err("设备档位无效".into());
                }
                let booster = match *switch {
                    "on" => true,
                    "off" => false,
                    _ => return Err("需要 on 或 off".into()),
                };
                Ok(Self::Enriched {
                    reactor: e::Reactor::new(tier - 1, booster),
                    rate: 0,
                    load: 0,
                    limit: e::Limit::Demand,
                })
            }
            ["fusion", tier] => {
                let rank = parse::<u8>(tier)?;
                let gen = u::RINGS
                    .iter()
                    .position(|r| r.tier == rank)
                    .ok_or("环型号不存在")?;
                let recipe = u::Recipe {
                    in_a_ml: 10,
                    in_b_ml: 10,
                    time_ms: 2000,
                    plasma_ml: 10,
                };
                Ok(Self::Ring {
                    ring: u::Ring::new(gen, recipe),
                    turbine: u::PLASMA_TURBINE,
                    supply: 0,
                    feed: [0, 0],
                    plasma: 0,
                    produced: 0,
                })
            }
            _ => Err("请选择设备及型号".into()),
        }
    }
    pub fn edit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        match (op, args, self) {
            ("rod" | "spent", [r, c], Self::Board(core)) => {
                let (row, col) = (parse::<usize>(r)?, parse::<usize>(c)?);
                if row >= 5 || col >= 5 {
                    return Err("棋盘位置越界".into());
                }
                if op == "rod" {
                    if core.layout().cells[row][col] != f::Cell::Empty {
                        return Err("格子尚未腾空".into());
                    }
                    core.load_rod(row, col, f::ROD_LIFE_HALF_MS);
                } else if !core.take_spent(row, col) {
                    return Err("格内没有耗尽的部件".into());
                }
            }
            ("stop", ["on"], Self::Board(core)) => core.set_manual_stop(true),
            ("stop", ["off"], Self::Board(core)) => core.set_manual_stop(false),
            ("supply", [a, b, c, d], Self::Enriched { reactor, .. }) => {
                let t = reactor.tanks_mut();
                add(&mut t.fuel_ul, a)?;
                add(&mut t.coolant_ul, b)?;
                add(&mut t.booster_ul, c)?;
                add(&mut t.waste_room_ul, d)?;
            }
            (
                "load",
                [power, coolant],
                Self::Enriched {
                    load, rate, limit, ..
                },
            ) => {
                *load = parse(power)?;
                *rate = parse(coolant)?;
                // 无负载后将不再预约下一秒，必须在这里清掉此前的限制诊断。
                if *load == 0 {
                    *limit = e::Limit::Demand;
                }
            }
            ("feed", [a, b], Self::Ring { feed, .. }) => {
                add(&mut feed[0], a)?;
                add(&mut feed[1], b)?;
            }
            ("power", [n], Self::Ring { supply, .. }) => *supply = parse(n)?,
            _ => return Err("机组操作或参数无效".into()),
        }
        Ok(())
    }
}
