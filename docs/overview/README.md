# mw-game 模块总览（内部开发用）

**依据**　总览以 main 分支 `1368028` 为基准，内容登记与装配按 #974 更新。凡写“已接入游戏”，指能从桌面客户端的 `mw-play` 一路依赖到该包。写“未接线”，指规则和测试已有，但游戏进程还没有调用它。数字（行数、测试数）由脚本统计，会随代码变化，仅作量级参考。

## 游戏是什么

mw-game 是第一人称体素沙盒底座，丰富的内容以模组（玩法包）运行在其上，工业工厂是其中第一个、也是最大的玩法包，先底座后工厂（[决策 0007](../decisions/0007-platform-and-dlc.md)）。目前的桌面试玩里两者还没有分开装载：玩家在程序生成的方块世界里挖矿、放方块、搭机器和管线，用电网供电，一步步从手工做到大型工厂。当前能玩的是桌面单人试玩（标题菜单、新建与继续世界、生存与创造、背包与合成、机器与电力、物流管线、库网），以及一条与它共用规则的“齿轮产线”回放验证。联机、网页控制台、魔法线、终局巨构等大量规则已写成无图形的库，还没接进游戏。

## 文档目录

| 文件 | 内容 |
| --- | --- |
| 本页 | 总览、分层图、依赖方向、阅读指引 |
| [modules-world.md](modules-world.md) | 世界、生成、存档层的包 |
| [modules-industry.md](modules-industry.md) | 电力、机器、物流、库网、产线等工业层的包 |
| [modules-rules.md](modules-rules.md) | 生物、成长、战斗、经济等规则库，以及内容数据与界面模型 |
| [modules-client.md](modules-client.md) | 客户端各包，以及联机、验证与开发工具 |
| [dataflow.md](dataflow.md) | 启动到进世界、区块流式加载、挖放、机器与电网、存档五条数据流 |
| [content-and-packs.md](content-and-packs.md) | 内容数据与资源包怎么组织 |
| [status.md](status.md) | 完成度总表，对照设计清单 |
| [conventions.md](conventions.md) | 分支、PR、CI、命名检查、模块边界规则 |

## 整体分层

```mermaid
flowchart TB
  subgraph L7[入口与工具]
    desktop[mw-desktop 桌面入口]
    sim[mw-simulator 命令行回放]
    demo[mw-demo 浏览器原型]
    mcp[mw-mcp 遥测服务]
    net[network 加密连接原型]
  end
  subgraph L6[客户端层 client/]
    play[mw-play 一局游戏]
    gfx[mw-graphics 渲染]
    uip[mw-uipaint 界面绘制]
    stream[mw-stream 区块流式加载]
    player[mw-player 玩家手感]
    chat[mw-chat / mw-map]
    scene[mw-scene 场景与网格格式]
  end
  subgraph L5[内容与界面模型]
    content[mw-content 内容数据]
    sandbox[mw-sandbox 基础沙盒内容]
    items[mw-items 物品与配方接口]
    ui[mw-ui 界面模型]
    mui[mw-machine-ui]
  end
  subgraph L4[工业与规则层]
    machine[mw-machine 机器]
    logi[mw-logistics 物流]
    vault[mw-vault + vault-site 库网]
    power[mw-power 电网]
    rules[生物 魔法 终局 战斗 经济 等规则库<br/>多数未接线]
  end
  subgraph L3[存档与生成]
    save[mw-save]
    worldgen[mw-worldgen]
    fluid[mw-fluidfield]
  end
  subgraph L2[世界核心]
    world[mw-world 体素世界]
  end
  desktop --> play & gfx & uip & chat & mui
  play --> stream & player & machine & logi & vault & save & worldgen
  play --> modmachine[mw-mod-machine] --> content
  gfx --> scene
  stream --> world
  content --> sandbox & machine & vault & items
  sandbox --> items & world
  machine --> power & logi & save & world & items & sandbox
  vault --> items & world & worldgen
  logi --> power & world
  save --> world
  worldgen --> world & fluid
  sim --> core[mw-core / mw-industry]
  demo --> factory[mw-machine]
  scene --> factory
```

箭头指向被依赖方。`mw-world`、`mw-power`、`mw-genome` 都不依赖其他项目包。`mw-items` 默认不含物品或配方，沙盒和扩展包各自提供数据。图形、窗口、音频只出现在 `mw-graphics`、`mw-uipaint`、`mw-desktop` 三个包里。

## 三条核心设计原则

1. **模拟与渲染分开。** 规则全是整数运算，时间用毫秒整数，不读系统时钟，不用随机数发生器以外的非确定来源。同一份输入在任何机器上得到同一结果，才能做回放对照、离线结算和以后的联机。
2. **世界只有一个写入者。** 玩家、机器、流体都只“提出改动”，由游戏会话统一写入世界并发出变更事件。
3. **规则库不认识彼此的内部。** 跨包只走公开类型和 trait（例如机器通过 `MachineView`/`ItemIo` 与外界交互，电网通过 `PowerClient`，存档通过 `Persist`）。依赖方向由 `tools/check_structure.py` 在 CI 里强制，详见 [conventions.md](conventions.md)。

## 规模速览

以下规模数字保留 `1368028` 的统计口径。#974 的物品与配方数量见[各包数据表](content-and-packs.md)。

- 项目内的包 50 余个：`crates/` 下 48 个，`client/` 下 8 个包加 `mw-scene`，`apps/` 3 个，`network/` 1 个，另有浏览器原型 `demo/`、网页控制台前端 `web/`。
- 29 个 `crates/` 下的包目前没有任何别的包依赖它们，即“规则库已完成、等待接线”，名单见 [status.md](status.md)。
- 当时内容登记册约 2695 条设计条目，游戏内有 276 个方块、69 个物品加 160 个库网物品、55 加 161 条配方。

## 怎么用这套文档讨论

- 想知道“某件事该改哪个包”：先看本页分层图，再到对应 modules 文件查那个包的“做什么、不做什么”。
- 想知道“能不能交给别人独立做”：看各包的“依赖与被依赖”和“负责方”，零依赖的规则库最适合独立开发。
- 想知道“还差什么”：直接看 [status.md](status.md)。
