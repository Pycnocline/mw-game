# tools-utility-blocks-later 分片

实用方块后期组的 8 个条目（方块 6、流体 1、物品 1）。规则见 `mw_items::tools_utility_blocks_later`，测试见 `crates/mw-items/tests/tools_utility_blocks_later.rs`。

## 字段表

| 条目 | 档 | 字段 |
| --- | --- | --- |
| `base:safe` | 2 | `class` claims；`slots` 27；`built_in_lock` 真；`automation_modes`：只进、只出、禁自动化；`open_by`：所有者与队伍成员 |
| `base:desk_bell` | 0 | `on_press`：声响与短脉冲；`used_at`：宝库与基地门口 |
| `base:fluid_gauge` | 1 | `mount` 贴在罐旁的墙板；`shows` 存量与流向；`read_only` 真 |
| `base:heal_pad` | 3 | 站上去缓慢恢复血量，`powered` 真（按电量）；`interrupted_by` 被攻击；`changes_combat_values` 假 |
| `base:lift_pad` | 1 | 同一纵列，`max_span` 32；跳跃上行，潜行下行；瞬间到达 |
| `base:glider` | 1 | 手持展开；`fall_per_second` 2；`forward_per_second` 8（格） |
| `base:sponge` | 0 | 吸水源块，`radius` 4；吸满变湿海绵，在熔炉烘干复用；施工排水用 |
| `base:bounce_pad` | 1 | 免坠落伤害，`bounce_height` 6；潜行穿过；不改变水平速度 |

没有 `provisional` 条目：说明列没有“暂定”或“提议”字样（“补充”只表示来源）。没有配方：说明列未给出任何配方。

## 实现取舍

- 保险箱：默认禁自动化；只有所有者能改档位（说明列只写“所有者与队伍成员可开”）。
- 升降台：从当前高度取该方向上最近的一块，相隔不超过 32 格（含 32）才到达。
- 滑翔翼：速度按毫格每秒算，随调用方给的每秒刻数换算成每刻位移，整数向下取整。
- 海绵：半径按欧氏距离理解；吸水按由近到远、同距按 (y, x, z) 顺序，吸满即变湿。
- 弹跳垫：潜行时穿过，视为不触发弹跳与免伤（说明列只写“潜行穿过”）。

## 待设计（说明列未给出，不编造）

- 门铃的脉冲长度、声音；保险箱与门铃的配方、硬度。
- 疗养垫的恢复速率与耗电，被攻击后多久可再次恢复。
- 海绵的吸满水量、湿海绵的标识（未在登记册里）与熔炉烘干的耗时；吸水半径是球形还是方形。
- 液位显示板相邻罐的判定范围（几面）与流向的采样窗口。
- 升降台落点高度的偏移（站在目标块上方），及相隔判定在多块之间是否可跨过中间块。
- 滑翔翼的耐久、展开所需的最小下落距离、配方。
- 所有条目的配方（`fields.recipes`）与机器 id。
