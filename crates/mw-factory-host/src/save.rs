//! 工业状态的存档：机器库存与批次、发电机燃料、储能电量，按方块位置存进 `mw-save`。
//!
//! 物品按名称（`items.json` 里的键）存，换了物品表也不会错位。读档时先把状态
//! 停放在工厂里，区块流入、机器方块出现的那一刻再取走，所以读档不必等世界加载完。

use crate::industry::Industry;
use mw_mod_fluidfield::DOMAIN;
use mw_save::StateStore;

const ITEMS: &str = "pipes_items";
const FLUIDS: &str = "pipes_fluids";
const FILTERS: &str = "pipes_filters";
const LISTS: &str = "pipes_lists";
const RULES: &str = "pipes_rules";
const CONTROLLERS: &str = "controllers";
const LIMITS: &str = "pipes_limits";
const DRIVES: &str = "pipes_drives";
const TREES: &str = "pipes_trees";
const NODES: &str = "pipes_nodes";
const FLIGHTS: &str = "pipes_flights";
const ROUTES: &str = "pipes_routes";
const COVERS: &str = "pipes_covers";
const INLINE: &str = "pipes_inline";

impl Industry {
    /// 各管网保存跨区块在途包裹和速率余量，物品与流体使用工场登记名。
    pub fn save_transit(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let items = self.items();
        let packets = self.pipes.save_transit(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        })?;
        let fluid = self
            .fluid_pipes
            .save_transit(|i| self.fluid_key(i).map(String::from))?;
        let filters = self.pipes.save_filters(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        let lists = self.pipes.save_lists(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(FILTERS, &filters)
            .map_err(|e| e.to_string())?;
        store
            .write_state(LISTS, &lists)
            .map_err(|e| e.to_string())?;
        store
            .write_state(CONTROLLERS, &self.controllers.save())
            .map_err(|e| e.to_string())?;
        store
            .write_state(RULES, &self.pipes.save_rules())
            .map_err(|e| e.to_string())?;
        store
            .write_state(LIMITS, &self.pipes.save_limits())
            .map_err(|e| e.to_string())?;
        store
            .write_state(DRIVES, &self.pipes.save_drives())
            .map_err(|e| e.to_string())?;
        let trees = self.pipes.save_trees(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        })?;
        store
            .write_state(TREES, &trees)
            .map_err(|e| e.to_string())?;
        store
            .write_state(NODES, &self.pipes.save_nodes())
            .map_err(|e| e.to_string())?;
        let flights = self.pipes.save_flights(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        let covers = self.covers.save(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(COVERS, &covers)
            .map_err(|e| e.to_string())?;
        let inline = self
            .inline
            .save(|i| items.get(mw_items::ItemId(i)).key.clone());
        store
            .write_state(INLINE, &inline)
            .map_err(|e| e.to_string())?;
        self.save_conveyor(store)?;
        store
            .write_state(FLIGHTS, &flights)
            .map_err(|e| e.to_string())?;
        let routes = self.pipes.save_routes(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(ROUTES, &routes)
            .map_err(|e| e.to_string())?;
        store
            .write_state(ITEMS, &packets)
            .map_err(|e| e.to_string())?;
        store.write_state(FLUIDS, &fluid).map_err(|e| e.to_string())
    }

    /// 保存加工、供电与井口。
    pub fn load_transit(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        match store.read_state(ITEMS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_transit(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的物品管线在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的物品管线在途状态读取失败，已跳过：{e}"),
        }
        match store.read_state(TREES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_trees(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的分叉管网在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的分叉管网在途状态读取失败，已跳过：{e}"),
        }
        match store.read_state(FILTERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_filters(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的管线入口过滤读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线入口过滤读取失败，已跳过：{e}"),
        }
        match store.read_state(LISTS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_lists(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的分拣名单读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的分拣名单读取失败，已跳过：{e}"),
        }
        match store.read_state(CONTROLLERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.load_controllers(&bytes) {
                    eprintln!("存档里的工厂控制器读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的工厂控制器读取失败，已跳过：{e}"),
        }
        match store.read_state(RULES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.load_rules(&bytes) {
                    eprintln!("存档里的管线规则读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线规则读取失败，已跳过：{e}"),
        }
        match store.read_state(LIMITS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_limits(&bytes) {
                    eprintln!("存档里的管线限量读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线限量读取失败，已跳过：{e}"),
        }
        match store.read_state(DRIVES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_drives(&bytes) {
                    eprintln!("存档里的管线驱动读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的管线驱动读取失败，已跳过：{e}"),
        }
        match store.read_state(NODES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pipes.load_nodes(&bytes) {
                    eprintln!("存档里的传输节点读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的传输节点读取失败，已跳过：{e}"),
        }
        match store.read_state(FLIGHTS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_flights(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的传输节点在途货物读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的传输节点在途货物读取失败，已跳过：{e}"),
        }
        match store.read_state(ROUTES) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .pipes
                    .load_routes(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的调度网读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的调度网读取失败，已跳过：{e}"),
        }
        match store.read_state(COVERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .covers
                    .load(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的机器面件读不出，已跳过：{e}");
                }
                self.load_cover_rules();
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的机器面件读取失败，已跳过：{e}"),
        }
        match store.read_state(INLINE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .inline
                    .load(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的直插方块读不出，已跳过：{e}");
                }
                self.load_inline_rules();
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的直插方块读取失败，已跳过：{e}"),
        }
        self.load_conveyor(store);
        match store.read_state(FLUIDS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .fluid_pipes
                    .load_transit(&bytes, |key| self.shop.fluid_id(key))
                {
                    eprintln!("存档里的流体管线在途状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的流体管线在途状态读取失败，已跳过：{e}"),
        }
        Ok(())
    }

    /// 保存加工、供电与井口。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.shop.save_blocks(store);
        if let Some(w) = &self.wells {
            if let Err(e) = w.save(store) {
                failed.push((DOMAIN.to_string(), e));
            }
        }
        failed
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原。没存过的域保持原样；读不出的域记在返回值里，工厂不受影响。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut problems = self.shop.load_blocks(store);
        if let Some(w) = &self.wells {
            if let Err(e) = w.load(store) {
                problems.push(format!("{DOMAIN}：{e}"));
            }
        }
        problems
    }
}
