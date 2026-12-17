use super::{grid, Cell, Vec3, World};

const EYE: f32 = 1.72;
const HEAD: f32 = 0.16;
const RADIUS: f32 = 0.28;
const EPS: f32 = 0.0001;
const REACH: f32 = 8.0;

#[derive(Clone, Copy, Default)]
pub struct Motion {
    pub forward: f32,
    pub right: f32,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

impl World {
    pub fn home(&mut self) {
        self.eye = Vec3::new(1.48, EYE, 7.08);
        self.velocity = Vec3::ZERO;
        self.yaw = -0.117;
        self.pitch = -0.16;
        self.flying = false;
        // The spawn column can have been built over. Find the next opening
        // above it, including the guaranteed space above the build limit.
        while self.collides(self.eye) {
            self.eye.y += 1.0;
        }
    }

    pub fn direction(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (sy, cy) = self.pitch.sin_cos();
        Vec3::new(s * cy, sy, -c * cy)
    }

    pub fn target(&self) -> Option<Cell> {
        self.ray().map(|(hit, _)| hit).filter(|p| grid::inside(*p))
    }

    // Step from one voxel boundary to the next. The previous cell lies on
    // the entered face. The indestructible floor also accepts placements.
    pub(super) fn ray(&self) -> Option<(Cell, Cell)> {
        let dir = self.direction();
        let mut cell = self.eye.floor().as_ivec3();
        let step = dir.signum().as_ivec3();
        let mut next = Vec3::splat(f32::INFINITY);
        let delta = dir.abs().recip();
        for axis in 0..3 {
            if dir[axis] != 0.0 {
                let face = cell[axis] + i32::from(step[axis] > 0);
                next[axis] = (face as f32 - self.eye[axis]) / dir[axis];
            }
        }
        loop {
            let i = if next.x <= next.y && next.x <= next.z {
                0
            } else if next.y <= next.z {
                1
            } else {
                2
            };
            if !next[i].is_finite() || next[i] > REACH {
                return None;
            }
            let before = cell.to_array();
            cell[i] += step[i];
            next[i] += delta[i];
            let hit = cell.to_array();
            if self.blocks.contains_key(&hit)
                || (hit[1] == -4 && grid::inside([hit[0], -3, hit[2]]))
            {
                return Some((hit, before));
            }
        }
    }

    fn bounds(eye: Vec3) -> (Cell, Cell) {
        let min = eye - Vec3::new(RADIUS, EYE, RADIUS) + Vec3::splat(EPS);
        let max = eye + Vec3::new(RADIUS, HEAD, RADIUS) - Vec3::splat(EPS);
        (
            min.floor().as_ivec3().to_array(),
            max.floor().as_ivec3().to_array(),
        )
    }

    pub(super) fn intersects(&self, pos: Cell) -> bool {
        let (min, max) = Self::bounds(self.eye);
        (0..3).all(|i| (min[i]..=max[i]).contains(&pos[i]))
    }

    pub(super) fn collides(&self, eye: Vec3) -> bool {
        if !eye.is_finite() || eye.y > 15.0 {
            return true;
        }
        let (min, max) = Self::bounds(eye);
        if min[0] < -10 || min[1] < -3 || min[2] < -8 || max[0] > 9 || max[2] > 8 {
            return true;
        }
        for x in min[0]..=max[0] {
            for z in min[2]..=max[2] {
                for y in min[1]..=max[1] {
                    if self.blocks.contains_key(&[x, y, z]) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn supported(&self, eye: Vec3) -> bool {
        self.collides(eye - Vec3::Y * 0.002)
    }

    /// One fixed physics step. Movement and drag use game-independent seconds.
    pub fn step(&mut self, input: Motion, dt: f32) {
        let (s, c) = self.yaw.sin_cos();
        let wish = (Vec3::new(s, 0.0, -c) * input.forward + Vec3::new(c, 0.0, s) * input.right)
            .normalize_or_zero();
        let grounded = self.supported(self.eye) && self.velocity.y <= 0.0;
        let edge_guard = grounded && input.sneak && !self.flying;
        let speed = match (self.flying, input.sneak, input.sprint) {
            (true, _, true) => 10.0,
            (true, _, _) => 6.0,
            (_, true, _) => 1.45,
            (_, _, true) => 5.7,
            _ => 4.3,
        };
        let response = if self.flying {
            14.0
        } else if grounded {
            21.0
        } else {
            3.5
        };
        let blend = 1.0 - (-response * dt).exp();
        for axis in [0, 2] {
            self.velocity[axis] += (wish[axis] * speed - self.velocity[axis]) * blend;
            let mut next = self.eye;
            next[axis] += self.velocity[axis] * dt;
            if self.collides(next) || (edge_guard && !self.supported(next)) {
                self.velocity[axis] = 0.0;
            } else {
                self.eye = next;
            }
        }
        if self.flying {
            self.velocity.y = 5.0 * (input.jump as i32 - input.sneak as i32) as f32;
        } else if grounded && input.jump {
            self.velocity.y = 6.8;
        } else {
            self.velocity.y = (self.velocity.y - 18.0 * dt).max(-13.0);
        }
        let next = self.eye + Vec3::Y * (self.velocity.y * dt);
        if !self.collides(next) {
            self.eye = next;
        } else {
            if self.velocity.y < 0.0 {
                self.eye.y = (self.eye.y - EYE).round() + EYE;
            }
            self.velocity.y = 0.0;
        }
    }
}
