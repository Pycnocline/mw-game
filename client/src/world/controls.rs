use super::{grid, view::Workshop, Cell, Vec3, World};
use glam::IVec3;
use mw_player::collide::{any_solid, sweep};
use mw_player::{raycast, Aabb, Look, Mining, MiningEvent, PlayerConfig};

pub use mw_player::MoveInput as Motion;

/// Workshop tuning: building needs a longer reach than open-world play.
pub fn config() -> PlayerConfig {
    PlayerConfig {
        reach: 8.0,
        ..PlayerConfig::default()
    }
}

impl World {
    pub fn home(&mut self) {
        self.body.pos = Vec3::new(1.48, 0.0, 7.08);
        self.body.vel = Vec3::ZERO;
        self.body.crouching = false;
        self.body.eye_height = self.cfg.eye_height;
        self.velocity = Vec3::ZERO;
        self.yaw = -0.117;
        self.pitch = -0.16;
        self.flying = false;
        // The spawn column can have been built over. Find the next opening
        // above it, including the guaranteed space above the build limit.
        while self.body_collides() {
            self.body.pos.y += 1.0;
        }
        self.eye = self.body.eye();
    }

    /// Put the eye at a position, keeping the current eye height.
    pub(super) fn place_eye(&mut self, eye: Vec3) {
        self.eye = eye;
        self.body.pos = self.feet();
    }

    fn feet(&self) -> Vec3 {
        self.eye - Vec3::Y * self.body.eye_height
    }

    fn shape(&self, walls: bool) -> Workshop<'_> {
        Workshop {
            blocks: &self.blocks,
            walls,
        }
    }

    /// Apply a mouse movement in pixels with the configured sensitivity.
    pub fn look(&mut self, dx: f32, dy: f32) {
        let mut look = Look {
            yaw: self.yaw,
            pitch: self.pitch,
        };
        look.apply(glam::Vec2::new(dx, dy), &self.cfg);
        self.yaw = look.yaw;
        self.pitch = look.pitch;
    }

    pub fn direction(&self) -> Vec3 {
        Look {
            yaw: self.yaw,
            pitch: self.pitch,
        }
        .direction()
    }

    pub fn target(&self) -> Option<Cell> {
        self.ray().map(|(hit, _)| hit).filter(|p| grid::inside(*p))
    }

    // The previous cell lies on the entered face. The indestructible floor
    // also accepts placements.
    pub(super) fn ray(&self) -> Option<(Cell, Cell)> {
        let hit = raycast(
            &self.shape(false),
            self.eye,
            self.direction(),
            self.cfg.reach,
        )?;
        let before: IVec3 = hit.adjacent();
        Some((hit.cell.to_array(), before.to_array()))
    }

    /// Advance hold-to-mine on the current aim. The caller performs the edit
    /// when this reports a break, so aiming and drawing stay read-only.
    pub fn mine(&self, mining: &mut Mining, held: bool, dt: f32) -> MiningEvent {
        let view = self.shape(false);
        let hit = raycast(&view, self.eye, self.direction(), self.cfg.reach)
            .filter(|h| grid::inside(h.cell.to_array()));
        mining.update(&view, &self.cfg, hit.as_ref(), held, false, None, dt)
    }

    /// Seconds between placements while the button stays down.
    pub fn place_delay(&self) -> f32 {
        self.cfg.place_repeat_delay
    }

    pub(super) fn intersects(&self, pos: Cell) -> bool {
        Aabb::from_feet(self.feet(), self.cfg.radius, self.body_height()).overlaps_cell(pos.into())
    }

    fn body_height(&self) -> f32 {
        if self.body.crouching {
            self.cfg.crouch_height
        } else {
            self.cfg.height
        }
    }

    /// Whether the body overlaps a block or leaves the workshop volume.
    pub fn body_collides(&self) -> bool {
        any_solid(&self.shape(true), &self.body.aabb(&self.cfg))
    }

    /// One fixed physics step.
    pub fn step(&mut self, input: Motion, dt: f32) {
        self.body.pos = self.feet();
        if self.flying {
            self.fly(input, dt);
        } else {
            let view = Workshop {
                blocks: &self.blocks,
                walls: true,
            };
            self.body.step(&view, &self.cfg, self.yaw, &input, dt);
        }
        self.eye = self.body.eye();
    }

    fn fly(&mut self, input: Motion, dt: f32) {
        let (s, c) = self.yaw.sin_cos();
        let wish = (Vec3::new(s, 0.0, -c) * input.forward + Vec3::new(c, 0.0, s) * input.right)
            .normalize_or_zero();
        let speed = if input.sprint { 10.0 } else { 6.0 };
        let blend = 1.0 - (-14.0 * dt).exp();
        for axis in [0, 2] {
            self.velocity[axis] += (wish[axis] * speed - self.velocity[axis]) * blend;
        }
        self.velocity.y = 5.0 * (input.jump as i32 - input.sneak as i32) as f32;
        let view = Workshop {
            blocks: &self.blocks,
            walls: true,
        };
        for axis in 0..3 {
            let want = self.velocity[axis] * dt;
            let got = sweep(&view, &self.body.aabb(&self.cfg), axis, want);
            self.body.pos[axis] += got;
            if got != want {
                self.velocity[axis] = 0.0;
            }
        }
        self.body.vel = Vec3::ZERO;
        self.body.crouching = false;
        self.body.eye_height = self.cfg.eye_height;
    }
}
