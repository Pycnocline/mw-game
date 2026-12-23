# 光影验收景观

八处固定景观，用来在同一地形、机位、时刻和天气下比较画质与耗时。地形和植被由 `mw_worldgen::Vista` 生成，几百格外也是真方块；房屋、灯和家具由 `mw-showcase` 摆放。

```sh
cd client
cargo run --release --locked -p mw-showcase -- --out /tmp/vista --vista all
MW_VISTA=/tmp/vista/red-headland cargo run --release --locked -p mw-desktop -- --snapshot out.png --high
```

- `--vista` 也接受单个标识。已有同名目录时直接报错，不覆盖。
- 目录名就是标识，截图按它取机位，别改名。`MW_SIZE=1280x720` 改画面大小，`MW_GLOW=1` 打开光晕，`MW_BLUR=1` 打开前后都虚的拍照景深，`MW_BLUR=play` 是游戏里只虚背景的那种，`MW_HOURS=15.5` 临时换个时刻（`MW_DEMO` 的场景也认），`MW_CLOUDS=2100` 换头顶的一片云（云已经飘了多少秒）。
- `MW_UPSCALE=own:67,general:100` 依次用几种“算法:比例”各拍一套，文件名带上算法和比例；只写一种时文件名不变。
- `MW_MIRROR=1` 在机位四周搭一个倒影对照用的小院：前面一堵金属墙，背后有树叶、木板和砖；也可以写方块名换墙的材料，如 `base:volcanic_glass`。`MW_MIRROR=lamps` 改搭一间封顶的暗屋，有柱子和很多灯；`MW_MIRROR=hut` 搭一间地下遗迹的入口小屋，看暗处和嵌在地里的灯。`window`、`cave`、`colors` 是看全局光照的开窗房间、洞口和彩色墙院子，`MW_GI=0` 关掉全局光照。`MW_TRACE=0` 关掉网格里的倒影和灯光遮挡，`MW_TRACE=96:2:2` 是步数、倒影每像素射线数和每像素查几盏灯。
- `MW_STEPS=24` 先往前走 24 帧，最后四帧存成 `-3` 到 `-0`，停稳后再存一张静止图。比较走动时的画质用前四张。风一直在吹，最后一张总在第 0 秒，与参考图同一时刻。
- 录像用 `MW_FILM=帧数:每秒帧数:每秒前进格:每秒转度:抬高格:每秒低头度`，后面几项可以不写，存成一串编号的图；低头到 20 度为止。`MW_SWAP=x,y,z,方块名,第几秒` 在拍到半路时换一格方块，如 `-8,74,2,air,3` 熄掉暗屋的火把，多个用分号隔开。
- 看高空用 `MW_FLY=x,z,偏航,俯仰:高度,高度` 代替 `MW_VISTA`：新开一个世界，飞到这些高度各拍一张，如 `MW_FLY=400,900,0,-12:100,200,350,600`。`MW_WEATHER=rain` 换成雨天。
- 看云和载具舱内的关系用 `MW_VEHICLES=airship,1,1 MW_ABOARD=高度,时刻`：在这个高度搭一艘飞艇，镜头站在舱里，如 `MW_ABOARD=305,16.7`。
- 拍功能试玩的场景用 `MW_TRIAL=场景标识:x,y,z,偏航,俯仰,时刻` 代替 `MW_VISTA`，镜头站在给定的位置，用来对照试玩时的截图。
- 生成的目录也能放进游戏的 `worlds/` 里走动。

| 标识 | 看什么 |
| --- | --- |
| `lamp-room` | 一盏灯照亮的暗室，门外夜空 |
| `lantern-pond` | 两层水面、逆光倒影、水边灯 |
| `golden-village` | 日落金云、四层远山、近处暗部 |
| `red-headland` | 低太阳、穗状植物透光、海雾 |
| `rain-valley` | 雨幕、光柱、几百格外的林子和湖 |
| `dawn-meadow` | 低太阳照湿草地、树林剪影 |
| `misty-river` | 俯瞰河湾、分层晨雾、成片草 |
| `moon-cove` | 月夜海面、石崖、远处孤石 |

机位、时刻、天气和视距只在 `crates/mw-worldgen/src/vista/view.rs` 定义。改动景观后，旧截图不能再与新截图逐像素比较。
