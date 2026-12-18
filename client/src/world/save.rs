use super::{grid, BTreeMap, Block, Cell, Deserialize, Factory, Serialize, Vec3, World};

// Persist only player-owned data and the engine checkpoint. Connection paths,
// undo history and the renderer's temporary revision are rebuilt on load.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldSave {
    version: u32,
    blocks: Vec<(Cell, Block)>,
    power: bool,
    eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    flying: bool,
    factory: String,
}

impl World {
    pub fn save(&self) -> String {
        serde_json::to_string(&WorldSave {
            version: 1,
            blocks: self.blocks.iter().map(|(&k, &v)| (k, v)).collect(),
            power: self.power,
            eye: self.eye.to_array(),
            yaw: self.yaw,
            pitch: self.pitch,
            flying: self.flying,
            factory: self.factory.save(),
        })
        .expect("serializable world")
    }

    pub fn restore(text: &str) -> Result<Self, String> {
        if text.len() > 512 * 1024 {
            return Err("工场存档过大".into());
        }
        let save: WorldSave = serde_json::from_str(text).map_err(|_| "工场存档格式错误")?;
        if save.version != 1 || save.blocks.len() > 20 * 17 * 14 {
            return Err("工场存档版本或大小无效".into());
        }
        let mut blocks = BTreeMap::new();
        let mut machines = Vec::new();
        for (pos, block) in save.blocks {
            if !grid::inside(pos) || blocks.insert(pos, block).is_some() {
                return Err("方块坐标无效或重复".into());
            }
            if block.machine() {
                if machines.contains(&block) {
                    return Err("工场存档包含重复的设备".into());
                }
                machines.push(block);
            }
        }
        let factory = Factory::restore(&save.factory)?;
        let mut world = Self::from_grid(blocks, factory, save.power);
        world.links = world.refresh_routes();
        if world.view()["links"] != world.links {
            return Err("存档中的连接状态与方块布局不符".into());
        }
        world.place_eye(Vec3::from_array(save.eye));
        if world.body_collides()
            || !save.yaw.is_finite()
            || !save.pitch.is_finite()
            || save.pitch.abs() > std::f32::consts::FRAC_PI_2
        {
            return Err("存档中的位置或视角无效".into());
        }
        world.yaw = save.yaw;
        world.pitch = save.pitch;
        world.flying = save.flying;
        Ok(world)
    }
}
