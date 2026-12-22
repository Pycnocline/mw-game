# 工业核心：各座工厂的专用条目

[详细内容清单](content.md) 的分册，约定同那一篇。按厂分节，每座厂一节。厂房怎么围合、什么条件开工见 [电路篇](circuits.md) 第 2 节。数值都是暂定。

## 17 电池厂

信息时代的厂。进料是镍粉、锂盐、石墨粉、铝板、铜板、隔膜、钢板和石脑油，出二级电池组，八个电池组装一个二级储能柜。锂盐由黏土离心分出；石墨粉用焦炭粉碎，或用煤粉慢做；隔膜用塑料板，或用布慢做。

| id | 名称 | 档位 | 一句话作用 | 来源篇 |
| --- | --- | --- | --- | --- |
| base:plant_terminal_battery | 电池厂房终端 | — | 围合厂房的终端，洁净和排风达标就开工 | circuits |
| base:battery_mixer_t5 | 搅拌机 | t5 | 厂房内设备，镍粉、锂盐和石墨粉搅成电极浆料 | circuits |
| base:battery_coater_t5 | 涂布机 | t5 | 厂房内设备，浆料涂上铝箔铜箔烘干成极卷 | circuits |
| base:battery_calender_t5 | 辊压机 | t5 | 厂房内设备，把极卷压实 | circuits |
| base:battery_slitter_t5 | 分切机 | t5 | 厂房内设备，宽极卷切成窄极片 | circuits |
| base:battery_winder_t5 | 卷绕机 | t5 | 厂房内设备，极片夹隔膜卷成卷芯 | circuits |
| base:battery_filler_t5 | 注液机 | t5 | 厂房内设备，卷芯装壳注入电解液 | circuits |
| base:battery_formation_t5 | 化成架 | t5 | 厂房内设备，成批充放电分容 | circuits |
| base:battery_packer_t5 | 成组线 | t5 | 厂房内设备，八只电芯装成一个电池组 | circuits |
| base:lithium_salt | 锂盐 | — | 黏土里分出的锂料，配正极和电解液 | circuits |
| base:graphite_powder | 石墨粉 | — | 焦炭或煤粉做的负极料 | circuits |
| base:separator_film | 隔膜 | — | 塑料板或布做的电芯隔层 | circuits |
| base:electrode_slurry | 电极浆料 | — | 涂布用的浆料 | circuits |
| base:electrode_coil | 涂布极卷 | — | 涂好烘干的宽极卷 | circuits |
| base:pressed_coil | 辊压极卷 | — | 压实后的极卷 | circuits |
| base:electrode_strip | 极片 | — | 分切好的窄极片 | circuits |
| base:cell_core | 卷芯 | — | 极片和隔膜卷成的芯 | circuits |
| base:green_cell | 待化成电芯 | — | 注好液、还没充过电的电芯 | circuits |
| base:battery_cell | 动力电芯 | — | 化成分容合格的电芯 | circuits |
