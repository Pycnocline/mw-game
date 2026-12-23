//! 饰品栏规则：5 种槽类、饰品声明可放的槽、同效果类只取最高值，以及首版饰品的效果换算。
//!
//! 全部为整数运算，不依赖时间；同样输入得到同样结果。槽位数量为提案值，见分片 README。

use std::collections::BTreeMap;

/// 槽类。扩展内容只能声明使用这 5 种。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotKind {
    /// 头饰。
    Head,
    /// 项链。
    Necklace,
    /// 戒指。
    Ring,
    /// 腰带。
    Belt,
    /// 护符。
    Charm,
}

impl SlotKind {
    /// 全部槽类。
    pub const ALL: [SlotKind; 5] = [
        SlotKind::Head,
        SlotKind::Necklace,
        SlotKind::Ring,
        SlotKind::Belt,
        SlotKind::Charm,
    ];

    /// 数据里的键名，即 `base:slot_<键名>` 的后缀。
    pub fn key(self) -> &'static str {
        match self {
            SlotKind::Head => "head",
            SlotKind::Necklace => "necklace",
            SlotKind::Ring => "ring",
            SlotKind::Belt => "belt",
            SlotKind::Charm => "charm",
        }
    }

    /// 按键名解析；不在 5 种之内（如“耳环”）返回 `Err`，调用方据此拒绝该饰品。
    pub fn parse(key: &str) -> Result<SlotKind, SlotError> {
        SlotKind::ALL
            .into_iter()
            .find(|s| s.key() == key)
            .ok_or_else(|| SlotError(key.to_owned()))
    }

    /// 该槽类的槽位数（提案值）：戒指 2，其余各 1。
    pub fn capacity(self) -> usize {
        if self == SlotKind::Ring {
            2
        } else {
            1
        }
    }
}

/// 声明了未登记的槽类。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotError(pub String);

/// 一件饰品：放在哪种槽、属于哪个效果类、效果数值。数值的含义随效果类而定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trinket {
    /// 物品 id，例如 `base:trinket_magnet_ring_1`。
    pub id: String,
    /// 可放入的槽类。
    pub slot: SlotKind,
    /// 效果类键名，如 `pull`、`speed`。
    pub class: String,
    /// 效果数值。
    pub value: u32,
}

/// 效果类：吸取半径（格）。
pub const CLASS_PULL: &str = "pull";
/// 效果类：移速加成（百分比）。
pub const CLASS_SPEED: &str = "speed";
/// 效果类：夜视的画面亮度下限。
pub const CLASS_NIGHT: &str = "night_vision";
/// 效果类：挖掘效率加成（百分比）。
pub const CLASS_DIG: &str = "dig";
/// 效果类：坠落伤害减免（百分比）。
pub const CLASS_FALL: &str = "fall";
/// 效果类：谐盾护符（吸收规则在魔法玩法包）。
pub const CLASS_SHIELD: &str = "shield";
/// 效果类：方块交互距离加成（格）。
pub const CLASS_REACH: &str = "reach";
/// 效果类：饿了自动进食（冷却规则在魔法玩法包）。
pub const CLASS_NOURISH: &str = "nourish";
/// 效果类：水下呼吸时长百分比倍率（如 300 表示 3 倍，200 表示 2 倍）。
pub const CLASS_BREATH: &str = "breath";
/// 能戴进护符槽的魔法护符物品与效果。
const MAGIC_CHARMS: [(&str, &str, u32); 4] = [
    ("base:charm_shield", CLASS_SHIELD, 1),
    ("base:charm_reach", CLASS_REACH, 2),
    ("base:charm_nourish", CLASS_NOURISH, 1),
    ("base:potion_breath", CLASS_BREATH, 200),
];
/// 戴进头部饰品槽的呼吸装备与倍率。
const BREATH_HEAD_GEAR: [(&str, u32); 2] =
    [("base:module_gill", 300), ("base:armor_mod_breath", 300)];

/// 本组 11 件首版饰品的数值表：（id 后缀，槽，效果类，数值）。
const TABLE: [(&str, SlotKind, &str, u32); 11] = [
    ("magnet_ring_1", SlotKind::Ring, CLASS_PULL, 5),
    ("magnet_ring_2", SlotKind::Ring, CLASS_PULL, 8),
    ("magnet_ring_3", SlotKind::Ring, CLASS_PULL, 12),
    ("swift_belt_1", SlotKind::Belt, CLASS_SPEED, 10),
    ("swift_belt_2", SlotKind::Belt, CLASS_SPEED, 15),
    ("swift_belt_3", SlotKind::Belt, CLASS_SPEED, 20),
    ("night_visor", SlotKind::Head, CLASS_NIGHT, 8),
    ("miner_ring_1", SlotKind::Ring, CLASS_DIG, 10),
    ("miner_ring_2", SlotKind::Ring, CLASS_DIG, 20),
    ("miner_ring_3", SlotKind::Ring, CLASS_DIG, 30),
    ("featherfall_charm", SlotKind::Charm, CLASS_FALL, 50),
];

/// 取一件首版饰品；`id` 写完整，如 `base:trinket_swift_belt_2`。
pub fn trinket(id: &str) -> Option<Trinket> {
    if let Some(&(_, class, value)) = MAGIC_CHARMS.iter().find(|c| c.0 == id) {
        return Some(Trinket {
            id: id.to_owned(),
            slot: SlotKind::Charm,
            class: class.to_owned(),
            value,
        });
    }
    if let Some(&(_, value)) = BREATH_HEAD_GEAR.iter().find(|c| c.0 == id) {
        return Some(Trinket {
            id: id.to_owned(),
            slot: SlotKind::Head,
            class: CLASS_BREATH.to_owned(),
            value,
        });
    }
    let key = id.strip_prefix("base:trinket_")?;
    let (_, slot, class, value) = TABLE.iter().find(|r| r.0 == key)?;
    Some(Trinket {
        id: id.to_owned(),
        slot: *slot,
        class: (*class).to_owned(),
        value: *value,
    })
}

/// 装备失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipError {
    /// 该槽类的槽位已满。
    Full,
}

/// 玩家的饰品栏。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Loadout {
    worn: BTreeMap<SlotKind, Vec<Trinket>>,
}

impl Loadout {
    /// 戴上一件饰品，放进它声明的槽类；槽位满则失败。
    pub fn equip(&mut self, t: Trinket) -> Result<(), EquipError> {
        let row = self.worn.entry(t.slot).or_default();
        if row.len() >= t.slot.capacity() {
            return Err(EquipError::Full);
        }
        row.push(t);
        Ok(())
    }

    /// 摘下指定 id 的一件饰品，返回是否摘下。
    pub fn unequip(&mut self, id: &str) -> bool {
        for row in self.worn.values_mut() {
            if let Some(i) = row.iter().position(|t| t.id == id) {
                row.remove(i);
                return true;
            }
        }
        false
    }

    fn all(&self) -> impl Iterator<Item = &Trinket> {
        self.worn.values().flatten()
    }

    /// 全部已戴饰品，按槽类顺序、槽内先戴先列；按此顺序重新戴上可还原（存档用）。
    pub fn worn(&self) -> Vec<&Trinket> {
        self.all().collect()
    }

    /// 某效果类生效的数值：同类只取最高的一件，没有则为 `None`。
    pub fn effective(&self, class: &str) -> Option<u32> {
        self.all()
            .filter(|t| t.class == class)
            .map(|t| t.value)
            .max()
    }

    /// 被同类更高数值覆盖、不生效的饰品 id（同值时先戴的生效）。
    pub fn covered(&self) -> Vec<String> {
        let mut out = Vec::new();
        for t in self.all() {
            let top = self.effective(&t.class).unwrap_or(0);
            let first = self.all().find(|u| u.class == t.class && u.value == top);
            if t.value < top || first.is_some_and(|f| f.id != t.id) {
                out.push(t.id.clone());
            }
        }
        out
    }

    /// 移动速度（千分之一单位）：基础值加上移速加成，向下取整。
    pub fn speed(&self, base_milli: u32) -> u32 {
        base_milli * (100 + self.effective(CLASS_SPEED).unwrap_or(0)) / 100
    }

    /// 挖掘效率：基础值加上挖掘加成，向下取整。
    pub fn dig_efficiency(&self, base: u32) -> u32 {
        base * (100 + self.effective(CLASS_DIG).unwrap_or(0)) / 100
    }

    /// 画面亮度：夜视让亮度至少为其下限，不会调低。
    pub fn brightness(&self, base: u32) -> u32 {
        base.max(self.effective(CLASS_NIGHT).unwrap_or(0))
    }

    /// 坠落伤害：按减免百分比扣除，减半时奇数向上取整。
    pub fn fall_damage(&self, dmg: u32) -> u32 {
        dmg - dmg * self.effective(CLASS_FALL).unwrap_or(0) / 100
    }

    /// 是否戴着谐盾护符。
    pub fn shielded(&self) -> bool {
        self.effective(CLASS_SHIELD).is_some()
    }

    /// 方块交互距离加成（格），没有远伸饰品为 0。
    pub fn reach_bonus(&self) -> u32 {
        self.effective(CLASS_REACH).unwrap_or(0)
    }

    /// 是否戴着滋养护符。
    pub fn nourished(&self) -> bool {
        self.effective(CLASS_NOURISH).is_some()
    }

    /// 水下呼吸时长百分比倍率（默认 100）。
    pub fn breath_scale_pct(&self) -> u32 {
        self.effective(CLASS_BREATH).unwrap_or(100)
    }

    /// 按呼吸装备倍率折算后的憋气上限（毫秒）。
    pub fn breath_ms(&self, base: u32) -> u32 {
        (u64::from(base) * u64::from(self.breath_scale_pct()) / 100).min(u64::from(u32::MAX)) as u32
    }

    /// 吸取半径（格），没有吸取饰品为 0。
    pub fn pull_radius(&self) -> u32 {
        self.effective(CLASS_PULL).unwrap_or(0)
    }

    /// 在吸取半径内（含边界、球形）的掉落物下标，按输入顺序。
    pub fn pulled(&self, player: (i32, i32, i32), drops: &[(i32, i32, i32)]) -> Vec<usize> {
        let r = i64::from(self.pull_radius());
        let d2 = |p: &(i32, i32, i32)| {
            let (dx, dy, dz) = (p.0 - player.0, p.1 - player.1, p.2 - player.2);
            i64::from(dx).pow(2) + i64::from(dy).pow(2) + i64::from(dz).pow(2)
        };
        let hit = |p: &(i32, i32, i32)| r > 0 && d2(p) <= r * r;
        (0..drops.len()).filter(|&i| hit(&drops[i])).collect()
    }
}
