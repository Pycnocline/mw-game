//! Small palette drawings use a shared oblique projection and no texture assets.
use super::*;
use egui::Shape;

const ORANGE: Color = Color::from_rgb(247, 117, 45);

struct Glyph<'a>(&'a Painter, Pos2, f32);

impl Glyph<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.1 + vec2(x - 14., y - 14.) * self.2
    }

    fn face(&self, pts: [Pos2; 4], color: Color) {
        self.0
            .add(Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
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
