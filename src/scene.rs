use glam::{Mat4, Vec2, Vec3};

pub const PANELS: usize = 3;
pub const SEGMENTS: usize = 64;
const STEP: f32 = 0.612;
const HALF_SIDE: f32 = 0.198;
const HALF_MAIN: f32 = 0.381;
const PANEL_RATIO: f32 = 1200.0 / 820.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub clip: [f32; 4],
    pub uv: [f32; 2],
    pub style: [f32; 2],
    pub mark: f32,
}

pub struct Scene {
    pub slots: [bool; PANELS],
    pub marks: [u8; PANELS],
    pub selected: usize,
    pub pointer: Option<Vec2>,
    pub overlay: bool,
    position: f32,
    aim: Vec2,
    zoom: f32,
    target_zoom: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            slots: [true; PANELS],
            marks: [0; PANELS],
            selected: 1,
            position: 1.0,
            pointer: None,
            aim: Vec2::ZERO,
            zoom: 1.0,
            target_zoom: 1.0,
            overlay: false,
        }
    }
}

impl Scene {
    pub fn step(&mut self, direction: i32) {
        let next = (self.selected as i32 + direction).clamp(0, PANELS as i32 - 1) as usize;
        if self.slots[next] {
            self.selected = next;
        }
    }

    pub fn zoom_by(&mut self, steps: f32) {
        self.target_zoom = (self.target_zoom + steps * 0.055).clamp(0.8, 1.20);
    }

    pub fn tick(&mut self, dt: f32) -> bool {
        let goal = self
            .pointer
            .unwrap_or_default()
            .clamp(Vec2::splat(-1.), Vec2::ONE);
        let t = 1.0 - (-13. * dt).exp();
        self.aim = self.aim.lerp(goal, t);
        self.position += (self.selected as f32 - self.position) * t;
        self.zoom += (self.target_zoom - self.zoom) * t;
        let moving = self.aim.distance(goal) > 0.001
            || (self.position - self.selected as f32).abs() > 0.0005
            || (self.target_zoom - self.zoom).abs() > 0.0005;
        if !moving {
            self.aim = goal;
            self.position = self.selected as f32;
            self.zoom = self.target_zoom;
        }
        moving
    }

    fn transform(&self, aspect: f32) -> Mat4 {
        let tan_half = (1.14 / aspect).max(0.632) / self.zoom;
        let projection = Mat4::perspective_rh(2. * tan_half.atan(), aspect, 0.05, 10.);
        let yaw = self.position * STEP + self.aim.x * 0.045;
        projection * Mat4::from_rotation_x(-self.aim.y * 0.047) * Mat4::from_rotation_y(yaw)
    }

    fn half_width(&self, i: usize) -> f32 {
        let distance = (self.position - i as f32).abs().min(1.);
        HALF_MAIN - distance * (HALF_MAIN - HALF_SIDE)
    }

    // Compensate for horizontal perspective stretching near the lateral panels.
    fn half_height(&self, i: usize) -> f32 {
        let side = (self.position - i as f32).abs().min(1.);
        self.half_width(i) * (1. + 0.24 * side) / PANEL_RATIO
    }

    pub fn hit(&self, aspect: f32) -> Option<usize> {
        let p = self.pointer?;
        let ray = self
            .transform(aspect)
            .inverse()
            .project_point3(p.extend(0.5));
        let phi = ray.x.atan2(-ray.z);
        let height = ray.y / ray.x.hypot(ray.z);
        (0..PANELS).find(|&i| {
            let half = self.half_width(i);
            self.slots[i]
                && (phi - i as f32 * STEP).abs() < half
                && height.abs() < self.half_height(i)
        })
    }

    pub(crate) fn hud_scale(aspect: f32) -> Vec2 {
        Vec2::new(aspect / (16. / 9.), (16. / 9.) / aspect).max(Vec2::ONE)
    }

    pub fn hud_pointer(&self, aspect: f32) -> Option<Vec2> {
        Some(
            (Vec2::splat(0.5) + self.pointer? * Vec2::new(0.5, -0.5) * Self::hud_scale(aspect))
                * Vec2::new(1600., 900.),
        )
    }

    pub fn hud_hit(&self, aspect: f32, bounds: [f32; 4]) -> bool {
        let Some(p) = self.hud_pointer(aspect) else {
            return false;
        };
        let [x, y, w, h] = bounds;
        (x..=x + w).contains(&p.x) && (y..=y + h).contains(&p.y)
    }

    pub fn vertices(&self, aspect: f32) -> Vec<Vertex> {
        let transform = self.transform(aspect);
        let hovered = self.hit(aspect);
        let mut vertices = Vec::with_capacity(4 + PANELS * (SEGMENTS + 1) * 2);
        let scale = Self::hud_scale(aspect);
        for x in [-1., 1.] {
            for y in [1., -1.] {
                vertices.push(Vertex {
                    clip: [x, y, 0., 1.],
                    uv: (Vec2::splat(0.5) + Vec2::new(x, -y) * 0.5 * scale).to_array(),
                    style: [if self.overlay { -2. } else { -1. }, self.position],
                    mark: 0.,
                });
            }
        }
        for i in 0..PANELS {
            let half = self.half_width(i);
            let active = (half - HALF_SIDE) / (HALF_MAIN - HALF_SIDE);
            for segment in 0..=SEGMENTS {
                let u = segment as f32 / SEGMENTS as f32;
                let angle = i as f32 * STEP + (u * 2. - 1.) * half;
                let (x, z) = angle.sin_cos();
                for v in [0., 1.] {
                    let world = Vec3::new(x, (1. - 2. * v) * self.half_height(i), -z);
                    vertices.push(Vertex {
                        clip: (transform * world.extend(1.)).to_array(),
                        uv: [u, v],
                        style: [active, if hovered == Some(i) { 1. } else { 0. }],
                        mark: self.marks[i] as f32,
                    });
                }
            }
        }
        vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_hit_matches_the_scaled_hud_and_no_empty_panel_is_selectable() {
        let mut s = Scene::default();
        for aspect in [0.6, 1.0, 16. / 9., 2.4] {
            let [x, y, w, h] = crate::art::UNDO;
            s.pointer = Some(
                Vec2::new((x + w * 0.5) / 800. - 1., 1. - (y + h * 0.5) / 450.)
                    / Scene::hud_scale(aspect),
            );
            assert!(s.hud_hit(aspect, crate::art::UNDO));
            assert!(!s.hud_hit(aspect, crate::art::CONFIRM));
        }
        s.pointer = Some(Vec2::X * 0.7);
        s.slots[2] = false;
        assert_eq!(s.hit(1.78), None);
    }

    #[test]
    fn center_ray_tracks_navigation_and_stays_bounded() {
        let mut s = Scene {
            pointer: Some(Vec2::ZERO),
            ..Scene::default()
        };
        for (step, expected) in [(0, 1), (1, 2), (1, 2), (-1, 1), (-1, 0), (-1, 0)] {
            s.step(step);
            assert!(!s.tick(1.0));
            for aspect in [0.6, 1.33, 1.78, 2.4] {
                assert_eq!(s.hit(aspect), Some(expected));
            }
        }
    }

    #[test]
    fn picking_ignores_empty_space_and_finds_sides() {
        let mut s = Scene::default();
        for (p, expected) in [
            (Vec2::Y, None),
            (Vec2::X * -0.7, Some(0)),
            (Vec2::X * 0.7, Some(2)),
        ] {
            s.pointer = Some(p);
            assert_eq!(s.hit(1.78), expected);
        }
    }

    #[test]
    fn mesh_is_curved_and_does_not_overlap_during_motion() {
        let mut s = Scene::default();
        s.step(1);
        s.zoom_by(100.);
        for _ in 0..90 {
            s.tick(1. / 60.);
            assert!(s.half_width(1) + s.half_width(2) < STEP);
            assert!(s.zoom <= 1.2);
        }
        let v = s.vertices(16. / 9.);
        let last = 4 + 2 * (SEGMENTS + 1) * 2;
        assert!(v[last].clip[3] < v[last + SEGMENTS].clip[3]);
    }
}
