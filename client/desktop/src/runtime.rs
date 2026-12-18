//! The two independent first-load jobs have no side effects. Serial replay
//! and parallel startup feed the same ordered arrays into the GPU backend.
use bevy_tasks::TaskPoolBuilder;
use glam::Vec3;
use mw_scene::{
    scene::{self, Cube, Frame},
    world::{Cell, World},
};
use serde_json::Value;

pub struct Scene {
    landscape: Vec<Cube>,
    structures: Vec<Cube>,
    revision: u64,
    moving: Vec<Cube>,
}

impl Scene {
    pub fn new(world: &World, serial: bool) -> Self {
        let (landscape, structures) = if serial {
            (scene::landscape(), scene::structures(world))
        } else {
            let pool = TaskPoolBuilder::new().num_threads(2).build();
            let mut chunks = pool
                .scope(|scope| {
                    scope.spawn(async { scene::landscape() });
                    scope.spawn(async { scene::structures(world) });
                })
                .into_iter();
            (chunks.next().unwrap(), chunks.next().unwrap())
        };
        Self {
            landscape,
            structures,
            revision: world.revision,
            moving: vec![],
        }
    }

    pub fn frame(
        &mut self,
        world: &World,
        view: &Value,
        eye: Vec3,
        seconds: f32,
        target: Option<Cell>,
        crack: Option<(Cell, f32)>,
    ) -> Frame<'_> {
        if self.revision != world.revision {
            self.structures = scene::structures(world);
            self.revision = world.revision;
        }
        self.moving = scene::moving(world, view, seconds);
        if let Some(cell) = target {
            outline(cell, &mut self.moving);
        }
        if let Some((cell, fraction)) = crack {
            mw_scene::scene::crack::crack(cell, fraction, &mut self.moving);
        }
        Frame {
            eye,
            forward: world.direction(),
            seconds,
            revision: self.revision,
            landscape: &self.landscape,
            structures: &self.structures,
            moving: &self.moving,
        }
    }
}

fn outline(cell: Cell, out: &mut Vec<Cube>) {
    for axis in 0..3 {
        for i in 0..4 {
            let mut center = cell.map(|v| v as f32 + 0.5);
            center[(axis + 1) % 3] += if i & 1 == 0 { -0.504 } else { 0.504 };
            center[(axis + 2) % 3] += if i & 2 == 0 { -0.504 } else { 0.504 };
            let mut size = [0.012; 3];
            size[axis] = 1.02;
            out.push(Cube {
                center,
                size,
                color: 0xffde82,
                glow: 0.97,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduler_and_render_observation_do_not_change_the_order() {
        let w = World::new(true);
        let before = w.save();
        let mut fast = Scene::new(&w, false);
        let mut serial = Scene::new(&w, true);
        let project = |c: &Cube| (c.center, c.size, c.color, c.glow);
        for n in [0., 0.03, 6.] {
            let a = fast.frame(&w, &w.view(), w.eye, n, w.target(), None);
            let b = serial.frame(&w, &w.view(), w.eye, n, w.target(), None);
            for (x, y) in [
                (a.landscape, b.landscape),
                (a.structures, b.structures),
                (a.moving, b.moving),
            ] {
                assert!(!x.is_empty() && x.iter().map(project).eq(y.iter().map(project)));
            }
        }
        assert_eq!(w.save(), before);
    }
}
