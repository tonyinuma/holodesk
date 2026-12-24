//! Commands are local to HoloDesk. Only a confirmed live panel can change a
//! real window. Persist marks by identity so Tab never retargets a selection.
use crate::{
    art,
    capture::Target,
    layout::{self, Request},
    Preview,
};
use winit::keyboard::ModifiersState;

#[derive(Default)]
pub(super) struct Interaction {
    pub modifiers: ModifiersState,
    pub marks: Vec<Target>,
    pub history: layout::History,
    pub notice: Option<&'static str>,
}

impl Interaction {
    fn toggle(&mut self, target: Target) {
        self.notice = None;
        if let Some(i) = self.marks.iter().position(|t| *t == target) {
            self.marks.remove(i);
        } else if self.marks.len() < 2 {
            self.marks.push(target);
        } else {
            self.notice = Some("Ya hay dos ventanas. Pulsa Enter o desmarca una.");
        }
    }

    pub fn reset(&mut self) {
        self.notice = None;
        self.marks.clear();
    }
}

impl Preview {
    pub(super) fn sync_controls(&mut self) {
        self.scene.marks = self
            .sources
            .slots()
            .into_iter()
            .map(|t| {
                t.and_then(|t| self.interaction.marks.iter().position(|m| *m == t))
                    .map_or(0, |n| n as u8 + 1)
            })
            .collect();
        self.renderer.hud(art::Hud {
            live: self.scene.overlay,
            marks: self.interaction.marks.len(),
            history: self.interaction.history.len(),
            settings: self.settings,
            shortcut: self.shortcut.label(),
            notice: self.interaction.notice,
            appearance: self.appearance,
            query: self.sources.search.query.clone(),
            profile: self.sources.search.profile,
            results: self.sources.targets.len(),
        });
    }

    fn ready(&self, i: usize) -> Option<Target> {
        if !self.scene.overlay || self.sources.pending.is_some() {
            return None;
        }
        let t = self.sources.slots().get(i).copied().flatten()?;
        let minimized = self.sources.minimized.get(i) == Some(&true);
        if minimized {
            t.minimized().then_some(t)
        } else {
            (self.renderer.available(i) && !t.minimized()).then_some(t)
        }
    }

    pub(super) fn toggle_mark(&mut self, i: usize) {
        if let Some(target) = self.ready(i) {
            self.interaction.toggle(target);
        } else {
            self.interaction.notice = Some("Espera la captura o pulsa F5 para actualizar.");
        }
    }

    fn finish_layout(&mut self, result: Result<(), &'static str>, message: &'static str) {
        match result {
            Ok(()) => {
                self.interaction.notice = Some(message);
                // Replace the live image before Windows retains a taskbar preview.
                self.sync_controls();
                if self.visible() {
                    let _ = self.renderer.draw(&self.scene, &self.window);
                }
                self.dismiss = true;
            }
            Err(msg) => self.interaction.notice = Some(msg),
        }
        self.dirty = true;
    }

    pub(super) fn confirm(&mut self, i: usize) {
        if !self.scene.overlay {
            return;
        }
        let request = match self.interaction.marks.as_slice() {
            [] => {
                let Some(target) = self.ready(i) else {
                    self.interaction.notice = Some("Espera la captura o pulsa F5 para actualizar.");
                    return;
                };
                Request::Maximize(target)
            }
            [left, right] => {
                // Revalidate both marks in case a source was minimized meanwhile.
                let slots = self.sources.slots();
                for (slot, target) in slots.iter().enumerate() {
                    if target.is_some_and(|t| t == *left || t == *right)
                        && self.ready(slot).is_none()
                    {
                        self.interaction.notice =
                            Some("Falta una captura. Pulsa F5 y elige de nuevo.");
                        return;
                    }
                }
                Request::Split(*left, *right)
            }
            _ => {
                self.interaction.notice =
                    Some("Elige una segunda ventana para dividir la pantalla.");
                return;
            }
        };
        let area = layout::work_area(&self.window);
        // Remove topmost and stop every WGC session before modifying a target.
        self.overlay(false);
        let result = area.and_then(|area| self.interaction.history.apply(request, area));
        self.finish_layout(
            result,
            "Distribución aplicada. Puedes deshacerla con Ctrl+Z.",
        );
    }

    pub(super) fn undo(&mut self) {
        if self.interaction.history.len() == 0 {
            self.interaction.notice = Some("No quedan cambios por deshacer.");
            return;
        }
        self.overlay(false);
        let result = self.interaction.history.undo();
        self.finish_layout(result, "Distribución anterior restaurada.");
    }

    fn on_confirm(&self) -> bool {
        self.scene.overlay
            && self.interaction.marks.len() == 2
            && self.interaction.notice.is_none()
            && self.scene.hud_hit(self.renderer.aspect(), art::CONFIRM)
    }

    pub(super) fn actionable(&self) -> bool {
        self.on_control()
            || !self.settings
                && (self.on_confirm()
                    || self
                        .scene
                        .hit(self.renderer.aspect())
                        .is_some_and(|i| !self.scene.overlay || self.ready(i).is_some()))
    }

    pub(super) fn click(&mut self) {
        if self.click_control() {
            return;
        }
        if self.on_confirm() {
            self.confirm(self.scene.selected);
            return;
        }
        if let Some(i) = self.scene.hit(self.renderer.aspect()) {
            if !self.scene.overlay {
                self.scene.selected = i;
            } else if self.interaction.modifiers.control_key() || !self.interaction.marks.is_empty()
            {
                self.toggle_mark(i);
            } else {
                self.confirm(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_have_a_stable_order_and_limit() {
        let mut ui = Interaction::default();
        let (a, b, c) = (Target::mock(1), Target::mock(2), Target::mock(3));
        ui.toggle(b);
        ui.toggle(a);
        ui.toggle(c);
        assert_eq!(ui.marks, [b, a]);
        assert!(ui.notice.is_some());
        ui.toggle(b);
        ui.toggle(c);
        assert_eq!(ui.marks, [a, c]);
        ui.reset();
        assert!(ui.marks.is_empty() && ui.notice.is_none());
    }
}
