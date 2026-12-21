# mw-keymap

按键动作的登记、场景分层、冲突判定，以及扩展的接入口。本包不依赖任何项目包。

## 扩展怎样接入

玩法包依赖本包，提供一个装配函数：

```rust
use mw_keymap::{ActionDef, Extensions, Scene};

pub fn actions(ext: &mut Extensions) {
    let _ = ext.register(ActionDef {
        id: "demo:flip".into(),          // 命名空间:名称
        name: "翻面".into(),             // 本地化键名或现成文字
        scene: Scene::Play,
        suggested: "KeyG".into(),        // 被占用时默认不绑
    });
    ext.add_block_item("demo:panel", "demo:flip"); // 对着这个方块按 R 时列出
    ext.subscribe("demo", |trigger| {
        // trigger.action 是动作 id，trigger.target 是指着的方块（可能没有）
    });
}
```

桌面客户端在 `client/desktop/src/extensions.rs` 的 `build` 里调用装配函数。

## 触发来源

绑定的键、按住弹出的轮盘、动作搜索、对着方块的交互菜单，四处走同一条路。

## 约束

- 回调在客户端主线程执行。要改世界就发既有的动作或命令，单机与联机才一致。
- 按键触发目前只认 `Global` 和 `Play` 两层；`Window`、`Vehicle`、`Tool` 层的动作可以登记和改键，但还不会由按键触发。
- 自带动作（`mw:` 开头）不经过这个接口。

## WASM 模组怎样接（Issue #1047）

在 WASM 宿主那一侧做一层转接即可，本包不需要改：模组声明的动作转成 `ActionDef` 调
`register`（命名空间用模组自己的），菜单项调 `add_block_item`，再用 `subscribe` 订阅该命名空间，
把 `Trigger` 的动作 id、方块名和坐标传进模组。冲突处理和改键界面自动生效，模组不接触物理键。
