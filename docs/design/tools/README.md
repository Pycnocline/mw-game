# 工具、装备与辅助玩法

**状态**　提案，待维护者确认。关联任务 #33。

本目录每篇对应一个参考来源，按机制命名。每篇的结构相同：参考机制拆解（解决什么问题、核心循环与数值结构、好玩之处、坑），原创设计，接入成长路线，验收样例，待维护者确认。设计接入[决策 0004](../../decisions/0004-progression.md) 的首件、稳定生产、规模供应，以及基础沙盒提案（`0005-sandbox.md`，待合入）的 G0 至 G4。

文中提到的其他机制篇（如 `materials.md`、`ore.md`、`structures.md`）用代码格式书写，不做链接，避免这些文档合入前断链。

## 共同原则

1. **不加额外生存惩罚。** 黑暗、精英敌人等难度内容只在野外或作为世界选项出现，失败不毁物品，死亡物品进遗物箱。
2. **引导只观察，不替代生产。** 任务、奖励和兑换不能发放主线必需首件，配方树分别在去掉奖励、去掉生物掉落后检查可达性。
3. **信息来自游戏数据。** 指南页、准星信息、配方树都读取同一份数据，查询不推进模拟。
4. **确定性。** 随机奖励在发放时由种子派生，经验和计数随存档保存，读档与重复观察不重复结算。

## 目录

| 组 | 篇目 |
| --- | --- |
| 工具与护甲 | `modular-tools.md` 组装工具、`tool-mastery.md` 工具熟练度、`tool-material-traits.md` 材料特性推导、`tool-extra-slots.md` 改装槽扩展、`modular-armor.md` 组装护甲 |
| 装备与随身 | `powered-suit.md` 充能动力服、`accessory-slots.md` 饰品栏、`accessory-trinkets.md` 饰品与配方折扣、`offhand-slot.md` 副手、`dual-wield-combat.md` 双持与格挡、`expedition-pack.md` 远行背囊、`backpacks.md` 分级背包、`field-bedroll.md` 睡袋 |
| 建造工具 | `drawbridge.md` 伸缩桥与方块装置、`area-builder.md` 区域建造器、`builder-wand.md` 延展建造杖、`blueprint-projection.md` 蓝图投影 |
| 引导与奖励 | `quest-guidance.md` 任务书引导、`reward-bags.md` 奖励袋、`coin-exchange.md` 代币兑换、`guide-pages.md` 图文指南、`trophies.md` 成就与奖杯、`puzzle-vaults.md` 谜题宝库 |
| 查询与便利 | `recipe-lookup.md` 配方查询、`process-diagrams.md` 工艺流程图、`look-at-info.md` 准星信息、`map-waypoints.md` 地图与路标、`inventory-sorting.md` 背包整理与制作便利、`find-item.md` 附近查找、`claims-and-homes.md` 领地、队伍与回家点 |
| 危险与防御 | `night-darkness.md` 夜晚与照明、`elite-mobs.md` 精英敌人、`mob-variants.md` 生物变种、`hostile-fauna.md` 新生物、`neutral-anger.md` 中立生物的守护、`base-turrets.md` 基地防御炮台 |
| 杂项道具 | `utility-blocks.md` 便利方块合集、`misc-gadgets.md` 杂项小道具 |
| 建筑装饰 | `block-variants.md` 方块变体、`frame-blocks.md` 框架方块、`shape-cutting.md` 形状切割、`micro-tiles.md` 微型方块、`display-furniture.md` 展示与家具、`animated-doors.md` 动画门、`catwalks.md` 走道与梯架、`floodlights.md` 探照灯、`floor-markings.md` 地面标线 |

## 建议的首版范围

优先：组装工具、饰品栏、副手、分级背包、任务书引导、配方查询、准星信息、地图与路标、背包整理、夜晚与照明、遗物箱。这些直接服务 G0 至 G4 的试玩目标。

其余篇目在主线试玩跑通后按需排期。形状切割、微型方块明确建议留给扩展。
