use crate::{art, Preview};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    feature = "installed",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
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
            1178.,
            match self {
                Self::Opacity => 206.,
                Self::Sharpness => 271.,
            },
            360.,
            53.,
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
    pub(super) fn on(&self, bounds: [f32; 4]) -> bool {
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
        self.on(art::GEAR)
            || if self.settings {
                self.drag.is_some()
                    || Slider::BOTH.into_iter().any(|s| self.on(s.bounds()))
                    || self.on(art::GLASS)
                    || self.on(art::RESET)
                    || self.on(art::SHORTCUT)
                    || (self.scene.overlay && self.on(art::PROFILE))
                    || (self.interaction.history.len() > 0 && self.on(art::UNDO))
            } else {
                self.scene.overlay
                    && ((self.sources.targets.is_empty() && self.on(art::ALL))
                        || (!self.sources.search.query.is_empty() && self.on(art::CLEAR)))
            }
    }

    pub(super) fn click_control(&mut self) -> bool {
        if self.on(art::GEAR) {
            self.settings = !self.settings;
            self.drag = None;
            self.interaction.notice = None;
            return true;
        }
        if !self.settings {
            if self.scene.overlay && self.sources.targets.is_empty() && self.on(art::ALL) {
                self.sources.search.profile = crate::filter::Profile::All;
                self.sources.search.query.clear();
                self.refresh();
                return true;
            }
            if !self.sources.search.query.is_empty() && self.on(art::SEARCH) {
                if self.on(art::CLEAR) {
                    self.clear_query();
                }
                return true;
            }
            return false;
        }
        // The open drawer consumes every click, including the one that
        // dismisses it. A panel behind the controls can never be selected.
        if let Some(s) = Slider::BOTH.into_iter().find(|s| self.on(s.bounds())) {
            self.drag = Some(s);
            self.drag_slider();
        } else if self.on(art::GLASS) {
            self.appearance.glass = !self.appearance.glass;
        } else if self.on(art::RESET) {
            self.appearance = Appearance::default();
        } else if self.on(art::SHORTCUT) {
            self.cycle_shortcut = true;
        } else if self.on(art::UNDO) && self.interaction.history.len() > 0 {
            self.settings = false;
            self.undo();
        } else if self.scene.overlay && self.on(art::PROFILE) {
            self.next_profile();
        } else if !self.on(art::DRAWER) {
            self.settings = false;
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
