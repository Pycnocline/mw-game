# bio-cls-comb-later 分片

十七种后期蜂种的蜂巢：霜晶、沼泽、洞穴三种野外蜂巢，以及甜蜜、乳白、蜡质、果香、谷籽、腐熟、骨质、油润、酒香、琥珀、蚕丝、赤彩、黄彩、蓝彩十四种突变蜂巢，共 17 项。规则见 `mw_crops::bio_cls_comb_later`。

## 字段表

| 字段 | 含义 |
| --- | --- |
| `fields.class`、`fields.role` | 均为 `comb` |
| `fields.dominance` | 显隐性：`dominant` 或 `recessive` |
| `fields.center` | 品种气候中心：`temp` 0 寒、1 凉、2 温、3 暖、4 炽；`humid` 0 干、1 常、2 湿 |
| `fields.comb_milli`、`propolis_milli` | 每个蜂箱周期的基础产出，千分件；蜂胶只有洞穴蜂巢有 |
| `fields.origin` | `kind: wild` 为野外得到（`source` 为野蜂巢名），不靠突变；`kind: mutation` 给 `parents` 与 `chance_bp`（万分点） |
| `fields.conds` | 突变附加条件：`humid_at_least`；`near` 与 `radius`（近旁方块）；`tank_has`、`parts`、`consumed`（储罐流体，突变时消耗） |
| `fields.recipes` | 离心：`inputs`、`outputs` 为 `[物品, 数量]`，`unit: quarter` 表示数量以 1/4 份计，`machine` 为所需机器 |

亲本写法：蜂种产物蜂巢用蜂巢标识；基础蜂种“原野”“林荫”“花蜜”写中文名。同一亲本组合（果蜂×籽蜂的三种彩蜂）按表序依次判定。

登记册说明列没有“暂定”或“提议”字样，所有条目 `provisional: false`。

## 待设计

- 离心耗时：未给。
- 离心机器 `base:centrifuge_t1` 取自设计文档的循环表，不是登记册说明列。
- 基础蜂种“原野”“林荫”“花蜜”的蜂种标识：规则里按名称匹配，接线时需替换为蜂种标识。
- 寒地、湿地、深层野蜂巢的出现区域与气候窗口：属野生蜂巢条目，不在本分片。
- 概率“1,200”等按设计文档的万分点解读；高于 10,000 的情形没有出现。
- 酒香蜂巢的储罐乙醇“1 份”按 4 个 1/4 份计；储罐接入方式由接线层处理。
- 彩蜂的颜色花方块（`base:flower_red`、`base:flower_yellow`、`base:flower_blue`）取自已登记的花卉标识。
