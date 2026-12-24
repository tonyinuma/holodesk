use crate::{art, Preview};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Appearance {
    pub opacity: u8,
    pub sharpness: u8,
    pub glass: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            opacity: 85,
            sharpness: 35,
            glass: false,
        }
    }
}

impl Appearance {
    pub fn uniform(self) -> [f32; 4] {
        [
            self.opacity.clamp(15, 100) as f32 / 100.,
            self.sharpness.min(100) as f32 / 100.,
            u8::from(self.glass) as f32,
            1.,
        ]
    }
}

#[derive(Clone, Copy)]
pub enum Slider {
    Opacity,
    Sharpness,
}

impl Slider {
    pub const BOTH: [Self; 2] = [Self::Opacity, Self::Sharpness];

    pub fn bounds(self) -> [f32; 4] {
        [
            match self {
                Self::Opacity => 147.,
                Self::Sharpness => 561.,
            },
            733.,
            360.,
            74.,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Opacity => "Opacidad",
            Self::Sharpness => "Nitidez",
        }
    }

    pub fn value(self, a: Appearance) -> u8 {
        match self {
            Self::Opacity => a.opacity,
            Self::Sharpness => a.sharpness,
        }
    }

    fn min(self) -> u8 {
        match self {
            Self::Opacity => 15,
            Self::Sharpness => 0,
        }
    }

    pub fn fraction(self, a: Appearance) -> f32 {
        (self.value(a) - self.min()) as f32 / (100 - self.min()) as f32
    }

    fn set(self, a: &mut Appearance, value: u8) {
        let dst = match self {
            Self::Opacity => &mut a.opacity,
            Self::Sharpness => &mut a.sharpness,
        };
        *dst = value.clamp(self.min(), 100);
    }

    pub fn step(self, a: &mut Appearance, delta: i8) {
        self.set(a, self.value(*a).saturating_add_signed(delta));
    }

    fn move_to(self, a: &mut Appearance, x: f32) {
        let [left, _, width, _] = self.bounds();
        let fraction = ((x - left) / width).clamp(0., 1.);
        self.set(
            a,
            self.min() + (fraction * (100 - self.min()) as f32).round() as u8,
        );
    }
}

impl Preview {
    fn on(&self, bounds: [f32; 4]) -> bool {
        self.scene.hud_hit(self.renderer.aspect(), bounds)
    }

    pub(super) fn drag_slider(&mut self) {
        if let (Some(slider), Some(pointer)) =
            (self.drag, self.scene.hud_pointer(self.renderer.aspect()))
        {
            slider.move_to(&mut self.appearance, pointer.x);
        }
    }

    pub(super) fn on_control(&self) -> bool {
        self.drag.is_some()
            || Slider::BOTH.into_iter().any(|s| self.on(s.bounds()))
            || self.on(art::GLASS)
            || self.on(art::RESET)
            || (self.scene.overlay
                && (self.on(art::PROFILE)
                    || (self.on(art::GROUP) && self.sources.pages() > 1)
                    || (self.on(art::CLEAR) && !self.sources.search.query.is_empty())))
    }

    pub(super) fn click_control(&mut self) -> bool {
        if let Some(s) = Slider::BOTH.into_iter().find(|s| self.on(s.bounds())) {
            self.drag = Some(s);
            self.drag_slider();
        } else if self.on(art::GLASS) {
            self.appearance.glass = !self.appearance.glass;
        } else if self.on(art::RESET) {
            self.appearance = Appearance::default();
        } else if self.scene.overlay && self.on(art::PROFILE) {
            self.next_profile();
        } else if self.scene.overlay && self.on(art::GROUP) {
            self.next_page();
        } else if self.scene.overlay && self.on(art::CLEAR) {
            self.clear_query();
        } else {
            return self.on(art::TOOLBAR) || (self.scene.overlay && self.on(art::SEARCH));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slider_and_keyboard_clamp_and_agree() {
        let mut a = Appearance::default();
        assert_eq!(a.uniform(), [0.85, 0.35, 0., 1.]);
        for s in Slider::BOTH {
            let [x, _, width, _] = s.bounds();
            s.move_to(&mut a, x - 50.);
            s.step(&mut a, -5);
            assert_eq!(s.value(a), s.min());
            s.move_to(&mut a, x + width * 2.);
            s.step(&mut a, 5);
            assert_eq!(s.value(a), 100);
            s.step(&mut a, -5);
            let pos = x + s.fraction(a) * width;
            s.move_to(&mut a, pos);
            assert_eq!(s.value(a), 95);
        }
    }
}
