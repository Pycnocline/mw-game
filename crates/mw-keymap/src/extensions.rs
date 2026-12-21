//! 扩展的接入口：登记动作、给机器添菜单项、订阅“动作被触发”。
//!
//! 玩法包只依赖本包，写一个 `fn(&mut Extensions)` 把下面三件事做完，宿主装配时调用它。
//! 回调在客户端主线程上执行，只收到发生了什么；要改世界必须走既有的动作或命令接口，
//! 不能在回调里直接改状态。用法见包目录下的 `README.md`。

use crate::{ActionDef, Keymap, RegisterError};

/// 触发时准星指着的方块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// 方块名，`命名空间:名称`。
    pub block: String,
    /// 方块坐标。
    pub pos: [i32; 3],
}

/// 一次“动作被触发”。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    /// 动作 id。
    pub action: String,
    /// 指着的方块；什么也没对着时为 `None`。
    pub target: Option<Target>,
}

type Listener = Box<dyn FnMut(&Trigger)>;

/// 扩展登记的全部内容。
#[derive(Default)]
pub struct Extensions {
    catalog: Keymap,
    /// `(方块名, 动作 id)`。
    block_items: Vec<(String, String)>,
    /// `(命名空间, 回调)`。
    listeners: Vec<(String, Listener)>,
}

impl Extensions {
    /// 登记一个动作。
    pub fn register(&mut self, def: ActionDef) -> Result<(), RegisterError> {
        self.catalog.register(def)
    }

    /// 对着 `block` 打开交互菜单时多列出 `action` 一项。
    pub fn add_block_item(&mut self, block: &str, action: &str) {
        self.block_items
            .push((block.to_string(), action.to_string()));
    }

    /// 订阅一个命名空间下所有动作的触发。
    pub fn subscribe(&mut self, namespace: &str, listener: impl FnMut(&Trigger) + 'static) {
        self.listeners
            .push((namespace.to_string(), Box::new(listener)));
    }

    /// 把登记的动作装进键位表；已经装过的跳过，撞上自带动作 id 的也跳过。
    pub fn install(&self, keys: &mut Keymap) {
        for def in self.catalog.actions() {
            let _ = keys.register(def.clone());
        }
    }

    /// 这个方块的菜单项，按添加顺序；没登记过的动作 id 不出现。
    pub fn block_items<'a>(&'a self, block: &'a str) -> impl Iterator<Item = &'a ActionDef> + 'a {
        self.block_items
            .iter()
            .filter(move |(b, _)| b == block)
            .filter_map(|(_, id)| self.catalog.action(id))
    }

    /// 把触发交给订阅了这个命名空间的回调；没有人订阅时返回 `false`。
    pub fn fire(&mut self, trigger: &Trigger) -> bool {
        let Some((namespace, _)) = trigger.action.split_once(':') else {
            return false;
        };
        let mut heard = false;
        for (ns, listener) in &mut self.listeners {
            if ns == namespace {
                listener(trigger);
                heard = true;
            }
        }
        heard
    }
}
