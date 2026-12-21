//! 试验地块后期内容组（world-pocket-plots-later）：天空与天气、中心标记、地层编辑与预设、
//! 空域模式、门重连与重置。全程整数；只改观感与地块内状态，不影响主世界。

use crate::world_pocket_plots::PLOT_SIZE;

/// 地层编辑台最多的层数。
pub const MAX_LAYERS: usize = 8;

/// 地块天空外观，只改观感，不改任何设备规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    /// 本土昼空。
    Day,
    /// 外域昏空。
    Dusk,
    /// 星空。
    Stars,
}

/// 地块天气：晴、雨、雪，只在地块内生效。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    /// 晴。
    Clear,
    /// 雨。
    Rain,
    /// 雪。
    Snow,
}

/// 天空面板是否影响设备规则：恒为 false。
pub const fn sky_changes_rules(_sky: Sky) -> bool {
    false
}

/// 天气是否影响地块外：恒为 false。
pub const fn weather_leaks_outside(_w: Weather) -> bool {
    false
}

/// 地块中心标记的水平位置：`min` 是地块可用空间最小角，取边长一半处；高度由调用方定。
pub const fn center_marker(min: [i64; 3]) -> [i64; 2] {
    [min[0] + PLOT_SIZE / 2, min[2] + PLOT_SIZE / 2]
}

/// 地层材质：对应 `plot_layer_{stone,dirt,sand,water}` 四种预设，也是编辑台允许的全部材质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// 岩石。
    Stone,
    /// 泥土。
    Dirt,
    /// 沙。
    Sand,
    /// 浅水。
    Water,
}

impl Layer {
    /// 预设方块的分片标识。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Stone => "base:plot_layer_stone",
            Self::Dirt => "base:plot_layer_dirt",
            Self::Sand => "base:plot_layer_sand",
            Self::Water => "base:plot_layer_water",
        }
    }
    fn code(self) -> char {
        match self {
            Self::Stone => 's',
            Self::Dirt => 'd',
            Self::Sand => 'a',
            Self::Water => 'w',
        }
    }
    fn from_code(c: char) -> Option<Self> {
        Some(match c {
            's' => Self::Stone,
            'd' => Self::Dirt,
            'a' => Self::Sand,
            'w' => Self::Water,
            _ => return None,
        })
    }
}

/// 一层：材质与厚度（方块数，至少 1）。
pub type Band = (Layer, u8);

/// 地层编辑失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// 超过 8 层。
    TooManyLayers,
    /// 某层厚度为 0。
    ZeroThickness,
    /// 总厚度超过地块边长。
    TooTall,
}

/// 校验自定义地层（自下而上）：最多 8 层、每层至少 1 格、总厚度不超过地块边长。
pub fn validate_layers(bands: &[Band]) -> Result<u32, EditError> {
    if bands.len() > MAX_LAYERS {
        return Err(EditError::TooManyLayers);
    }
    if bands.iter().any(|b| b.1 == 0) {
        return Err(EditError::ZeroThickness);
    }
    let total: u32 = bands.iter().map(|b| u32::from(b.1)).sum();
    if i64::from(total) > PLOT_SIZE {
        return Err(EditError::TooTall);
    }
    Ok(total)
}

/// 整套预设：地层、天空、天气与空域开关。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    /// 地层自下而上；空域模式下忽略。
    pub bands: Vec<Band>,
    /// 天空。
    pub sky: Sky,
    /// 天气。
    pub weather: Weather,
    /// 空域模式：只留边界。
    pub void: bool,
}

/// 把预设写成文本，随蓝图一起导出：`<层码><厚度>…|<天空>|<天气>|<空域>`。
pub fn export_preset(p: &Preset) -> String {
    let bands: String = p.bands.iter().fold(String::new(), |mut acc, (l, t)| {
        acc.push_str(&format!("{}{t}", l.code()));
        acc
    });
    let sky = match p.sky {
        Sky::Day => 'd',
        Sky::Dusk => 'k',
        Sky::Stars => 's',
    };
    let wx = match p.weather {
        Weather::Clear => 'c',
        Weather::Rain => 'r',
        Weather::Snow => 'n',
    };
    format!("{bands}|{sky}|{wx}|{}", u8::from(p.void))
}

/// 读回导出的文本；格式不符或地层不合法返回 `None`。
pub fn import_preset(text: &str) -> Option<Preset> {
    let parts: Vec<&str> = text.split('|').collect();
    let [b, s, w, v] = parts[..] else { return None };
    let mut bands = Vec::new();
    let mut rest = b;
    while let Some(c) = rest.chars().next() {
        let layer = Layer::from_code(c)?;
        rest = &rest[1..];
        let n = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        bands.push((layer, rest[..n].parse().ok()?));
        rest = &rest[n..];
    }
    validate_layers(&bands).ok()?;
    let sky = match s {
        "d" => Sky::Day,
        "k" => Sky::Dusk,
        "s" => Sky::Stars,
        _ => return None,
    };
    let weather = match w {
        "c" => Weather::Clear,
        "r" => Weather::Rain,
        "n" => Weather::Snow,
        _ => return None,
    };
    let void = match v {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    Some(Preset {
        bands,
        sky,
        weather,
        void,
    })
}

/// 实际生成的地层：空域模式下为空，只留边界。
pub fn effective_bands(p: &Preset) -> &[Band] {
    if p.void {
        &[]
    } else {
        &p.bands
    }
}

/// 地块门重连的结果：门拆除后在新位置连回原地块，地块内容原样保留。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relink {
    /// 重连到的地块编号。
    pub plot: u64,
    /// 新门位置。
    pub door: [i64; 3],
    /// 地块内容是否保留，恒为 true。
    pub contents_kept: bool,
}

/// 把地块 `plot` 的门重连到新位置。
pub const fn relink_door(plot: u64, new_door: [i64; 3]) -> Relink {
    Relink {
        plot,
        door: new_door,
        contents_kept: true,
    }
}

/// 地块状态：设备数与当前地层。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlotState {
    /// 地块内设备数。
    pub devices: u32,
    /// 当前地层；`None` 表示等待重新选择。
    pub bands: Option<Vec<Band>>,
}

/// 重置：清空地块内设备并等待重新选地层；主世界与蓝图不受影响（本函数只触及地块状态）。
pub fn reset_plot(_old: &PlotState) -> PlotState {
    PlotState {
        devices: 0,
        bands: None,
    }
}
