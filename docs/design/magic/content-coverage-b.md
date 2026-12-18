# 魔法类详细内容清单（五）覆盖核对补充：装备、材料、药剂、装饰

**状态**　提案，待维护者确认。关联 #205。本篇为 content.md 的分册，含第 16 至 19 节；总览、玩法循环与取舍见 [`content.md`](content.md)，逐模组核对结果见 [`content-audit.md`](content-audit.md)。列含义、id 约定同总览。本轮新增条目全部为提议。

## 16. 便利装备、刻印、护符、棒头与模块

便利项为主，不加伤害提升。刻印手持使用，成本从生质账户扣，账户不足只提示、不扣料。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:sigil_haste` | 速采刻印 | t2 | 手持启用，从生质账户每秒扣 2 毫升，采掘速度 +20%，账户不足自动关闭（提议） | `life-essence-altar` |
| `base:sigil_compress` | 压缩刻印 | t2 | 点击一次把背包里 9 个同种可压缩物压成方块，每次扣 1 毫升（提议） | `life-essence-altar` |
| `base:sigil_light` | 照明刻印 | t2 | 点击放置或回收一个照明点，每次扣 1 毫升（提议） | `life-essence-altar` |
| `base:sigil_grow` | 催长刻印 | t2 | 点击作物使其推进 1 个生长阶段，每次扣 5 毫升（提议） | `life-essence-altar` |
| `base:sigil_water` | 注水刻印 | t2 | 点击放置或收回 1 格水源，每次扣 2 毫升，高温区内不可用（提议） | `life-essence-altar` |
| `base:sigil_swim` | 水行刻印 | t2 | 水中移动速度 +50%，每秒扣 1 毫升，上岸自动停止（提议） | `life-essence-gear` |
| `base:charm_shield` | 谐盾护符 | t3 | 吸收 20 点伤害后失效，脱战 30 秒回满，不耗谐质（提议） | `body-augment-slots` |
| `base:charm_nourish` | 滋养护符 | t2 | 饥饿值低于一半时自动食用背包里指定的食物，每 10 秒至多 1 次（提议） | `body-augment-slots` |
| `base:charm_reach` | 远伸护符 | t2 | 方块交互距离 +2 格，可在界面关闭（提议） | `body-augment-slots` |
| `base:bag_pouch` | 随身收纳袋 | t2 | 27 格个人库存，随身携带，不与背包合并（提议） | `body-augment-slots` |
| `base:bag_linked` | 同频背包 | t3 | 手持打开，与同频码的频码共享箱共用 27 格库存（提议） | `knowledge-conversion` |
| `base:bag_single` | 单品囊 | t3 | 只存一种方块，至多 4,096 个，手持直接放置（提议） | `body-augment-slots` |
| `base:wand_focus_light` | 照明棒头 | t2 | 点击放置可回收的光源，可染色，耗流 1（提议） | `wand-industrial-assembly` |
| `base:wand_focus_swap` | 换位棒头 | t2 | 把点击的相连同种方块（至多 9 个）换成背包中的另一种，耗刚 2，原方块入背包（提议） | `wand-industrial-assembly` |
| `base:wand_focus_fill` | 铺设棒头 | t3 | 在点击面铺一块 3×3、取自背包的同种方块，耗流 3（提议） | `wand-industrial-assembly` |
| `base:module_fell` | 工具模块：伐木 | t3 | 斧专用，相连原木最多 32 块一并采伐，每块多耗 1 点耐久（提议） | `enchantment-overcharge` |
| `base:module_survey` | 护甲模块：勘测 | t2 | 头盔专用，显示所视方块的谐谱与所在区谐场值，不耗能（提议） | `enchantment-overcharge` |
| `base:module_step` | 护甲模块：踏阶 | t2 | 靴子专用，自动跨上 1 格高的台阶（提议） | `enchantment-overcharge` |
| `base:module_spring` | 护甲模块：弹跳 | t2 | 靴子专用，跳跃高度 +50%，可与缓冲同装（提议） | `enchantment-overcharge` |
| `base:module_tread` | 护甲模块：稳行 | t2 | 靴子专用，不受冰面打滑与泥沼减速影响（提议） | `enchantment-overcharge` |
| `base:multi_tool_t3` | 谐能多用工具 三级 | t3 | 一件工具切换镐、斧、铲、锄四种形态，耐久 1,500，2 个工具模块位（提议） | `enchantment-overcharge` |

## 17. 材料、作物与配件

材料与作物。谐场条件的数字沿用谐场“上限的 25%”口径，便于一处调整。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:harmony_alloy_ingot` | 谐合金锭 | t2 | 注谐产物，稳定度 60，清单为韧 12、铸 12，主材为钢锭；谐织盔甲二三级与棒头的进阶材料（提议） | `corruption-tier-gear` |
| `base:harmony_alloy_block` | 谐合金块 | t2 | 9 锭压成，可拆回，纯建材与存放（提议） | `corruption-tier-gear` |
| `base:thread_alloy` | 谐金线 | t2 | 纱与谐合金锭在纺纱机加工，工装二三级与护符的用料（提议） | `fiber-weaving-equipment` |
| `base:cloth_alloy` | 谐金布 | t2 | 6 卷谐金线织成 1 匹，织布机加工（提议） | `fiber-weaving-equipment` |
| `base:harmony_wood_log` | 谐木原木 | t1 | 谐木树的原木，只在谐场当前值不低于上限 25% 的区正常生长（提议） | `essence-research` |
| `base:harmony_wood_planks` | 谐木板 | t1 | 谐木加工的板材，可染色，建材与棒身用料（提议） | `essence-research` |
| `base:harmony_wood_sapling` | 谐木树苗 | t1 | 谐木原木与谐粉合成，成熟约 8 分钟，每棵成树掉落 1 份谐粉（提议） | `essence-research` |
| `base:wand_shaft_wood` | 谐导棒棒身（谐木） | t0-t3 | 车床加工，只影响外观与耐久，同其他棒身（提议） | `wand-industrial-assembly` |
| `base:crop_seed_rigid` | 谐植种子：刚 | t1 | 谐场不低于上限 25% 的区生长，约 10 分钟成熟，收获 2 份谐粉与 1 谐刚（提议） | `essence-research` |
| `base:crop_seed_flow` | 谐植种子：流 | t1 | 同上，收获 1 谐流（提议） | `essence-research` |
| `base:crop_seed_blaze` | 谐植种子：炽 | t1 | 同上，收获 1 谐炽（提议） | `essence-research` |
| `base:crop_seed_decay` | 谐植种子：蚀 | t1 | 同上，收获 1 谐蚀（提议） | `essence-research` |
| `base:replicate_template` | 复制模板卡 | t2 | 写入一种目标物品，复制舱按模板取料，免去手工放样本，仍耗 2 倍谐谱（提议） | `sample-replication` |
| `base:herb_extract` | 药草精 | t2 | 蒸馏所得，可顶替熬釜 2 束药草，只占 1 点容量（提议） | `ritual-circles` |
| `base:harmony_fertilizer` | 谐肥 | t1 | 谐粉加有机废料制成，施于作物一次推进 1 个生长阶段（提议） | `ritual-circles` |

## 18. 熬釜药剂补充

沿用熬釜规则：6 点容量、顺序无关、没有失败，只给效率类增益。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:brew_base_breath` | 熬釜基料：水息 | t1 | 占 2 点，药效为水下呼吸时长 ×2（提议） | `ritual-circles` |
| `base:brew_base_heat` | 熬釜基料：耐热 | t1 | 占 2 点，药效为高温区停留时长 ×2（提议） | `ritual-circles` |
| `base:brew_base_carry` | 熬釜基料：负重 | t1 | 占 2 点，药效为负重上限 +25%（提议） | `ritual-circles` |
| `base:potion_breath` | 水息药剂 | t1 | 熬釜产出的效率类药剂（提议） | `ritual-circles` |
| `base:potion_heat` | 耐热药剂 | t1 | 熬釜产出的效率类药剂（提议） | `ritual-circles` |
| `base:potion_carry` | 负重药剂 | t1 | 熬釜产出的效率类药剂（提议） | `ritual-circles` |

## 19. 装饰方块补充

可选内容，与建筑类别统一风格后补贴图方案。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| `base:deco_quartz_block` | 浅晶方块 | t0 | 纯装饰，无功能，可染色（提议） | `ritual-circles` |
| `base:deco_quartz_pillar` | 浅晶立柱 | t0 | 纯装饰，无功能，可染色（提议） | `ritual-circles` |
| `base:deco_quartz_chiseled` | 浅晶雕纹块 | t0 | 纯装饰，无功能，可染色（提议） | `ritual-circles` |
| `base:deco_float_candle` | 悬浮烛灯 | t0 | 纯装饰，仅发光，可染色，漂浮在方块上方（提议） | `ritual-circles` |
| `base:deco_crystal_block` | 谐晶方块 | t0 | 纯装饰，四色对应四基谐，不改变谐场也不加稳定度（提议） | `ritual-circles` |
| `base:deco_crystal_slab` | 谐晶半砖 | t0 | 纯装饰，无功能（提议） | `ritual-circles` |
| `base:deco_aged_brick` | 古旧石砖 | t0 | 纯装饰，无功能（提议） | `ritual-circles` |
| `base:deco_aged_cobble` | 古旧圆石 | t0 | 纯装饰，无功能（提议） | `ritual-circles` |
| `base:deco_aged_slab` | 古旧石半砖 | t0 | 纯装饰，无功能（提议） | `ritual-circles` |
| `base:deco_glow_stone` | 辉纹石 | t0 | 纯装饰，仅发光，同质材可染色（提议） | `ritual-circles` |
| `base:deco_statue` | 谐像 | t0 | 纯装饰，三种姿态，可染色（提议） | `ritual-circles` |
| `base:deco_pedestal_skin` | 注谐底座外观件 | t1 | 底座外观，不改变功能（提议） | `infusion-interface` |
