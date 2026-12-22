//! 动作夹具使用的小型物品与配方表。
pub(super) const ITEMS: &str = r#"{"items":[
 {"key":"bucket","name":"桶","category":"tool","max_stack":16},
 {"key":"bucket_water","name":"水桶","category":"tool","max_stack":16},
 {"key":"bucket_lava","name":"熔岩桶","category":"tool","max_stack":1},
 {"key":"cobble","name":"圆石","category":"block","max_stack":64},
 {"key":"dirt","name":"泥土","category":"block","max_stack":64},
 {"key":"flower","name":"花","category":"block","max_stack":64},
 {"key":"stone","name":"石头","category":"block","max_stack":64},
 {"key":"container_lock","name":"容器锁","category":"block","max_stack":64},
 {"key":"chest","name":"箱子","category":"block","max_stack":64},
 {"key":"slab","name":"半砖","category":"block","max_stack":64},
 {"key":"pick_stone","name":"石镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":3}},
 {"key":"pick_wood","name":"木镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":0,"speed_pct":120,"max_durability":3}},
 {"key":"pick_frail","name":"脆镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":150,"max_durability":1}},
 {"key":"strap","name":"背带","category":"tool","max_stack":4,"expand":{"kind":"strap","slots":9}},
 {"key":"core","name":"增容核","category":"tool","max_stack":1,"expand":{"kind":"core","factor":2}},
 {"key":"satchel","name":"收纳包","category":"tool","max_stack":1,"expand":{"kind":"pack","slots":6}},
 {"key":"axe","name":"斧","category":"tool","max_stack":1,
  "tool":{"kind":"axe","tier":1,"speed_pct":150,"max_durability":3}}
]}"#;

/// 合成格测试用：两块圆石摆成一竖排出一块石头，泥土加圆石无序出两块半砖。
pub(super) const RECIPES: &str = r#"{"recipes":[
 {"id":"stone_pair","output":{"item":"stone"},"shape":["c","c"],"key":{"c":"cobble"}},
 {"id":"slabs","output":{"item":"slab","count":2},"shapeless":["dirt","cobble"]}
]}"#;
