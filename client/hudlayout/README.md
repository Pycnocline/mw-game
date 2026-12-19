# mw-hudlayout：界面层叠与遮挡框架

屏幕上所有界面元素（快捷栏、状态行、提示、聊天、背包面板、弹窗）共用一套层级和避让规则，
避免文字被快捷栏盖住、面板下面的元素还能被点到。

- 公开接口：`Layer`（层级）、`Rect`、`Stage`（每帧新建，登记元素）、`Shift`（避让方向）。
- 用法：固定位置的元素先 `reserve`，可挪动的元素再 `place`；`paint_order` 给绘制顺序，
  `topmost_at`/`input_blocked_at` 给点击归属。
- 依赖：无，不认识 egui。桌面端的接线在 `client/desktop/src/overlay/stage.rs`。
- 新增界面元素时：先选 `Layer`，再通过 `Stage` 摆放，不要再各自硬编码屏幕坐标去碰别人的位置。
