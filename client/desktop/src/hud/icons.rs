//! Small palette drawings use a shared oblique projection and no texture assets.
use super::*;
use egui::Shape;

const STEEL: Color = Color::from_rgb(141, 167, 177);
const ICE: Color = Color::from_rgb(218, 230, 234);
const ORANGE: Color = Color::from_rgb(247, 117, 45);
const JADE: Color = Color::from_rgb(22, 185, 175);
const OAK: Color = Color::from_rgb(199, 131, 71);

struct Glyph<'a>(&'a Painter, Pos2, f32);

impl Glyph<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.1 + vec2(x - 14., y - 14.) * self.2
    }

    fn tile(&self, [x, y, w, h]: [f32; 4], c: Color) {
        self.0
            .rect_filled(rect(self.at(x, y), w * self.2, h * self.2), 0, c);
    }

    fn face(&self, pts: [Pos2; 4], color: Color) {
        self.0
            .add(Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
    }

    fn cube(&self, [x, y, w, h]: [f32; 4], depth: f32, c: Color) {
        let offset = vec2(depth, -depth * 0.7) * self.2;
        let a = self.at(x, y);
        let b = self.at(x + w, y);
        let d = self.at(x + w, y + h);
        self.face(
            [a, b, b + offset, a + offset],
            c.lerp_to_gamma(Color::WHITE, 0.34),
        );
        self.face([b, b + offset, d + offset, d], c.gamma_multiply(0.62));
        self.tile([x, y, w, h], c);
    }

    fn fan(&self, x: f32, y: f32, r: f32) {
        let center = self.at(x, y);
        self.0.circle_filled(center, r * self.2, INK);
        self.0.circle_filled(center, r * self.2 * 0.69, STEEL);
        self.0.circle_filled(center, r * self.2 * 0.34, GOLD);
    }

    fn machine(&self, block: Block) {
        self.cube([2., 21., 18., 4.], 6., STEEL);
        self.cube([3., 10., 16., 12.], 6., TILE);
        match block {
            Block::Generator => {
                self.cube([2., 7., 18., 4.], 6., GOLD);
                self.cube([8., 4., 7., 2.], 3., STEEL);
                self.tile([3., 11., 2., 11.], GOLD);
                self.tile([17., 11., 2., 11.], GOLD);
                self.fan(11., 16.5, 5.);
                self.tile([20., 12., 2., 3.], MINT);
            }
            Block::Press => {
                self.cube([3., 19., 15., 3.], 4., ORANGE);
                self.cube([8., 11., 6., 5.], 2., ICE);
                self.tile([6., 15., 10., 2.], STEEL);
                self.cube([2., 7., 18., 5.], 6., ORANGE);
                self.cube([8., 4., 7., 2.], 3., STEEL);
                for i in 0..3 {
                    self.tile([4. + i as f32 * 4., 9., 2., 1.5], INK);
                }
            }
            Block::Assembler => {
                self.cube([2., 7., 18., 5.], 6., JADE);
                self.tile([3., 12., 2., 10.], JADE);
                self.tile([17., 12., 2., 10.], JADE);
                self.tile([8., 10., 6., 3.], ICE);
                self.tile([10., 13., 2., 4.], MINT);
                self.cube([7., 19., 7., 3.], 3., GOLD);
                self.cube([4., 21., 14., 2.], 2., ICE);
            }
            _ => unreachable!(),
        }
    }
}

pub(super) fn block(p: &Painter, pos: Pos2, size: f32, b: Block) {
    let g = Glyph(p, pos, size / 28.);
    match b {
        Block::Generator | Block::Press | Block::Assembler => g.machine(b),
        Block::Warehouse => {
            g.cube([2., 9., 18., 15.], 6., OAK);
            g.cube([2., 7., 18., 4.], 6., GOLD);
            for x in [4., 16.] {
                g.tile([x, 7., 2., 18.], TILE);
            }
            g.tile([6., 15., 10., 1.], TILE);
            g.tile([7., 12., 8., 6.], ICE);
            g.tile([8., 14., 6., 2.], JADE);
        }
        Block::Cable | Block::Pipe => {
            let wire = b == Block::Cable;
            g.cube([10., 16., 5., 7.], 3., STEEL);
            g.cube([8., 22., 9., 2.], 4., TILE);
            let color = if wire { ORANGE } else { ICE };
            g.cube([1., 12., 23., 5.], 4., color);
            for x in [5., 17.] {
                g.cube([x, 10., 5., 9.], 4., TILE);
                g.tile([x + 1., 12., 3., 5.], if wire { GOLD } else { MINT });
            }
        }
        Block::Grass => {
            g.cube([2., 9., 18., 15.], 6., OAK);
            g.cube([2., 8., 18., 5.], 6., Color::from_rgb(131, 194, 58));
            g.tile([6., 13., 4., 3.], Color::from_rgb(107, 173, 50));
        }
        Block::Rock | Block::Plate => {
            g.cube([2., 9., 18., 15.], 6., STEEL);
            g.cube([2., 8., 18., 2.], 6., ICE);
            for x in [4., 16.] {
                g.tile([x, 20., 2., 2.], TILE);
            }
        }
    }
}

pub(super) fn logo(p: &Painter, pos: Pos2) {
    let g = Glyph(p, pos, 1.03);
    for (dy, c) in [(8., ORANGE), (0., GOLD)] {
        let left = g.at(1., 8. + dy);
        let mid = g.at(14., 14. + dy);
        let right = g.at(27., 8. + dy);
        let depth = vec2(0., 6.);
        g.face([left, mid, mid + depth, left + depth], c);
        g.face(
            [mid, right, right + depth, mid + depth],
            c.gamma_multiply(0.77),
        );
    }
    g.face(
        [g.at(1., 8.), g.at(14., 2.), g.at(27., 8.), g.at(14., 14.)],
        Color::from_rgb(255, 225, 153),
    );
}

pub(super) fn gear(p: &Painter, pos: Pos2) {
    p.circle_stroke(pos, 5., (2., GOLD));
    p.circle_filled(pos, 1.8, GOLD);
    for i in 0..8 {
        let d = egui::Vec2::angled(std::f32::consts::FRAC_PI_4 * i as f32);
        p.line_segment([pos + d * 5., pos + d * 7.], (2.5, GOLD));
    }
}
