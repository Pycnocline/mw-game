# mw-command

指挥台俯视指挥的纯规则，只依赖 `glam`。

- `Rig`：绕注视点平移、旋转、缩放，倾斜与正俯视切换；`ray` 把鼠标位置换成世界里的射线。
- `Area`、`Marks`：框选出的水平矩形与已标清单。
- `POST_BLOCK`：指挥台方块名。

世界读取、按键和绘制归宿主（桌面端见 `client/desktop/src/voxel_app/command.rs`）。
指挥台方块与配方在 `mw-packs` 的方块状态包里。以后的施工单也加在本包，单机与服务端共用。
