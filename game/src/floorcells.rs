//! Which of a Tekken Tag arena's meshes a picture shows. The PS2 draws a floor cell of the window at the one level of
//! detail its distance asks for (0x340408), if it is in the picture; the arena's file has each cell at each level, and
//! the renderer's shader drops those not wanted, a vertex at a time. Left to it alone, Eddy's grass is 5,616 draws a
//! frame and the largest floors 800,000 triangles, for a tenth of them seen. So the rest is not sent: the shader's own
//! rules ahead of it, for the camera of this step, the one before and all between them (the engine draws there).
use crate::gpu::{Camera, FloorLevels, StaticVertex};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// How far (m) a mesh may lie outside the picture's edge and still be sent.
const MARGIN: f32 = 0.25;
/// ... and a cell past a level's limit and still be sent at both.
const LEVEL_MARGIN: f32 = 0.1;
/// How far (m) Eddy's grass moves off its place at most, with room to spare.
const SWAY: f32 = 1.0;

/// A mesh's box and the cells its vertices name: their middle (x, z), their level (0: every one) and the cell's last level.
pub struct Part {
    bounds: [Vec3; 2],
    cells: Vec<[f32; 4]>,
}

/// The box about some vertices.
pub fn bounds(vertices: &[StaticVertex]) -> [Vec3; 2] {
    let at = |f: fn(Vec3, Vec3) -> Vec3| vertices.iter().map(|v| Vec3::from(v.pos)).reduce(f).unwrap_or_default();
    [at(Vec3::min), at(Vec3::max)]
}

impl Part {
    pub fn new(vertices: &[StaticVertex]) -> Self {
        let mut cells: Vec<[f32; 4]> = Vec::new();
        for v in vertices {
            if !cells.contains(&v.cell) {
                cells.push(v.cell);
            }
        }
        Self { bounds: bounds(vertices), cells }
    }
}

/// The camera of this step and of the one before, as the engine keeps them to draw between the two.
#[derive(Default)]
pub struct Sights([Option<(u64, Camera)>; 2]);

impl Sights {
    /// The camera of the step before `step`, whose own is `cam`.
    pub fn before(&mut self, step: u64, cam: &Camera) -> Option<Camera> {
        if self.0[1].as_ref().is_none_or(|n| n.0 != step) {
            self.0[0] = self.0[1].take();
        }
        self.0[1] = Some((step, *cam));
        self.0[0].map(|b| b.1)
    }
}

/// What a camera sees: its edges' planes (the distance inside, m), and the depth in front of it.
struct Sight {
    planes: [Vec4; 4],
    depth: Vec4,
}

impl Sight {
    fn new(m: Mat4) -> Self {
        let [x, y, w] = [0, 1, 3].map(|i| m.row(i));
        Self { planes: [w + x, w - x, w + y, w - y].map(|p| p / p.truncate().length().max(1e-6)), depth: w }
    }
}

/// A box wholly past one and the same edge for every camera (so for those between them too).
fn outside(sights: &[Sight], [lo, hi]: [Vec3; 2], margin: f32) -> bool {
    (0..4).any(|k| sights.iter().all(|s| past(s, k, [lo, hi], margin)))
}

/// A box past edge `k` of a camera's picture by more than `margin`.
fn past(s: &Sight, k: usize, [lo, hi]: [Vec3; 2], margin: f32) -> bool {
    let n = s.planes[k].truncate();
    let corner = Vec3::select(n.cmpge(Vec3::ZERO), hi, lo);
    n.dot(corner) + s.planes[k].w < -margin
}

/// The shader's `cell_level` for this mean depth.
fn level(limits: [f32; 4], last: f32, d: f32) -> f32 {
    (0..4).rev().find(|&k| last - 1.0 >= k as f32 + 2.0 && d > limits[k]).map_or(1.0, |k| k as f32 + 2.0)
}

/// The shader's mean depth of a cell's corners in front of the camera.
fn depth(s: &Sight, middle: Vec3, half: [f32; 2]) -> f32 {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, z)| s.depth.dot((middle + Vec3::new(x * half[0], 0.0, z * half[1])).extend(1.0)));
    let (sum, n) = corners.iter().filter(|w| **w > 0.0).fold((0.0, 0.0), |(sum, n), w| (sum + w, n + 1.0));
    if n > 0.0 {
        sum / n
    } else {
        65.535
    }
}

/// Which floor parts the picture of `cam` may show, `before` the camera a step ago.
pub fn floor(cam: &Camera, before: Option<&Camera>, levels: &FloorLevels, aspect: f32, parts: &[Part]) -> Vec<bool> {
    let sights: Vec<Sight> = std::iter::once(cam).chain(before).map(|c| Sight::new(c.projection(aspect) * c.view())).collect();
    let span = Vec2::from(levels.window) * Vec2::from(levels.cell);
    let centre = Vec2::from(levels.centre);
    let sway = if cam.grass.is_some() { Vec3::splat(SWAY) } else { Vec3::ZERO };
    let reach = levels.reach + 0.001;
    let one = |p: &Part| {
        p.cells.iter().any(|&[x, z, of, last]| {
            let cell = last > 0.5;
            // (not glam's floor: a call of libm's here, for each of thousands)
            let whole = |k: usize, at: f32| ((centre[k] - at) / span[k] + 0.5).floor() * span[k];
            let shift = if cell && span.x > 0.0 { Vec2::new(whole(0, x), whole(1, z)) } else { Vec2::ZERO };
            let here = Vec2::new(x, z) + shift;
            // (a hair more than the shader's reach: the two round apart)
            if cell && here.distance_squared(centre) > reach * reach {
                return false;
            }
            let place = |v: Vec3| cam.floor.transform_point3(v + Vec3::new(shift.x, 0.0, shift.y));
            let (a, b) = (place(p.bounds[0]), place(p.bounds[1]));
            if outside(&sights, [a.min(b) - sway, a.max(b) + sway], MARGIN) {
                return false;
            }
            if !cell || of < 0.5 {
                return true;
            }
            let middle = cam.floor.transform_point3(Vec3::new(here.x, 0.0, here.y));
            let depths = sights.iter().map(|s| depth(s, middle, levels.half));
            let (near, far) = depths.fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d), b.max(d)));
            (level(levels.limits, last, near - LEVEL_MARGIN)..=level(levels.limits, last, far + LEVEL_MARGIN)).contains(&of)
        })
    };
    parts.iter().map(one).collect()
}

/// ... and which of its scenery's still meshes (none: a moving one, always).
pub fn scenery(cam: &Camera, before: Option<&Camera>, aspect: f32, parts: &[Option<Part>]) -> Vec<bool> {
    let scale = Mat4::from_scale(Vec3::new(1.0, cam.sky_y_scale, 1.0));
    let sights: Vec<Sight> = std::iter::once(cam).chain(before).map(|c| Sight::new(c.projection(aspect) * scale * c.view() * cam.sky)).collect();
    parts.iter().map(|p| p.as_ref().is_none_or(|p| !outside(&sights, p.bounds, MARGIN))).collect()
}

/// How far (m) a spectator's limbs reach out of its box at most (or a lantern sways out of its), with room to spare.
const LIMBS: f32 = 1.5;

/// The view in which the arena's people are posed and drawn, and its moving scenery moved: the others are not.
pub struct Crowd([Option<Sight>; 2]);

impl Crowd {
    pub fn new(cam: &Camera, before: Option<&Camera>, aspect: f32) -> Self {
        Self([Some(cam), before].map(|c| c.map(|c| Sight::new(c.projection(aspect) * c.view()))))
    }

    /// ... as the scenery is drawn.
    pub fn scenery(cam: &Camera, before: Option<&Camera>, aspect: f32) -> Self {
        let scale = Mat4::from_scale(Vec3::new(1.0, cam.sky_y_scale, 1.0));
        Self([Some(cam), before].map(|c| c.map(|c| Sight::new(c.projection(aspect) * scale * c.view() * cam.sky))))
    }

    /// Whether a box placed by `m` may be in the picture.
    pub fn shows_box(&self, [lo, hi]: [Vec3; 2], m: Mat4) -> bool {
        self.shows(&std::array::from_fn(|k| m.transform_point3(Vec3::select(glam::BVec3::new(k & 1 != 0, k & 2 != 0, k & 4 != 0), hi, lo))))
    }

    /// Whether a person whose box's corners are these may be in the picture.
    pub fn shows(&self, corners: &[Vec3; 8]) -> bool {
        let (lo, hi) = corners.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), c| (a.min(*c), b.max(*c)));
        (0..4).all(|k| self.0.iter().flatten().any(|s| !past(s, k, [lo, hi], LIMBS)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: FloorLevels = FloorLevels { limits: [5.0, 8.0, 10.0, 13.0], half: [1.0; 2], cell: [2.0; 2], window: [16.0; 2], reach: 11.0, centre: [0.0; 2] };

    /// The shader's rules, a vertex at a time: does any of this part's reach the picture?
    fn shader(cam: &Camera, l: &FloorLevels, x: f32, z: f32, of: f32) -> bool {
        let m = cam.projection(2.2) * cam.view();
        let shift = ((Vec2::from(l.centre) - Vec2::new(x, z)) / 32.0 + 0.5).floor() * 32.0;
        let here = Vec2::new(x, z) + shift;
        let s = Sight::new(m);
        let shown = here.distance(l.centre.into()) <= l.reach && of == level(l.limits, 4.0, depth(&s, Vec3::new(here.x, 0.0, here.y), l.half));
        // (points across the cell, not its corners alone: an edge may cross the picture)
        shown
            && (0..=20).flat_map(|i| (0..=20).map(move |j| (i, j))).any(|(i, j)| {
                let p = m * Vec4::new(here.x - 1.0 + i as f32 / 10.0, 0.0, here.y - 1.0 + j as f32 / 10.0, 1.0);
                p.w > 0.05 && p.x.abs() <= p.w && p.y.abs() <= p.w
            })
    }

    #[test]
    fn no_cell_the_shader_shows_is_left_out_and_most_others_are() {
        let vertex = |pos: [f32; 3], cell| StaticVertex { pos, uv: [0.0; 2], color: [1.0; 4], cell, normal: [0.0; 4] };
        let mut cells = vec![];
        for (i, j, of) in (0..16).flat_map(|i| (0..16).flat_map(move |j| (1..4).map(move |k| (i, j, k as f32)))) {
            cells.push((2.0 * i as f32 - 15.0, 2.0 * j as f32 - 15.0, of));
        }
        let parts: Vec<Part> = (cells.iter().map(|&(x, z, of)| Part::new(&[[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].map(|[a, b]| vertex([x + a, 0.0, z + b], [x, z, of, 4.0]))))).collect();
        let (mut sent, mut seen) = (0, 0);
        for k in 0..60 {
            let turn = k as f32 * 0.37;
            let centre = Vec3::new(3.7 * k as f32, 0.0, -2.9 * k as f32);
            let levels = FloorLevels { centre: [centre.x, centre.z], ..LEVELS };
            let camera = |t: f32| Camera::new(centre + Vec3::new(5.0 * f32::sin(turn + t), 0.4 + 0.05 * k as f32, 5.0 * f32::cos(turn + t)), centre + Vec3::Y, 0.7);
            let (before, now) = (camera(0.0), camera(0.05));
            let shown = floor(&now, Some(&before), &levels, 2.2, &parts);
            for (&(x, z, of), shown) in cells.iter().zip(&shown) {
                let wanted = [&before, &now].into_iter().any(|c| shader(c, &levels, x, z, of));
                assert!(*shown || !wanted, "camera {k}: the cell at {x} {z}, level {of}, is missing");
                (sent, seen) = (sent + usize::from(*shown), seen + usize::from(wanted));
            }
        }
        assert!(sent < 2 * seen && sent * 5 < parts.len() * 60, "{sent} sent of {}, {seen} seen", parts.len() * 60);
    }
}
