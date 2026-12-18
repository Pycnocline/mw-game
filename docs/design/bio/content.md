# 生物 · 详细内容清单

**状态**　提案，待维护者确认。关联任务 #162。本篇是 `docs/design/bio/` 各篇的内容清单：把设计篇里出现的每一种作物、品种、设备、耗材和菜品落成可登记的条目，并补上设计篇隐含但漏写的必需内容。全部为我们自拟的名称，数值沿用各篇的暂定值，未写明处标“暂定”。

## 与本目录各篇的对应

| 篇 | 对应章节 |
| --- | --- |
| `breeding-genome` | 蜂群个体与蜂巢、林木、蜂箱与繁育设备、田间与种植设备（农场管理器） |
| `genetics-lab` | 基因实验室与批量培育、装饰与功能方块（花卉） |
| `gene-industry` | 基因实验室与批量培育、蜂箱与繁育设备（工业蜂场） |
| `themed-species` | 基质作物、含矿蜂巢 |
| `breeding-readout` | 规则数据项（图鉴）、气候探针 |
| `crop-crossing` | 作物植株、种子、田间与种植设备 |
| `wild-flora` | 野生植物与野外来源、早期材料 |
| `garden-and-dishes` | 食材、菜品、厨房与炊具 |
| `kitchen-network` | 厨房与炊具 |
| `diet-variety`、`nutrient-groups`、`hunger-pacing` | 规则数据项 |
| `culture-vat` | 培养与发酵、生物产物与耗材 |
| `greenhouse-array` | 温室阵列 |
| `creature-yield` | 饲养栏与生物模拟、食材与饲料 |

## 标识约定

- 全部为 `base:<小写下划线名>`，每个 id 全局唯一。已登记的标识原样沿用：`base:log`、`base:leaves`、`base:planks`、`base:water`、`base:dirt`、`base:grass`、`base:chest`、`base:tank`、`base:glass`、`base:ore_<金属>`、`base:specialty_frost_moss`、`base:specialty_resin_vine`。
- 档位后缀沿用 `_t0` 至 `_t9`：只有供能设备和大型结构带后缀，数字是最低能级；手工台、炊具、容器、作物和耗材不带后缀。多档同族设备共用前缀，例如 `base:greenhouse_t3`、`base:greenhouse_t4`。
- 作物族：`base:crop_<键>`（植株）、`base:seed_<键>`（种子）、`base:produce_<键>`（收获物）；基质作物键为 `ore_<金属键>`。金属键为 iron、copper、tin、lead、zinc、nickel、gold。
- 蜂群品种不占物品 id，只有母蜂、雄蜂、蜂王三种个体物品；蜂巢为 `base:comb_<品种键>`，含矿品种为 `base:comb_ore_<金属键>`。
- 菜品 `base:dish_<模板>_<食材键>[_<配料键>]`；花与染料 `base:flower_<色相键>`、`base:dye_<色相键>`；菌种 `base:strain_<键>`；炊具 `base:cookware_<键>`。
- 流体用 `base:fluid_<名>`，水沿用 `base:water`。

## 档位含义

档位列写最早可得的能级，范围 0 至 7，与[决策 0004](../../decisions/0004-progression.md) 的能级一致：0 为手工与无需供电，1 为首批电力设备，2 至 3 为稳定生产，4 至 5 为规模供应。`—` 表示数据条目，不按能级解锁。


## 1. 作物植株

每种作物一行，id 为 `base:crop_<键>`；基质作物为 `base:crop_ore_<金属键>`。温度、湿度窗口用“中心±容差”记，档位列为最早可得的能级。阶段数与每阶段毫秒数是长势 0 时的基础值，实际时长按长势公式换算，全部为暂定值，实现时由数据表校准。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:crop_wheat` | 麦（作物） | 0 | 谷物作物；温度 温±1（凉至暖），湿度 常±1；4×60,000 毫秒；基础 1,500 千分件；暂定 | crop-crossing |
| `base:crop_rye` | 黑麦（作物） | 0 | 谷物作物；温度 凉±1（寒至温），湿度 干±1（干至常）；4×60,000 毫秒；基础 1,300 千分件；暂定 | crop-crossing |
| `base:crop_rice` | 稻（作物） | 0 | 谷物作物；温度 暖±1（温至炽），湿度 湿±0；4×66,000 毫秒；基础 1,800 千分件；暂定 | crop-crossing |
| `base:crop_maize` | 玉米（作物） | 0 | 谷物作物；温度 暖±1（温至炽），湿度 常±1；4×60,000 毫秒；基础 1,600 千分件；暂定 | crop-crossing |
| `base:crop_carrot` | 胡萝卜（作物） | 0 | 蔬果作物；温度 凉±1（寒至温），湿度 常±1；3×60,000 毫秒；基础 1,400 千分件；暂定 | crop-crossing |
| `base:crop_cabbage` | 甘蓝（作物） | 0 | 蔬果作物；温度 寒±1（寒至凉），湿度 常±1；4×54,000 毫秒；基础 1,500 千分件；暂定 | crop-crossing |
| `base:crop_potato` | 薯（作物） | 0 | 蔬果作物；温度 凉±1（寒至温），湿度 常±1；4×60,000 毫秒；基础 1,700 千分件；暂定 | crop-crossing |
| `base:crop_bean` | 豆（作物） | 0 | 蔬果作物；温度 温±1（凉至暖），湿度 常±0；3×60,000 毫秒；基础 1,200 千分件；暂定 | crop-crossing |
| `base:crop_pumpkin` | 南瓜（作物） | 0 | 蔬果作物；温度 温±1（凉至暖），湿度 常±1；5×60,000 毫秒；基础 1,000 千分件；暂定 | crop-crossing |
| `base:crop_tomato` | 番茄（作物） | 0 | 蔬果作物；温度 暖±1（温至炽），湿度 常±1；4×60,000 毫秒；基础 1,500 千分件；暂定 | crop-crossing |
| `base:crop_chili` | 辣椒（作物） | 0 | 蔬果作物；温度 炽±1（暖至炽），湿度 干±1（干至常）；4×60,000 毫秒；基础 1,100 千分件；暂定 | crop-crossing |
| `base:crop_melon` | 甜瓜（作物） | 0 | 蔬果作物；温度 炽±1（暖至炽），湿度 常±1；5×60,000 毫秒；基础 1,000 千分件；暂定 | crop-crossing |
| `base:crop_berry` | 浆果（作物） | 0 | 蔬果作物；温度 温±1（凉至暖），湿度 湿±1（常至湿）；3×50,000 毫秒；基础 1,500 千分件；暂定 | crop-crossing |
| `base:crop_ore_iron` | 赤铁穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_iron；基础 600 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_copper` | 赤铜穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_copper；基础 550 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_tin` | 白锡穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_tin；基础 550 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_lead` | 青铅穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_lead；基础 500 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_zinc` | 锌白穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_zinc；基础 500 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_nickel` | 镍灰穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_nickel；基础 450 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_ore_gold` | 金黄穗（基质作物） | 0 | 基质作物：正下方第二格需放同种矿块 base:ore_gold；基础 300 千分件，每次收获至多 1 碎粉；暂定 | themed-species、crop-crossing |
| `base:crop_fiber` | 纤维草（作物） | 0 | 纤维作物；温度 温±2，湿度 常±1；产纤维；野生品系移栽后可杂交 | wild-flora |

## 2. 种子

id 规则 `base:seed_<键>`，与植株一一对应；种子袋携带三项数值性状与品种，性状放在物品数据里，不拆成多个 id。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:seed_wheat` | 麦种子 | 0 | 麦的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_rye` | 黑麦种子 | 0 | 黑麦的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_rice` | 稻种子 | 0 | 稻的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_maize` | 玉米种子 | 0 | 玉米的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_carrot` | 胡萝卜种子 | 0 | 胡萝卜的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_cabbage` | 甘蓝种子 | 0 | 甘蓝的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_potato` | 薯种子 | 0 | 薯的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_bean` | 豆种子 | 0 | 豆的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_pumpkin` | 南瓜种子 | 0 | 南瓜的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_tomato` | 番茄种子 | 0 | 番茄的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_chili` | 辣椒种子 | 0 | 辣椒的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_melon` | 甜瓜种子 | 0 | 甜瓜的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_berry` | 浆果种子 | 0 | 浆果的种子袋；袋上直接显示长势、结实、抗性三项性状（0–15） | crop-crossing |
| `base:seed_ore_iron` | 赤铁穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_copper` | 赤铜穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_tin` | 白锡穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_lead` | 青铅穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_zinc` | 锌白穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_nickel` | 镍灰穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_ore_gold` | 金黄穗种子 | 2 | 基质作物种子；来源为野生菜园或杂交突变 | themed-species |
| `base:seed_fiber` | 纤维草种子 | 0 | 纤维草的种子袋，割草时偶得 | wild-flora |
| `base:seed_bag_wild` | 野生种子袋 | 0 | 野生菜园采摘所得，性状固定为长势 2、结实 2、抗性 2；打开后按区域作物表确定作物种类 | garden-and-dishes、wild-flora |

## 3. 作物收获物

食用作物收获后的食材，id 为 `base:produce_<键>`。谷物另可加工成粉，见食材一节。基质作物收获的是碎粉，纤维草收获的是纤维，归矿物类与生物产物，不在此重复。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:produce_wheat` | 麦 | 0 | 谷物食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_rye` | 黑麦 | 0 | 谷物食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_rice` | 稻 | 0 | 谷物食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_maize` | 玉米 | 0 | 谷物食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_carrot` | 胡萝卜 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |
| `base:produce_cabbage` | 甘蓝 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |
| `base:produce_potato` | 薯 | 0 | 蔬果食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_bean` | 豆 | 0 | 蔬果食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_pumpkin` | 南瓜 | 0 | 蔬果食材，饱足值 2；收获物 | garden-and-dishes |
| `base:produce_tomato` | 番茄 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |
| `base:produce_chili` | 辣椒 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |
| `base:produce_melon` | 甜瓜 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |
| `base:produce_berry` | 浆果 | 0 | 蔬果食材，饱足值 1；收获物 | garden-and-dishes |

## 4. 林木

五种树种，其中原生木沿用已登记标识。新树种 id 为 `base:sapling_<种>`、`base:log_<种>`、`base:leaves_<种>`；其余树种的木板、台阶等衍生形态由形态模板按材质生成，不在此逐行列出。基因位首版为品种、生长、结果、材积、耐温。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:sapling` | 原生木树苗 | 0 | 原生木树苗，携带五个基因位（品种、生长、结果、材积、耐温）；原生木原木与树叶沿用现有 base:log、base:leaves | breeding-genome |
| `base:sapling_resin` | 树脂树树苗 | 0 | 树脂树树苗；暖至炽的湿润区；用刮刀取树脂；耐温 暖±1；主要产出：树脂 | breeding-genome、wild-flora |
| `base:sapling_fruit` | 果木树苗 | 0 | 果木树苗；凉至暖；结果性状高时每次收获野果；耐温 温±1；主要产出：野果 | breeding-genome |
| `base:sapling_frost` | 寒杉树苗 | 0 | 寒杉树苗；寒至凉；耐寒，材积大；耐温 寒±1；主要产出：木材 | breeding-genome |
| `base:sapling_palm` | 暖榈树苗 | 0 | 暖榈树苗；暖至炽；叶可割纤维；耐温 暖±1；主要产出：纤维 | breeding-genome |
| `base:log_resin` | 树脂树原木 | 0 | 树脂树的原木，可加工为木板与燃料 | breeding-genome |
| `base:leaves_resin` | 树脂树树叶 | 0 | 树脂树的树叶；被授粉后下次收获掉落混合树苗 | breeding-genome |
| `base:log_fruit` | 果木原木 | 0 | 果木的原木，可加工为木板与燃料 | breeding-genome |
| `base:leaves_fruit` | 果木树叶 | 0 | 果木的树叶；被授粉后下次收获掉落混合树苗 | breeding-genome |
| `base:log_frost` | 寒杉原木 | 0 | 寒杉的原木，可加工为木板与燃料 | breeding-genome |
| `base:leaves_frost` | 寒杉树叶 | 0 | 寒杉的树叶；被授粉后下次收获掉落混合树苗 | breeding-genome |
| `base:log_palm` | 暖榈原木 | 0 | 暖榈的原木，可加工为木板与燃料 | breeding-genome |
| `base:leaves_palm` | 暖榈树叶 | 0 | 暖榈的树叶；被授粉后下次收获掉落混合树苗 | breeding-genome |
| `base:planks_resin` | 树脂木板 | 0 | 树脂树原木加工所得，略带防潮；其余新树种木板沿用 base:planks 形态模板按材质生成 | breeding-genome |

## 5. 蜂群个体与蜂巢

蜂群品种由数据表定义，品种不单独占物品 id：个体只有母蜂、雄蜂、蜂王三种物品，品种、工效、寿命、繁殖、耐温、耐湿写在个体数据里。蜂巢按品种一行，id 为 `base:comb_<品种键>`，含矿品种为 `base:comb_ore_<金属键>`。含矿品种共 7 个，品种名为金属名加“息”，例如赤铁息。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:bee_princess` | 母蜂 | 0 | 蜂群个体：携带六个基因位，与雄蜂合成蜂王；寿命归零时产下 | breeding-genome |
| `base:bee_drone` | 雄蜂 | 0 | 蜂群个体：六个基因位，一份等位来自蜂王，一份来自父本 | breeding-genome |
| `base:bee_queen` | 蜂王 | 0 | 工作中的蜂群个体，放入蜂箱后按周期产出蜂巢 | breeding-genome |
| `base:comb_field` | 原野蜂巢 | 0 | 原野品种产物（中心温湿 温/常）；原野蜂巢，基础 400；野外可得；离心后得蜂蜜、蜂蜡等 | breeding-genome |
| `base:comb_shade` | 林荫蜂巢 | 0 | 林荫品种产物（中心温湿 凉/湿）；林荫蜂巢，基础 350；野外可得；离心后得蜂蜜、蜂蜡等 | breeding-genome |
| `base:comb_nectar` | 花蜜蜂巢 | 0 | 花蜜品种产物（中心温湿 暖/常）；花蜜蜂巢 300 与蜂胶 100；由原野与林荫突变得到，隐性；离心后得蜂蜜、蜂蜡等 | breeding-genome |
| `base:comb_ore_iron` | 赤铁息蜂巢 | 2 | 含矿品种“赤铁息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_copper` | 赤铜息蜂巢 | 2 | 含矿品种“赤铜息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_tin` | 白锡息蜂巢 | 2 | 含矿品种“白锡息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_lead` | 青铅息蜂巢 | 2 | 含矿品种“青铅息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_zinc` | 锌白息蜂巢 | 2 | 含矿品种“锌白息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_nickel` | 镍灰息蜂巢 | 2 | 含矿品种“镍灰息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |
| `base:comb_ore_gold` | 金黄息蜂巢 | 2 | 含矿品种“金黄息”的蜂巢（基础约 500 千分件）；离心得 1 碎粉与尾砂；每蜂箱每周期至多 1 碎粉 | themed-species |

## 6. 野生植物与野外来源

首件路径依赖这些野外方块与生物，每个起始区域至少有浆果丛、纤维草，以及树脂来源或蜂巢之一。野生来源需要在世界生成的调色表中登记，登记方式见交界备注。野生家畜是实体，id 前缀沿用 `base:`，作为实体类型登记。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:wild_berry_bush` | 野生浆果丛 | 0 | 野外浆果丛，每次采 3 个浆果，采后 10 分钟再结果；可用移栽铲挖回 | wild-flora |
| `base:wild_fiber_grass` | 野生纤维草 | 0 | 每次割 2 份纤维，偶得种子，15 分钟长回 | wild-flora |
| `base:specialty_resin_vine` | 树脂藤 | 0 | 沿用现有标识：暖至炽湿润区的野生树脂来源，用刮刀每次取 1/2 份树脂，20 分钟渗出；设计篇称“树脂树”，建议统一为本名 | wild-flora |
| `base:specialty_frost_moss` | 霜苔 | 0 | 沿用现有标识：寒至凉带的野生苔，采得霜苔束，用作早期保温填料与发酵辅料；暂定用途 | wild-flora |
| `base:wild_garden` | 野生菜园 | 0 | 野外世界方块，采摘得 3 包野生种子，每包按所在区域作物表等权抽取 | garden-and-dishes、wild-flora |
| `base:wild_hive` | 野生蜂巢 | 0 | 野外世界方块，采集得 1 只母蜂和若干只雄蜂，品种按区域气候取原野或林荫 | breeding-genome |
| `base:wild_fruit_tree` | 野生果木 | 0 | 野外成树，掉落野果与树苗；果木品种的野生来源 | breeding-genome、wild-flora |
| `base:wild_herd_dairy` | 野生乳畜 | 0 | 野外家畜：被圈入饲养栏后成为乳畜成年个体 | creature-yield |
| `base:wild_herd_fleece` | 野生绒畜 | 0 | 野外家畜：圈养后产绒毛 | creature-yield |
| `base:wild_herd_fowl` | 野生羽禽 | 0 | 野外家畜：圈养后产鸡蛋 | creature-yield |

## 7. 田间与种植设备

露天农田与自动农场所需的方块和设备。档位列是最低能级；带 `_tN` 后缀的为供能设备。气候调节罩的数量与方向是对设计篇“气候调节设备”的具体化，待维护者确认。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:crop_stick` | 作物架（单） | 0 | 木杆架，种一株作物；已有作物时开始阶段计时 | crop-crossing |
| `base:crop_stick_double` | 作物架（双） | 0 | 留空用于杂交；相邻至少 2 株成熟作物时每 30 秒检查一次杂交 | crop-crossing |
| `base:farmland` | 农田 | 0 | 带养分库存（上限 100 点）的耕地；4 格内有水源才算湿润 | crop-crossing |
| `base:tender_t1` | 照料器 | 1 | 半径 4 格内补水补肥，从相连储罐和箱子取料，养分低于 25 时补 1/4 份肥料；功率每秒 2 | crop-crossing |
| `base:composter` | 堆肥桶 | 0 | 把生物质转成肥料的手工容器；设计篇隐含但未写明的肥料来源，补充项 | crop-crossing |
| `base:farm_manager_t2` | 农场管理器 | 2 | 配合边框组成 5 至 15 格边长的矩形农区，自动补种与收获，消耗肥料与水 | breeding-genome |
| `base:farm_frame` | 农区边框 | 2 | 划定农场管理器的农区边界 | breeding-genome |
| `base:climate_hood_temp_up_t2` | 升温罩 | 2 | 把范围内温度带整体上调一档；补充项，设计篇只提到“气候调节设备” | breeding-genome |
| `base:climate_hood_temp_down_t2` | 降温罩 | 2 | 把范围内温度带整体下调一档 | breeding-genome |
| `base:climate_hood_humid_up_t2` | 增湿罩 | 2 | 把范围内湿度带上调一档 | breeding-genome |
| `base:climate_hood_humid_down_t2` | 减湿罩 | 2 | 把范围内湿度带下调一档 | breeding-genome |
| `base:climate_probe` | 气候探针 | 0 | 手持方块：显示所在格的温度带与湿度带，供判断环境窗口；补充项 | breeding-readout |

## 8. 温室阵列

多方块结构：控制器、外壳、种植槽、物品与流体口、能量口与气候模块。群组模拟不在世界中放置作物方块。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:greenhouse_t3` | 温室控制器（一级） | 3 | 温室阵列的控制器，支持 8 个种植槽，基础功率每秒 32 | greenhouse-array |
| `base:greenhouse_t4` | 温室控制器（二级） | 4 | 支持 32 个种植槽，气候平移最多两档 | greenhouse-array |
| `base:greenhouse_shell` | 温室外壳 | 3 | 玻璃外壳方块，与控制器围成结构；等级由控制器决定 | greenhouse-array |
| `base:greenhouse_slot` | 种植槽 | 3 | 每槽一种作物，最多 64 株，性状必须相同；有作物时另加每秒 2 功率 | greenhouse-array |
| `base:greenhouse_port_item` | 温室物品口 | 3 | 输入种子、肥料，输出收获物 | greenhouse-array |
| `base:greenhouse_port_fluid` | 温室流体口 | 3 | 输入水（每株每阶段 10 微份） | greenhouse-array |
| `base:greenhouse_port_power` | 温室能量口 | 3 | 能量输入面，遵守供电等级与过压隔离 | greenhouse-array |
| `base:greenhouse_climate_module_t3` | 温室气候模块（一级） | 3 | 温度或湿度平移一档，每档功率每秒 8 | greenhouse-array |
| `base:greenhouse_climate_module_t4` | 温室气候模块（二级） | 4 | 平移至多两档，每档功率每秒 8 | greenhouse-array |

## 9. 蜂箱与繁育设备

蜂群与林木共用的繁育设备。模块效果一律相加，面板显示合计倍率与功率。鉴定台与离心机分别属于信息与加工，放在此处便于对照蜂箱。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:apiary_wood` | 木制蜂箱 | 0 | 放入一只母蜂和一只雄蜂成为蜂王，周期 20 秒；手工设备 | breeding-genome |
| `base:apiary_industrial_t3` | 工业蜂场 | 3 | 一台等于一个蜂箱，4 个模块位，基础功率每秒 8 | gene-industry |
| `base:apiary_module_yield` | 蜂场增产模块 | 3 | 产出加成 +40，追加功率每秒 8，上限 3 个 | gene-industry |
| `base:apiary_module_life` | 蜂场延寿模块 | 3 | 寿命 ×2，追加功率每秒 4，上限 1 个 | gene-industry |
| `base:apiary_module_temp` | 蜂场调温模块 | 3 | 温度带平移一档，追加功率每秒 6，与调湿合计上限 2 个 | gene-industry |
| `base:apiary_module_humid` | 蜂场调湿模块 | 3 | 湿度带平移一档，追加功率每秒 6 | gene-industry |
| `base:apiary_module_loop` | 蜂场循环模块 | 3 | 寿命归零后留下 1 只母蜂和第 1 只雄蜂立即开始下一代，追加功率每秒 2，上限 1 个 | gene-industry |
| `base:identify_bench` | 鉴定台 | 0 | 手动设备：消耗 1/4 份蜂蜜，把个体的另一份等位永久记在个体上 | breeding-genome、breeding-readout |
| `base:centrifuge_t1` | 离心机 | 1 | 把蜂巢分离为蜂蜜、蜂蜡、蜂胶与品种特产；设计篇提及但未定义，补充项 | breeding-genome |

## 10. 基因实验室与批量培育

从单基因取样到批量培育的整条链。搅拌机属于工业类，这里写出是因为载体液调配必需，建模时归口工业类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:sampler_t2` | 取样台 | 2 | 消耗个体与 1 份提取液，30 秒取出所选基因位的表现等位；必定成功 | genetics-lab |
| `base:gene_bank_t2` | 基因库终端 | 2 | 登记样本；按“对象类别×基因位×等位”记录，属于玩家队伍，兼作图鉴 | genetics-lab、breeding-readout |
| `base:injector_t2` | 注入台 | 2 | 消耗 1/2 份载体液，60 秒把目标基因位两份等位改为所选已登记等位 | genetics-lab |
| `base:acclimator_t3` | 驯化舱 | 3 | 每 10 分钟消耗 1 份驯化剂，四次后耐温或耐湿容差加一档，上限 2 | genetics-lab |
| `base:mutagen_chamber_t4` | 定向诱变舱 | 4 | 放入母蜂、雄蜂与 1 份诱变剂，120 秒必定突变；功率每秒 64 | gene-industry |
| `base:template_writer_t4` | 模板刻录台 | 4 | 按基因库已登记等位逐位选定，写入数据卡成为品系模板 | gene-industry |
| `base:growth_vat_t5` | 培育槽 | 5 | 放入品系模板与 3 份培养基，200 秒产出一只纯合个体；功率每秒 200，副产废培养液 | gene-industry |
| `base:strain_template` | 品系模板 | 4 | 写好的数据卡：每个基因位一条已登记等位；培育槽用，不消耗 | gene-industry |
| `base:data_card` | 数据卡 | 2 | 通用数据载体，与研究和配方解锁共用；空卡可存模板 | gene-industry |
| `base:mixer_t1` | 搅拌机 | 1 | 按比例调配液体，例如载体液；属工业类通用设备，此处只登记用途 | genetics-lab |

## 11. 培养与发酵

菌种不消耗，放入菌种位；菌群、营养液与放射源由工业核心类的培养设计规定，这里只登记生物侧的设备、菌种与配方耗材。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:ferment_vat` | 发酵缸 | 0 | 手工设备：加工菌种配方，时长为培养罐 4 倍，温度取区域气候，无菌群倍率 | culture-vat |
| `base:incubator_t2` | 培养箱 | 2 | 1 份果泥加 1/4 份蜂蜜，10 分钟得一管所选菌种 | culture-vat |
| `base:culture_vat_t3` | 培养罐控制器 | 3 | 培养罐的控制器，一个菌种位，基础功率每秒 16，可设目标温度带 | culture-vat |
| `base:culture_vat_shell` | 培养罐外壳 | 3 | 罐体外壳方块，决定罐体规格 | culture-vat |
| `base:culture_vat_port_fluid` | 培养罐流体口 | 3 | 输入水、果泥、蜂蜜、尾砂浆等，输出乙醇、提取液等 | culture-vat |
| `base:culture_vat_port_item` | 培养罐物品口 | 3 | 输入尾砂、生物质，输出碎粉、浸出渣 | culture-vat |
| `base:culture_vat_port_power` | 培养罐能量口 | 3 | 能量输入面 | culture-vat |
| `base:strain_yeast` | 酵母菌种 | 2 | 最适温度暖：果泥发酵成乙醇；不消耗，放入菌种位 | culture-vat |
| `base:strain_enzyme` | 酶菌菌种 | 2 | 最适温度温：蜂蜜转成提取液 | culture-vat |
| `base:strain_culture` | 培养菌菌种 | 2 | 最适温度温：生物质转成培养基 | culture-vat |
| `base:strain_leach` | 浸出菌菌种 | 2 | 最适温度暖：从尾砂浸出主金属，产浸出渣 | culture-vat |

## 12. 饲养栏与生物模拟

家畜实体按种类各一个 id；个体的成年、幼体、孕期等状态存在实体数据里。生物档案只有一个物品 id，种类放在数据里，可模拟的掉落表来自战斗与生物类的数据。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:trough` | 饲槽 | 0 | 放入围栏区域即成饲养栏；周期开头扣饲料，不足则该个体暂停 | creature-yield |
| `base:pen_fence` | 围栏 | 0 | 圈出饲养栏范围；每 4 格地面最多 1 只成年个体 | creature-yield |
| `base:feeder_t1` | 饲料机 | 1 | 自动向饲槽补料 | creature-yield |
| `base:collector_t1` | 产物收集器 | 1 | 把饲养栏产物送入物流 | creature-yield |
| `base:animal_dairy` | 乳畜 | 0 | 实体类型：5 分钟周期，吃 1 份草料，产鲜奶 1,000 千分件 | creature-yield |
| `base:animal_fleece` | 绒畜 | 0 | 实体类型：10 分钟周期，吃 1 份草料，产绒毛 2,000 千分件 | creature-yield |
| `base:animal_fowl` | 羽禽 | 0 | 实体类型：4 分钟周期，吃 1/4 份谷物，产鸡蛋 1,000 千分件 | creature-yield |
| `base:sim_pod_t4` | 生物模拟舱 | 4 | 放入生物档案，30 秒周期，功率每秒 128，每周期 1/4 份培养基；不生成实体 | creature-yield |
| `base:creature_archive` | 生物档案 | 2 | 采样针取得的数据载体，只记录种类；种类写在数据里 | creature-yield |

## 13. 厨房与炊具

厨房由灶台与相连厨具组成，最多 32 个方块。炊具按“工艺”提供，菜谱只写工艺，不写具体炊具。发酵缸出现在两处：厨房用的发酵坛与独立的发酵缸，后者见上一节。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:stove_hub` | 灶台 | 0 | 厨房的中心方块，汇总相连厨具存货并按菜谱一键制作；就地制作，不接订单 | kitchen-network |
| `base:cabinet` | 橱柜 | 0 | 18 格储物，可标为“保留” | kitchen-network |
| `base:sink` | 水槽 | 0 | 存 8 份水，可接水管；“煮”工艺每次用 1/4 份水 | kitchen-network |
| `base:cookware_slot` | 炊具位 | 0 | 放置炊具的台面，使厨房具备对应工艺 | kitchen-network |
| `base:cookware_board` | 刀板 | 0 | 提供“切”，手工炊具，不消耗 | garden-and-dishes |
| `base:cookware_clay_pot` | 陶锅 | 0 | 提供“煮” | garden-and-dishes |
| `base:cookware_pan` | 铁锅 | 0 | 提供“煎” | garden-and-dishes |
| `base:cookware_earth_oven` | 土烤炉 | 0 | 提供“烤” | garden-and-dishes |
| `base:cookware_juicer` | 压榨器 | 0 | 提供“榨”（id 避开已有的 base:press） | garden-and-dishes |
| `base:cookware_ferment_jar` | 发酵坛 | 0 | 提供“发酵”，厨房内的小型版本；独立发酵缸见培养与发酵一节 | garden-and-dishes |
| `base:stove_electric_t1` | 电灶 | 1 | 同时提供煮、煎、烤，可接入物流并按订单排产 | garden-and-dishes、kitchen-network |

## 14. 食材与饲料

食材分谷物、蔬果、肉蛋、乳品四类，每种只属于一类，饱足值为整数。蔬果类食材即“作物收获物”一节的 13 种中的 9 种和野果。烹饪时可用的原料只限标为“可作配料”的食材。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:flour_wheat` | 麦粉 | 0 | 谷物食材，饱足值 2；由麦粒加工而成 | garden-and-dishes |
| `base:flour_rye` | 黑麦粉 | 0 | 谷物食材，饱足值 2 | garden-and-dishes |
| `base:flour_rice` | 米粉 | 0 | 谷物食材，饱足值 2；稻磨成 | garden-and-dishes |
| `base:flour_maize` | 玉米粉 | 0 | 谷物食材，饱足值 2 | garden-and-dishes |
| `base:meat_raw` | 生肉 | 0 | 肉蛋食材，饱足值 3；饲养栏淘汰个体或野外所得；补充项 | garden-and-dishes、creature-yield |
| `base:egg` | 鸡蛋 | 0 | 肉蛋食材，饱足值 2；羽禽产出 | garden-and-dishes、creature-yield |
| `base:milk` | 鲜奶 | 0 | 乳品食材，饱足值 2；乳畜产出 | garden-and-dishes、creature-yield |
| `base:wild_fruit` | 野果 | 0 | 蔬果食材，饱足值 1；果木产出 | garden-and-dishes |
| `base:fodder` | 草料 | 0 | 家畜饲料；由割草或作物茎秆得到，1 份喂 1 个周期；补充项 | creature-yield |
| `base:fleece` | 绒毛 | 0 | 绒畜产出，纺织原料 | creature-yield |
| `base:bone_shard` | 骨片 | 4 | 模拟舱按掉落表产出的生物材料 | creature-yield |
| `base:silk_thread` | 丝线 | 4 | 模拟舱按掉落表产出的生物材料 | creature-yield |

## 15. 菜品

首批定名的 70 道菜，每道一行。全部由五个模板生成：炖（2 份蔬果加 1 份肉蛋，工艺切、煮）、煎（1 份肉蛋，可加 1 份蔬果，工艺煎）、饼（2 份同种谷物粉，可加 1 份配料，工艺烤）、饮（2 份同种蔬果，可加 1 份乳品，工艺榨）、酱（2 份同种蔬果，工艺切、发酵）。id 规则 `base:dish_<模板>_<食材键>[_<配料键>]`，模板键为 stew、fry、bake、drink、paste。饱足值按公式 `⌊原料饱足和 × (100 + 15 × 工艺数) ÷ 100⌋` 计算，严格强度另乘 75%。命名：炖为“〔蔬果〕炖〔肉蛋〕”，饼的配料在前，麦饼不加谷物前缀，其余谷物加前缀。模板可生成的完整空间远大于首批，新增菜品时只需补数据行，id 与饱足值按同一规则推导。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:dish_stew_berry_meat` | 浆果炖肉 | 0 | 炖：切、煮；2 份浆果加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_berry_egg` | 浆果炖鸡蛋 | 0 | 炖：切、煮；2 份浆果加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_carrot_meat` | 胡萝卜炖肉 | 0 | 炖：切、煮；2 份胡萝卜加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_carrot_egg` | 胡萝卜炖鸡蛋 | 0 | 炖：切、煮；2 份胡萝卜加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_cabbage_meat` | 甘蓝炖肉 | 0 | 炖：切、煮；2 份甘蓝加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_cabbage_egg` | 甘蓝炖鸡蛋 | 0 | 炖：切、煮；2 份甘蓝加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_potato_meat` | 薯炖肉 | 0 | 炖：切、煮；2 份薯加 1 份肉；饱足 9；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_potato_egg` | 薯炖鸡蛋 | 0 | 炖：切、煮；2 份薯加 1 份鸡蛋；饱足 7；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_bean_meat` | 豆炖肉 | 0 | 炖：切、煮；2 份豆加 1 份肉；饱足 9；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_bean_egg` | 豆炖鸡蛋 | 0 | 炖：切、煮；2 份豆加 1 份鸡蛋；饱足 7；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_pumpkin_meat` | 南瓜炖肉 | 0 | 炖：切、煮；2 份南瓜加 1 份肉；饱足 9；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_pumpkin_egg` | 南瓜炖鸡蛋 | 0 | 炖：切、煮；2 份南瓜加 1 份鸡蛋；饱足 7；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_tomato_meat` | 番茄炖肉 | 0 | 炖：切、煮；2 份番茄加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_tomato_egg` | 番茄炖鸡蛋 | 0 | 炖：切、煮；2 份番茄加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_chili_meat` | 辣椒炖肉 | 0 | 炖：切、煮；2 份辣椒加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_chili_egg` | 辣椒炖鸡蛋 | 0 | 炖：切、煮；2 份辣椒加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_melon_meat` | 甜瓜炖肉 | 0 | 炖：切、煮；2 份甜瓜加 1 份肉；饱足 6；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_stew_melon_egg` | 甜瓜炖鸡蛋 | 0 | 炖：切、煮；2 份甜瓜加 1 份鸡蛋；饱足 5；类别 蔬果、肉蛋 | garden-and-dishes |
| `base:dish_fry_meat` | 煎肉 | 0 | 煎：煎；1 份肉；饱足 3；类别 肉蛋 | garden-and-dishes |
| `base:dish_fry_egg` | 煎鸡蛋 | 0 | 煎：煎；1 份鸡蛋；饱足 2；类别 肉蛋 | garden-and-dishes |
| `base:dish_fry_tomato_meat` | 番茄煎肉 | 0 | 煎：煎；1 份肉加 1 份番茄；饱足 4；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_tomato_egg` | 番茄煎鸡蛋 | 0 | 煎：煎；1 份鸡蛋加 1 份番茄；饱足 3；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_chili_meat` | 辣椒煎肉 | 0 | 煎：煎；1 份肉加 1 份辣椒；饱足 4；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_chili_egg` | 辣椒煎鸡蛋 | 0 | 煎：煎；1 份鸡蛋加 1 份辣椒；饱足 3；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_bean_meat` | 豆煎肉 | 0 | 煎：煎；1 份肉加 1 份豆；饱足 5；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_bean_egg` | 豆煎鸡蛋 | 0 | 煎：煎；1 份鸡蛋加 1 份豆；饱足 4；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_potato_meat` | 薯煎肉 | 0 | 煎：煎；1 份肉加 1 份薯；饱足 5；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_fry_potato_egg` | 薯煎鸡蛋 | 0 | 煎：煎；1 份鸡蛋加 1 份薯；饱足 4；类别 肉蛋、蔬果 | garden-and-dishes |
| `base:dish_bake_wheat` | 烤饼 | 0 | 饼：烤；2 份麦粉；饱足 4；类别 谷物 | garden-and-dishes |
| `base:dish_bake_wheat_berry` | 浆果饼 | 0 | 饼：烤；2 份麦粉加 1 份浆果；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_wheat_pumpkin` | 南瓜饼 | 0 | 饼：烤；2 份麦粉加 1 份南瓜；饱足 6；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_wheat_carrot` | 胡萝卜饼 | 0 | 饼：烤；2 份麦粉加 1 份胡萝卜；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_wheat_milk` | 鲜奶饼 | 0 | 饼：烤；2 份麦粉加 1 份鲜奶；饱足 6；类别 谷物、乳品 | garden-and-dishes |
| `base:dish_bake_wheat_egg` | 鸡蛋饼 | 0 | 饼：烤；2 份麦粉加 1 份鸡蛋；饱足 6；类别 谷物、肉蛋 | garden-and-dishes |
| `base:dish_bake_rye` | 黑麦烤饼 | 0 | 饼：烤；2 份黑麦粉；饱足 4；类别 谷物 | garden-and-dishes |
| `base:dish_bake_rye_berry` | 黑麦浆果饼 | 0 | 饼：烤；2 份黑麦粉加 1 份浆果；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rye_pumpkin` | 黑麦南瓜饼 | 0 | 饼：烤；2 份黑麦粉加 1 份南瓜；饱足 6；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rye_carrot` | 黑麦胡萝卜饼 | 0 | 饼：烤；2 份黑麦粉加 1 份胡萝卜；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rye_milk` | 黑麦鲜奶饼 | 0 | 饼：烤；2 份黑麦粉加 1 份鲜奶；饱足 6；类别 谷物、乳品 | garden-and-dishes |
| `base:dish_bake_rye_egg` | 黑麦鸡蛋饼 | 0 | 饼：烤；2 份黑麦粉加 1 份鸡蛋；饱足 6；类别 谷物、肉蛋 | garden-and-dishes |
| `base:dish_bake_rice` | 稻米烤饼 | 0 | 饼：烤；2 份稻米粉；饱足 4；类别 谷物 | garden-and-dishes |
| `base:dish_bake_rice_berry` | 稻米浆果饼 | 0 | 饼：烤；2 份稻米粉加 1 份浆果；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rice_pumpkin` | 稻米南瓜饼 | 0 | 饼：烤；2 份稻米粉加 1 份南瓜；饱足 6；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rice_carrot` | 稻米胡萝卜饼 | 0 | 饼：烤；2 份稻米粉加 1 份胡萝卜；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_rice_milk` | 稻米鲜奶饼 | 0 | 饼：烤；2 份稻米粉加 1 份鲜奶；饱足 6；类别 谷物、乳品 | garden-and-dishes |
| `base:dish_bake_rice_egg` | 稻米鸡蛋饼 | 0 | 饼：烤；2 份稻米粉加 1 份鸡蛋；饱足 6；类别 谷物、肉蛋 | garden-and-dishes |
| `base:dish_bake_maize` | 玉米烤饼 | 0 | 饼：烤；2 份玉米粉；饱足 4；类别 谷物 | garden-and-dishes |
| `base:dish_bake_maize_berry` | 玉米浆果饼 | 0 | 饼：烤；2 份玉米粉加 1 份浆果；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_maize_pumpkin` | 玉米南瓜饼 | 0 | 饼：烤；2 份玉米粉加 1 份南瓜；饱足 6；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_maize_carrot` | 玉米胡萝卜饼 | 0 | 饼：烤；2 份玉米粉加 1 份胡萝卜；饱足 5；类别 谷物、蔬果 | garden-and-dishes |
| `base:dish_bake_maize_milk` | 玉米鲜奶饼 | 0 | 饼：烤；2 份玉米粉加 1 份鲜奶；饱足 6；类别 谷物、乳品 | garden-and-dishes |
| `base:dish_bake_maize_egg` | 玉米鸡蛋饼 | 0 | 饼：烤；2 份玉米粉加 1 份鸡蛋；饱足 6；类别 谷物、肉蛋 | garden-and-dishes |
| `base:dish_drink_berry` | 浆果饮 | 0 | 饮：榨；2 份浆果；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_drink_berry_milk` | 浆果奶饮 | 0 | 饮：榨；2 份浆果加 1 份鲜奶；饱足 4；类别 蔬果、乳品 | garden-and-dishes |
| `base:dish_drink_melon` | 甜瓜饮 | 0 | 饮：榨；2 份甜瓜；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_drink_melon_milk` | 甜瓜奶饮 | 0 | 饮：榨；2 份甜瓜加 1 份鲜奶；饱足 4；类别 蔬果、乳品 | garden-and-dishes |
| `base:dish_drink_tomato` | 番茄饮 | 0 | 饮：榨；2 份番茄；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_drink_tomato_milk` | 番茄奶饮 | 0 | 饮：榨；2 份番茄加 1 份鲜奶；饱足 4；类别 蔬果、乳品 | garden-and-dishes |
| `base:dish_drink_carrot` | 胡萝卜饮 | 0 | 饮：榨；2 份胡萝卜；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_drink_carrot_milk` | 胡萝卜奶饮 | 0 | 饮：榨；2 份胡萝卜加 1 份鲜奶；饱足 4；类别 蔬果、乳品 | garden-and-dishes |
| `base:dish_drink_pumpkin` | 南瓜饮 | 0 | 饮：榨；2 份南瓜；饱足 4；类别 蔬果 | garden-and-dishes |
| `base:dish_drink_pumpkin_milk` | 南瓜奶饮 | 0 | 饮：榨；2 份南瓜加 1 份鲜奶；饱足 6；类别 蔬果、乳品 | garden-and-dishes |
| `base:dish_paste_berry` | 浆果酱 | 0 | 酱：切、发酵；2 份浆果；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_tomato` | 番茄酱 | 0 | 酱：切、发酵；2 份番茄；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_chili` | 辣椒酱 | 0 | 酱：切、发酵；2 份辣椒；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_carrot` | 胡萝卜酱 | 0 | 酱：切、发酵；2 份胡萝卜；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_cabbage` | 甘蓝酱 | 0 | 酱：切、发酵；2 份甘蓝；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_pumpkin` | 南瓜酱 | 0 | 酱：切、发酵；2 份南瓜；饱足 5；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_melon` | 甜瓜酱 | 0 | 酱：切、发酵；2 份甜瓜；饱足 2；类别 蔬果 | garden-and-dishes |
| `base:dish_paste_bean` | 豆酱 | 0 | 酱：切、发酵；2 份豆；饱足 5；类别 蔬果 | garden-and-dishes |

## 16. 生物产物与耗材

各类设备的原料、中间体与副产物。碎粉、尾砂、水属于矿物与流体类，只在交界备注中引用。纤维、树脂属于早期替代材料，进入稳定生产后改用工业路线。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:honey` | 蜂蜜 | 0 | 蜂巢加工所得，鉴定台与培养箱的耗材，发酵原料 | breeding-genome |
| `base:beeswax` | 蜂蜡 | 0 | 蜂巢加工所得，早期密封、绝缘涂层与载体液原料 | breeding-genome、genetics-lab |
| `base:propolis` | 蜂胶 | 0 | 花蜜蜂巢产出，早期胶粘剂的生物来源 | breeding-genome |
| `base:fiber` | 纤维 | 0 | 纤维草所得，3 份编成 1 份绳 | wild-flora |
| `base:rope` | 绳 | 0 | 由纤维编成，早期工具绑扎与第一台过滤装置 | wild-flora |
| `base:resin` | 树脂 | 0 | 树脂藤或树脂树所得，熔炉熬成胶 | wild-flora |
| `base:glue` | 胶 | 0 | 由树脂熬成，早期密封与绝缘涂层，控制板可选原料 | wild-flora |
| `base:fertilizer` | 肥料 | 0 | 堆肥桶或工业路线所得；1/4 份加 25 点养分 | crop-crossing |
| `base:biomass` | 生物质 | 0 | 作物残渣与饲养栏废料，堆肥、发酵的通用原料 | culture-vat |
| `base:fruit_puree` | 果泥 | 0 | 浆果等压榨而成，培养箱与酵母的原料 | culture-vat |
| `base:fluid_honey` | 蜂蜜液 | 0 | 蜂蜜的流体形态，管道与罐体用 | culture-vat |
| `base:fluid_ethanol` | 乙醇 | 2 | 酵母发酵产出的流体 | culture-vat |
| `base:fluid_extract` | 提取液 | 2 | 酶菌转化蜂蜜而成，取样台耗材 | genetics-lab |
| `base:fluid_vector` | 载体液 | 2 | 蜂蜡与提取液各 1/2 份调配而成，注入台耗材 | genetics-lab |
| `base:acclimation_temp` | 耐温驯化剂 | 3 | 驯化舱耗材，提高耐温容差一档 | genetics-lab |
| `base:acclimation_humid` | 耐湿驯化剂 | 3 | 驯化舱耗材，提高耐湿容差一档 | genetics-lab |
| `base:mutagen` | 诱变剂 | 4 | 由尾砂中分离出的痕量矿物与提取液调配，诱变舱耗材 | gene-industry |
| `base:culture_medium` | 培养基 | 3 | 培养菌转化生物质所得，培育槽与模拟舱耗材 | culture-vat、gene-industry |
| `base:fluid_spent_medium` | 废培养液 | 5 | 培育槽副产物，每次 1/4 份，需预留输出空间 | gene-industry |
| `base:leach_residue` | 浸出渣 | 3 | 生物浸出的副产物，含伴生与痕量，1 份含两者各 60 微份 | culture-vat |

## 17. 工具

生物类自带的手持工具，通用工具（斧、镐、桶）归工具类。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:tool_scraper` | 刮刀 | 0 | 从树脂藤和树脂树取树脂 | wild-flora |
| `base:tool_transplant_spade` | 移栽铲 | 0 | 把浆果丛、纤维草挖成种子袋带回基地；补充项 | wild-flora |
| `base:tool_sickle` | 镰刀 | 0 | 割纤维草、收草料；补充项 | wild-flora |
| `base:tool_sampling_needle` | 采样针 | 2 | 对活的生物取得生物档案，不伤害对象 | creature-yield |
| `base:tool_genome_scanner` | 性状读取器 | 0 | 手持：读取种子袋、蜂群与树苗的表现与已鉴定等位；可选的便利项，待确认 | breeding-readout |

## 18. 装饰与功能方块

观赏花卉是可选扩展：12 档色相，每档 3 档明度。花与染料按色相键一一对应，id 为 `base:flower_<色相键>` 与 `base:dye_<色相键>`，明度不拆 id。其余装饰方块只做摆放，不接物流。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:flower_red` | 红花 | 0 | 红色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_orange` | 橙花 | 0 | 橙色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_yellow` | 黄花 | 0 | 黄色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_lime` | 黄绿花 | 0 | 黄绿色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_green` | 绿花 | 0 | 绿色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_teal` | 青绿花 | 0 | 青绿色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_cyan` | 青花 | 0 | 青色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_azure` | 天蓝花 | 0 | 天蓝色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_blue` | 蓝花 | 0 | 蓝色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_violet` | 紫花 | 0 | 紫色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_magenta` | 品红花 | 0 | 品红色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:flower_rose` | 玫红花 | 0 | 玫红色观赏花，明度作为方块状态分 3 档；杂交按色环取中点 | genetics-lab |
| `base:dye_red` | 红染料 | 0 | 红色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_orange` | 橙染料 | 0 | 橙色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_yellow` | 黄染料 | 0 | 黄色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_lime` | 黄绿染料 | 0 | 黄绿色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_green` | 绿染料 | 0 | 绿色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_teal` | 青绿染料 | 0 | 青绿色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_cyan` | 青染料 | 0 | 青色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_azure` | 天蓝染料 | 0 | 天蓝色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_blue` | 蓝染料 | 0 | 蓝色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_violet` | 紫染料 | 0 | 紫色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_magenta` | 品红染料 | 0 | 品红色染料，由对应色相的花加工 | genetics-lab |
| `base:dye_rose` | 玫红染料 | 0 | 玫红色染料，由对应色相的花加工 | genetics-lab |
| `base:flower_pot` | 花盆 | 0 | 摆放单株观赏花的装饰方块 | genetics-lab |
| `base:planter_box` | 种植箱 | 0 | 装饰型种植容器，不参与杂交与自动化 | crop-crossing |
| `base:hay_bale` | 草垛 | 0 | 草料的压缩储存方块 | creature-yield |
| `base:grain_bin` | 粮桶 | 0 | 谷物与食材的装饰储存方块 | garden-and-dishes |
| `base:scarecrow` | 稻草人 | 0 | 装饰方块，设计篇无功能，纯装饰 | garden-and-dishes |
| `base:dining_table` | 餐桌 | 0 | 装饰方块，不影响饮食规则 | kitchen-network |

## 19. 规则数据项（预设与增益）

这些条目是数据，不是方块或物品，登记在数据包的预设与状态效果表里，用同一套 `base:` 命名。档位列用“—”，因为不按能级解锁。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:preset_diet_relaxed` | 饮食强度·轻松 | — | 默认预设：不启用饱腹值 | hunger-pacing |
| `base:preset_diet_standard` | 饮食强度·标准 | — | 饱腹每 4 分钟降 1 点，为 0 时停止自然回复 | hunger-pacing |
| `base:preset_diet_strict` | 饮食强度·严格 | — | 饱腹每 2 分钟降 1 点，菜品饱足值 75%，作物与饲养周期 150% | hunger-pacing |
| `base:buff_nutrient_grain` | 营养·谷物 | — | 谷物营养不低于 50：移动速度 +5% | nutrient-groups |
| `base:buff_nutrient_produce` | 营养·蔬果 | — | 蔬果营养不低于 50：自然回复速度 +10% | nutrient-groups |
| `base:buff_nutrient_meat` | 营养·肉蛋 | — | 肉蛋营养不低于 50：近战伤害 +10% | nutrient-groups |
| `base:buff_nutrient_dairy` | 营养·乳品 | — | 乳品营养不低于 50：摔落伤害 −20% | nutrient-groups |
| `base:buff_nutrient_balanced` | 营养均衡 | — | 四类都不低于 50：手工制作速度 +5% | nutrient-groups |
| `base:buff_variety_t1` | 饮食多样·一档 | — | 最近 12 次进食不同菜品 4 至 6 种：自然回复 +10% | diet-variety |
| `base:buff_variety_t2` | 饮食多样·二档 | — | 不同菜品 7 至 9 种：另加手工制作和采掘 +5% | diet-variety |
| `base:buff_variety_t3` | 饮食多样·三档 | — | 不同菜品 10 至 12 种：自然回复 +20%，手工制作和采掘 +10% | diet-variety |
| `base:atlas_breeding` | 繁育图鉴 | — | 两个亲本都鉴定过后显示对应突变行，未得到的产物显示为问号；与基因库共用 | breeding-readout |

## 数量汇总

| 章节 | 条目数 |
| --- | ---: |
| 1. 作物植株 | 21 |
| 2. 种子 | 22 |
| 3. 作物收获物 | 13 |
| 4. 林木 | 14 |
| 5. 蜂群个体与蜂巢 | 13 |
| 6. 野生植物与野外来源 | 10 |
| 7. 田间与种植设备 | 12 |
| 8. 温室阵列 | 9 |
| 9. 蜂箱与繁育设备 | 9 |
| 10. 基因实验室与批量培育 | 10 |
| 11. 培养与发酵 | 11 |
| 12. 饲养栏与生物模拟 | 9 |
| 13. 厨房与炊具 | 11 |
| 14. 食材与饲料 | 12 |
| 15. 菜品 | 70 |
| 16. 生物产物与耗材 | 20 |
| 17. 工具 | 5 |
| 18. 装饰与功能方块 | 30 |
| 19. 规则数据项（预设与增益） | 12 |
| 合计 | 313 |

其中规则数据项不是方块或物品。菜品只列首批 70 道，模板可展开的菜品总数远大于此。已登记标识中，`base:specialty_frost_moss`、`base:specialty_resin_vine` 在野生植物一节登记，`base:log`、`base:leaves` 在林木一节引用而不重复计数。

## 玩法循环

本篇的每个条目至少出现在一条玩法循环里。循环表按“循环名｜起点｜步骤涉及的 id｜产出与反馈｜解锁档位”逐条书写，体量较大，拆在 [`content-loops.md`](content-loops.md)。共 68 条循环，分 11 组：

| 组 | 循环数 | 循环 |
| --- | ---: | --- |
| A 采集与早期材料 | 9 | A1 野外首餐、A2 纤维到绳、A3 树脂到胶、A4 霜苔采集、A5 移栽带回、A6 野生菜园开袋、A7 蜂巢取蜂、A8 汁嘴取汁、A9 大树砍伐 |
| B 肥料、水与土壤 | 5 | B1 堆肥、B2 骨粉升级、B3 早期补水、B4 自动照料、B5 气候调节 |
| C 种植与杂交 | 7 | C1 种植收获、C2 作物架杂交、C3 野生品系提纯、C4 基质作物、C5 农场管理器、C6 温室阵列、C7 温室果木 |
| D 蜂群与蜂箱 | 9 | D1 木制蜂箱、D2 离心分蜜、D3 鉴定与纯化、D4 突变收集、D5 手工蜂框、D6 工业蜂场、D7 含矿蜂、D8 授粉育树、D9 蜂蜡照明 |
| E 林木 | 4 | E1 林木收获、E2 果木采果、E3 暖榈取纤维、E4 寒杉大材 |
| F 甜味、油与调味 | 4 | F1 枫糖、F2 甜菜制糖、F3 榨油、F4 盐与香料 |
| G 加工、厨房与菜品 | 9 | G1 谷物磨粉、G2 厨房搭建、G3 基础五类菜、G4 汤沙拉粥面、G5 派糖点蒸点、G6 酿造、G7 乳品加工、G8 电灶与订单、G9 宴席 |
| H 培养、基因与批量培育 | 9 | H1 手工发酵、H2 菌种培养、H3 培养罐、H4 生物浸出、H5 取样注入、H6 驯化、H7 诱变与品系模板、H8 批量培育、H9 花卉育色 |
| I 饲养、水产与生物产物 | 7 | I1 圈养、I2 产物到厨房、I3 繁殖与淘汰、I4 水产、I5 纺织、I6 生物档案与模拟、I7 蜂蜡与树脂的替代材料 |
| J 饮食规则与节奏 | 4 | J1 饱足节奏、J2 营养均衡、J3 饮食多样、J4 菜谱收集 |
| K 装饰与纯占位 | 1 | K1 田园摆设 |

菜品按模板成组引用（例如 `base:dish_stew_*`）。纯装饰条目收在 K 组，标为“纯装饰或收纳”。

## 查漏补充与有意不做

对照参考整合包的内容类别查漏后，新增条目、对上一版暂定项（谷物磨粉工艺、肉蛋来源、矿根对应金属）的提议，以及“有意不做”清单，拆在 [`content-supplement.md`](content-supplement.md)，新增条目的标识与本篇不重复。本篇“仍待补”一节中的三项暂定，以该文件第 29 节的提议为准，待维护者确认。

## 待补与其他类的交界

### 设计篇隐含但漏写，本清单已补的项

- 堆肥桶与生物质：肥料需要来源，设计篇只写了消耗。
- 离心机：蜂巢分离为蜂蜜、蜂蜡等需要设备。
- 气候调节罩与气候探针：设计篇多处提到“气候调节设备”和环境停工原因，但未列出设备。
- 野生蜂巢、野生菜园、野生家畜：首件路径依赖它们，需要在世界生成里登记。
- 草料、生肉：饲养栏消耗草料、菜品需要生肉，来源未写。
- 移栽铲、镰刀：设计里写“用铲子挖回”“割后长回”，未定义工具。

### 仍待补

以下前三项与矿根映射已在 [`content-supplement.md`](content-supplement.md) 第 29 节给出提议，保留原文便于对照。

- 谷物加工成粉的工艺：目前写作“由麦粒加工”，需决定用“切”还是增设“磨”工艺。
- 肉与蛋的获取：饲养栏淘汰个体得生肉的规则尚未定义，战斗类别的掉落也可补充。
- 树种与菜品的扩展：首版五个树种、13 种作物，后续可按区域增补；菜品新增只补数据行。
- 矿根 `base:ore_root_0` 至 `base:ore_root_4` 共 5 种，对应哪几种金属尚未确定，含矿蜂巢的突变条件依赖这一映射。
- 野生植物需要登记到世界生成调色表：`base:wild_berry_bush`、`base:wild_fiber_grass`、`base:specialty_resin_vine`、`base:specialty_frost_moss` 等。

### 与其他类别的交界

- 矿物处理：碎粉、尾砂、分离设备、`base:ore_<金属>` 基质方块。含矿作物和蜂巢的产出必须符合产物预算。
- 工业核心：培养罐的菌群、营养液、放射源，以及搅拌机、熔炉。
- 电力与物流：线缆、管道、储罐；温室与蜂场的能量口、物品口、流体口按物流类的接口规范接入。
- 研究与数据：数据卡与基因库依赖研究类的数据载体设计。
- 战斗与生物：生物档案可模拟的种类与掉落表，以及不可模拟的头目掉落。
- 工具：通用工具归工具类，这里只登记生物专用的手持工具。
- 美术：红晶 `base:specialty_red_crystal` 是区域特产晶体，归世界与矿物类，不在本清单。

> **已确认取舍**：本类清单中标“待拍板”的项，按 [内容清单已确认取舍](../confirmed-decisions.md) 处理。
