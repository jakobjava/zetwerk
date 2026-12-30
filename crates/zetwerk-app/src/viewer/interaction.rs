//! Feedback for a live window. Headless callers get the finished layout
//! immediately. Only the window supplies frame times and pointer positions.
use super::{Scene, TextureId, Viewer};
use crate::ui::{motion::Motion, tokens as t};
use std::time::{Duration, Instant};

pub(super) type Rows = (&'static str, usize, usize, usize, f64, f64, bool);
#[derive(Default)]
pub(super) struct Interaction {
    motion: Motion,
    now: Option<Instant>,
    grid: Option<Grid>,
    hover: Option<usize>,
    label: Option<Instant>,
    pressed: Option<(usize, Option<Instant>)>,
}

/// Hit rectangles are independent of the animated position of the focus band.
#[derive(Clone, Copy)]
struct Grid {
    origin: (f64, f64),
    size: (f64, f64),
    cols: usize,
    count: usize,
    view: &'static str,
}

impl Grid {
    fn hit(self, (x, y): (f64, f64)) -> Option<usize> {
        let x = x - self.origin.0;
        let y = y - self.origin.1;
        if x < 0.0 || y < 0.0 || x >= self.cols as f64 * self.size.0 {
            return None;
        }
        let index = (y / self.size.1) as usize * self.cols + (x / self.size.0) as usize;
        (index < self.count).then_some(index)
    }

    fn pos(self, at: usize) -> (f64, f64) {
        (
            self.origin.0 + (at % self.cols) as f64 * self.size.0,
            self.origin.1 + (at / self.cols) as f64 * self.size.1,
        )
    }
}

impl Viewer {
    pub(crate) fn desktop_scene(
        &mut self,
        now: Instant,
        reduced: bool,
        has: &dyn Fn(TextureId) -> bool,
    ) -> Scene {
        self.interaction.now = Some(now);
        self.interaction.motion.reduced = reduced;
        let mut scene = self.scene(has);
        self.interaction.now = None;
        let bar = self.status_height() as f32;
        self.interaction
            .motion
            .draw(&mut scene, now, bar, self.scale as f32);
        if scene.ui.card.is_none() {
            self.clear_hover();
            self.interaction.grid = None;
        }
        scene
    }

    pub(crate) fn animating(&self) -> bool {
        self.interaction.motion.active || matches!(self.interaction.pressed, Some((_, Some(_))))
    }

    pub(crate) fn label_deadline(&self) -> Option<Instant> {
        self.interaction
            .label
            .filter(|_| self.interaction.hover.is_some())
    }

    pub(crate) fn clear_hover(&mut self) -> bool {
        self.interaction.label = None;
        self.interaction.pressed = None;
        self.interaction.hover.take().is_some()
    }

    pub(crate) fn direct_motion(&mut self, direct: bool) {
        self.interaction.motion.direct = direct;
    }

    pub(super) fn card_point(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (x, y - f64::from(self.interaction.motion.offset))
    }

    pub(crate) fn hover(&mut self, at: (f64, f64), now: Instant) -> bool {
        let point = self.content_point(at);
        let hit = self
            .interaction
            .grid
            .filter(|_| point.1 >= 0.0)
            .and_then(|grid| grid.hit(self.card_point(point)));
        if hit == self.interaction.hover {
            return false;
        }
        let ready = self.interaction.hover.is_some() && self.interaction.label.is_none();
        self.interaction.hover = hit;
        self.interaction.label = hit
            .filter(|_| !ready)
            .map(|_| now + Duration::from_millis(t::LABEL_DELAY));
        true
    }

    pub(crate) fn mouse_button(&mut self, down: bool, now: Instant) {
        self.direct_motion(true);
        if down {
            self.interaction.pressed = self.interaction.hover.map(|i| (i, None));
        } else if let Some((i, _)) = self.interaction.pressed {
            self.interaction.pressed = (!self.interaction.motion.reduced).then_some((i, Some(now)));
        }
    }

    pub(super) fn separate_band(&self) -> bool {
        self.interaction.now.is_some()
    }

    pub(super) fn row_feedback(&mut self, scene: &mut Scene, has: &dyn Fn(TextureId) -> bool) {
        let Some(now) = self.interaction.now else {
            return;
        };
        let Some((view, cols, count, chosen, width, height, filtering)) = self.feedback_rows()
        else {
            return;
        };
        let inset = (t::PANE_PAD + t::PANE_GAP) * self.scale;
        let grid = Grid {
            origin: (inset, inset + t::PANE_HEAD * self.scale),
            size: (width * self.scale, height * self.scale),
            cols,
            count,
            view,
        };
        if self.interaction.grid.is_some_and(|g| g.view != view) {
            self.clear_hover();
        }
        self.interaction.grid = Some(grid);
        scene.ui.view = Some(view);
        scene.ui.filtering = filtering;
        if chosen < count {
            scene.ui.focus = Some(scene.quads.len());
            self.feedback_band(scene, has, grid, chosen, true);
            if scene.ui.focus == Some(scene.quads.len()) {
                scene.ui.focus = None;
            }
        }
        let hover = self.interaction.hover.filter(|i| *i < count);
        if let Some(i) = hover.filter(|i| *i != chosen) {
            self.feedback_band(scene, has, grid, i, false);
        }
        if let Some((index, released)) = self.interaction.pressed {
            let fade = released.map_or(0.0, |start| {
                now.saturating_duration_since(start).as_secs_f32() * 1000.0 / t::RELEASE as f32
            });
            if fade >= 1.0 || index >= count {
                self.interaction.pressed = None;
            } else {
                let first = scene.quads.len();
                self.feedback_band(scene, has, grid, index, false);
                scene.ui.effects.push((
                    first..scene.quads.len(),
                    1.0 - crate::ui::motion::ease(fade),
                    self.status_height() as f32,
                ));
            }
        }
        if self
            .interaction
            .label
            .is_some_and(|deadline| deadline <= now)
        {
            self.interaction.label = None;
        }
        if let Some(index) = hover
            && self.interaction.label.is_none()
            && let Some(label) = self.row_label(view, index)
        {
            let markup = crate::chrome::text_markup(&[label]);
            let (x, y) = grid.pos(index);
            let right = f64::from(self.window.0) - inset;
            let scale = self.scale;
            self.render_panel(scene, has, &markup, None, |(w, _)| {
                (x.min(right - w).max(inset), y + grid.size.1 + 4.0 * scale)
            });
        }
    }

    fn feedback_band(
        &mut self,
        scene: &mut Scene,
        has: &dyn Fn(TextureId) -> bool,
        grid: Grid,
        index: usize,
        focus: bool,
    ) {
        let (x, y) = grid.pos(index);
        let width = grid.size.0 / self.scale;
        let height = grid.size.1 / self.scale;
        let (fill, stroke) = if focus {
            (format!("{}59", t::HERE), format!("{}aa", t::HERE))
        } else {
            (format!("{}10", t::TEXT), format!("{}00", t::TEXT))
        };
        let markup = format!(
            r#"#set page(width: {width}pt,height: {height}pt, margin:0pt,fill:none)
#rect(width:100%,height:100%,radius:{}pt,fill:rgb("{fill}"),stroke:1pt+rgb("{stroke}"))"#,
            t::CORNER_ROW
        );
        self.render_panel(scene, has, &markup, None, |_| (x, y));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "scene fixtures have known geometry")]
mod tests {
    use super::super::tests::{editing, press};
    use super::*;

    #[test]
    fn layer_changes_during_motion_and_sleeps_after_closing() {
        let (mut viewer, dir) = editing("= Sea\n\nWords.\n");
        let start = Instant::now();
        press(&mut viewer, "<Space>");
        let opening = viewer.desktop_scene(start, false, &|_| false);
        assert!(opening.ui.focus.is_some());
        assert!(viewer.animating());
        press(&mut viewer, "i");
        let next = viewer.desktop_scene(start + Duration::from_millis(45), false, &|_| false);
        assert_eq!(next.ui.view, Some("Insert"));
        press(&mut viewer, "3j");
        let list = viewer.picker.as_ref().unwrap();
        assert_eq!(list.listing().2, 3);
        let _ = viewer.desktop_scene(start + Duration::from_millis(65), false, &|_| false);
        press(&mut viewer, "<Esc><Esc>");
        let _ = viewer.desktop_scene(start + Duration::from_millis(90), false, &|_| false);
        let closed = viewer.desktop_scene(start + Duration::from_millis(400), false, &|_| false);
        assert!(closed.ui.card.is_none());
        assert!(!viewer.animating());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn context_actions_do_not_edit_the_file() {
        let (mut viewer, dir) = editing("The text.\n");
        viewer.context_actions((250.0, 150.0));
        assert_eq!(viewer.picker_title(), Some("Actions"));
        press(&mut viewer, "<Esc><Esc>:actions<CR>");
        assert_eq!(viewer.picker_title(), Some("Actions"));
        assert_eq!(viewer.text(), Some("The text.\n"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reduced_motion_keeps_hover_and_the_named_navigation_paths() {
        let (mut viewer, dir) = editing("= First\n\nText.\n");
        viewer.resize((900, 800), 1.0);
        let now = Instant::now();
        press(&mut viewer, ":navigate<CR>");
        let scene = viewer.desktop_scene(now, true, &|_| false);
        assert!(scene.ui.focus.is_some());
        assert!(!viewer.animating());
        assert!(viewer.hover((60.0, 90.0), now));
        let deadline = viewer.label_deadline().unwrap();
        assert_eq!(deadline, now + Duration::from_millis(350));
        let label = viewer.desktop_scene(deadline, true, &|_| false);
        assert!(label.quads.len() > scene.quads.len());
        assert!(viewer.label_deadline().is_none());
        press(&mut viewer, "<Esc>:navigate insert<CR>/table<Esc>");
        assert_eq!(viewer.picker.as_ref().unwrap().listing().1[0], "table");
        assert!(!viewer.animating());
        let _ = std::fs::remove_dir_all(dir);
    }
}
