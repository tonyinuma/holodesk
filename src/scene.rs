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
    pub slots: Vec<bool>,
    pub marks: Vec<u8>,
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
            slots: vec![true; PANELS],
            marks: vec![0; PANELS],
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
        let next =
            (self.selected as i32 + direction).clamp(0, self.slots.len() as i32 - 1) as usize;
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

    // Fit the entire catalog into one gently curved grid. Keep the original
    // cylindrical camera for the three-panel view. The last row stays centered.
    fn cell(&self, i: usize, aspect: f32) -> (Vec2, Vec2) {
        let n = self.slots.len();
        // Compare the two integer layouts around the continuous optimum.
        // Rounding alone can add a nearly empty row on wide screens.
        let pitch_for = |cols: usize| {
            (1.88 * aspect / cols as f32).min(1.72 * PANEL_RATIO / n.div_ceil(cols) as f32)
        };
        let ideal = (n as f32 * 1.88 * aspect / (1.72 * PANEL_RATIO)).sqrt();
        let mut cols = (ideal as usize).clamp(1, n);
        if cols < n && pitch_for(cols + 1) > pitch_for(cols) {
            cols += 1;
        }
        let rows = n.div_ceil(cols);
        let row = i / cols;
        let in_row = (n - row * cols).min(cols);
        let pitch = pitch_for(cols);
        let half =
            Vec2::new(0.46 * pitch / aspect, 0.46 * pitch / PANEL_RATIO) * self.zoom.min(1.05);
        let center = Vec2::new(
            (i % cols) as f32 - (in_row as f32 - 1.) / 2.,
            (rows as f32 - 1.) / 2. - row as f32,
        ) * Vec2::new(pitch / aspect, pitch / PANEL_RATIO);
        (center, half)
    }

    pub fn hit(&self, aspect: f32) -> Option<usize> {
        let p = self.pointer?;
        if self.slots.len() > PANELS {
            return (0..self.slots.len()).find(|&i| {
                let (center, half) = self.cell(i, aspect);
                let q = (p - center) / half;
                q.x.abs() < 1. && q.y.abs() < 0.97 + 0.03 * q.x * q.x
            });
        }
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
        let mut vertices = Vec::with_capacity(8 + self.slots.len() * (SEGMENTS + 1) * 2);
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
        for i in 0..self.slots.len() {
            if self.slots.len() > PANELS {
                let (center, half) = self.cell(i, aspect);
                let active = i == self.selected;
                for segment in 0..=SEGMENTS {
                    let u = segment as f32 / SEGMENTS as f32;
                    let x = u * 2. - 1.;
                    for v in [0., 1.] {
                        let offset = Vec2::new(x, (1. - 2. * v) * (0.97 + 0.03 * x * x));
                        let pos = center + offset * half;
                        vertices.push(Vertex {
                            clip: [pos.x, pos.y, 0.5, 1.],
                            uv: [u, v],
                            style: [
                                if active { 1. } else { 0.65 },
                                if hovered == Some(i) { 1. } else { 0. },
                            ],
                            mark: self.marks[i] as f32,
                        });
                    }
                }
                continue;
            }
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
        if !self.overlay {
            for i in 0..4 {
                let mut top = vertices[i];
                top.style[0] = -2.;
                vertices.push(top);
            }
        }
        vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_windows_use_two_rows_on_widescreen() {
        let scene = Scene {
            slots: vec![true; 5],
            ..Default::default()
        };
        let cell = |i| scene.cell(i, 16. / 9.).0;
        assert_eq!(cell(0).y, cell(2).y);
        assert_eq!(cell(3).y, cell(4).y);
        assert_eq!(cell(3).x, -cell(4).x);
        assert!(cell(2).y > cell(3).y);
    }

    #[test]
    fn each_window_has_a_visible_click_target_in_the_overview() {
        for count in [4, 5, 7, 10, 21, 60] {
            let mut scene = Scene {
                slots: vec![true; count],
                marks: vec![0; count],
                overlay: true,
                ..Default::default()
            };
            for aspect in [0.7, 1., 1.778, 2.3] {
                for i in 0..count {
                    let (center, half) = scene.cell(i, aspect);
                    assert!((center.abs() + half).max_element() < 1.);
                    scene.pointer = Some(center);
                    assert_eq!(scene.hit(aspect), Some(i));
                }
                assert_eq!(scene.vertices(aspect).len(), 4 + count * (SEGMENTS + 1) * 2);
            }
        }
    }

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
