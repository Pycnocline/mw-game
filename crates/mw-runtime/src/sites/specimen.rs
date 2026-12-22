//! 站点与背包之间搬带附加数据的个体：视图实现 [`Specimens`]，宿主据此核对并下命令。
//! 附加数据的编码由实现方与物品约定，宿主只原样搬运。

/// 物品附加数据里个体基因组的键名。
pub const SPECIMEN_DATA: &str = "individual.genome";

/// 一条站点命令（操作名与参数）。
pub type Command = (String, String);

/// 能交出和收下个体的站点视图。
pub trait Specimens {
    /// 现在能取出的第一只：物品名、附加数据、取出命令。`female` 为 `None` 时不分性别。
    fn specimen_take(&self, female: Option<bool>) -> Option<(&'static str, Vec<u8>, Command)>;
    /// 收下这件个体要下的命令；不收、数据损坏或放不下为 `None`。
    fn specimen_put(&self, item: &str, data: &[u8]) -> Option<Command>;
}
