//! 音效：把每帧的游戏状态变化翻译成 `mw-audio` 的提示。
//!
//! 只读游戏，不改游戏。真正出声的后端是 [`Backend`]：目前接的是丢弃一切的 [`Silent`]，
//! 声卡后端实现 `Backend` 后换进来即可，上面的规则不用动。

use glam::Vec3;
use mw_audio::{surface_of, Backend, Cue, Mixer, Play, Sound, SoundTable, Stepper, Surface};
use mw_play::{FrameOutput, VoxelGame};
use mw_player::MiningEvent;
use mw_world::{BlockPos, BlockRegistry};

mod weather;

/// 不出声的后端。
pub struct Silent;

impl Backend for Silent {
    fn play(&mut self, _: &Play) {}
}

/// 挖掘中每隔多久响一下，秒。
const DIG_EVERY: f32 = 0.28;

pub struct Sfx {
    pub mixer: Mixer,
    backend: Box<dyn Backend>,
    stepper: Stepper,
    last_pos: Option<Vec3>,
    was_ground: bool,
    was_liquid: bool,
    fall_speed: f32,
    /// 上一帧的生命值；第一帧之前为空，免得一开局就当成受伤。
    health: Option<u32>,
    eating: f32,
    dig_timer: f32,
    dig_surface: Surface,
    weather: weather::WeatherSound,
}

impl Default for Sfx {
    fn default() -> Self {
        Self::new(SoundTable::default(), Box::new(Silent))
    }
}

fn surface_at(game: &VoxelGame, p: BlockPos) -> Surface {
    game.block(p)
        .and_then(|b| game.registry().def(b))
        .map_or(Surface::Stone, |d| surface_of(&d.name))
}

impl Sfx {
    /// 打开音效：读资源包的 `sounds.txt`，接声卡。没有声卡或设了 `MW_MUTE` 就接不出声的后端。
    pub fn open(pack: Option<std::path::PathBuf>) -> Self {
        let table = pack
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("sounds.txt")).ok())
            .map(|t| SoundTable::parse(&t))
            .unwrap_or_default();
        let backend: Box<dyn Backend> = if std::env::var_os("MW_MUTE").is_some() {
            Box::new(Silent)
        } else {
            let mut speaker = mw_audio_out::FallbackSpeaker::open(None, pack);
            if let Some(msg) = speaker.take_notice() {
                eprintln!("{msg}");
            }
            Box::new(speaker)
        };
        Self::new(table, backend)
    }

    /// 将设置中的总音量、六通道音量与失焦静音同步到混音器。
    pub fn apply_settings(&mut self, settings: &mw_ui::Settings) {
        use mw_audio::Channel;
        use mw_ui::settings::audio::SoundChannel;
        self.mixer.set_master(settings.master_volume);
        self.mixer.set_mute_unfocused(settings.audio.mute_unfocused);
        for (ui_ch, audio_ch) in [
            (SoundChannel::Music, Channel::Music),
            (SoundChannel::Ambient, Channel::Ambient),
            (SoundChannel::Blocks, Channel::Blocks),
            (SoundChannel::Movement, Channel::Movement),
            (SoundChannel::Creatures, Channel::Creatures),
            (SoundChannel::Ui, Channel::Ui),
        ] {
            self.mixer
                .set_channel(audio_ch, settings.audio.channel_volume(ui_ch));
        }
    }

    /// 更新窗口聚焦状态，配合失焦静音开关生效。
    pub fn set_focused(&mut self, focused: bool) {
        self.mixer.set_focused(focused);
    }

    /// 取出一次性的后端状态提示（如音频设备断开回退到无声模式）。
    pub fn take_notice(&mut self) -> Option<String> {
        self.backend.take_notice()
    }

    pub fn new(table: SoundTable, backend: Box<dyn Backend>) -> Self {
        Self {
            mixer: Mixer::new(table),
            backend,
            stepper: Stepper::default(),
            last_pos: None,
            was_ground: true,
            was_liquid: false,
            fall_speed: 0.0,
            health: None,
            eating: 0.0,
            dig_timer: 0.0,
            dig_surface: Surface::Stone,
            weather: weather::WeatherSound::default(),
        }
    }

    #[cfg(test)]
    fn mixer_has_sound(&self, key: &str) -> bool {
        self.mixer.has_sound(key)
    }

    fn emit(&mut self, cue: Cue) {
        self.mixer.emit(cue, &mut *self.backend);
    }

    /// 每帧一次：比较这一帧和上一帧，该响的响。
    pub fn update(&mut self, game: &VoxelGame, out: &FrameOutput, dt: f32) {
        self.mixer.tick((dt * 1000.0) as u32);
        let body = &game.player().body;
        let at = body.pos;
        let eye = [at.x, at.y + 1.0, at.z];
        self.mixer.set_listener(Some(eye));
        // 雨雷是环境声，不分方位，不随位置衰减。
        for cue in self.weather.update(&out.environment, dt) {
            self.emit(cue);
        }
        let moved = self
            .last_pos
            .map_or(0.0, |p| (at.x - p.x).hypot(at.z - p.z));
        self.last_pos = Some(at);
        if moved > 4.0 {
            return; // 传送，不算脚步
        }
        let under = BlockPos::new(
            at.x.floor() as i32,
            (at.y - 0.1).floor() as i32,
            at.z.floor() as i32,
        );
        let ground = surface_at(game, under);
        if !body.flying {
            if let Some(cue) = self.stepper.update(
                moved,
                body.on_ground && !body.in_liquid,
                body.sprinting,
                body.crouching,
                ground,
            ) {
                self.emit(cue.at([at.x, at.y, at.z]));
            }
        }
        if !body.on_ground {
            self.fall_speed = self.fall_speed.max(-body.vel.y);
        } else if !self.was_ground && !body.in_liquid && self.fall_speed > 6.0 {
            let v = (self.fall_speed / 18.0).clamp(0.3, 1.0);
            self.emit(Cue::new(Sound::Land).volume(v).at(eye));
        }
        if body.on_ground {
            self.fall_speed = 0.0;
        }
        self.was_ground = body.on_ground;
        if body.in_liquid && !self.was_liquid {
            self.emit(Cue::new(Sound::Splash).at(eye));
        }
        self.was_liquid = body.in_liquid;

        self.dig_timer = (self.dig_timer - dt).max(0.0);
        match out.mining {
            MiningEvent::Progress { cell, .. } => {
                let p = BlockPos::new(cell.x, cell.y, cell.z);
                self.dig_surface = surface_at(game, p);
                if self.dig_timer == 0.0 {
                    self.dig_timer = DIG_EVERY;
                    let c = [
                        cell.x as f32 + 0.5,
                        cell.y as f32 + 0.5,
                        cell.z as f32 + 0.5,
                    ];
                    self.emit(Cue::new(Sound::Dig(self.dig_surface)).at(c));
                }
            }
            MiningEvent::Break(cell) => {
                let c = [
                    cell.x as f32 + 0.5,
                    cell.y as f32 + 0.5,
                    cell.z as f32 + 0.5,
                ];
                self.emit(Cue::new(Sound::Break(self.dig_surface)).at(c));
            }
            MiningEvent::Idle => {}
        }
        if let Some(p) = out.placed {
            let c = [p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5];
            self.emit(Cue::new(Sound::Place(surface_at(game, p))).at(c));
        }

        let v = out.vitals;
        if out.died.is_some() {
            self.emit(Cue::new(Sound::Death));
        } else if self.health.is_some_and(|h| v.health < h) && !v.dead {
            self.emit(Cue::new(Sound::Hurt));
        }
        self.health = Some(v.health);
        let eating = game.hunger_view().eating;
        if self.eating > 0.9 && eating == 0.0 {
            self.emit(Cue::new(Sound::Eat));
        }
        self.eating = eating;
    }
}

#[cfg(test)]
mod tests;
