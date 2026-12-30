//! The wheel, and two fingers on a touchpad, move what the pointer is
//! over: a list put up over everything (the document manager, a list of
//! places, the settings, the review manager), the AI pane, the source
//! pane, or else the pages.
//!
//! The panes and the lists go by whole rows. A touchpad moves a pixel or
//! less at a time, so what falls short of a row is kept for the next
//! move, as long as it moves the same thing. As in Vim, a pane moved by
//! the wheel carries its cursor along only where the cursor would leave
//! it. The lists stop at their ends, where their arrow keys go round:
//! one swipe too many is not to start over at the top.

use super::slides::Paging;
use super::{SCROLL_MARGIN, Viewer, ai_pane};

/// What the wheel moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Over {
    Pages,
    Source,
    Ai,
    List,
}

/// What the wheel moved last, and how far it went beyond the rows it
/// moved, in device pixels.
#[derive(Default)]
pub(super) struct Wheel {
    last: Option<(Over, f64)>,
}

impl Wheel {
    /// The whole rows, `step` device pixels high, that `dy` more pixels
    /// of the wheel over `over` make with what was kept of it.
    fn rows(&mut self, over: Over, dy: f64, step: f64) -> isize {
        let kept = match self.last {
            Some((last, kept)) if last == over => kept,
            _ => 0.0,
        };
        let total = kept + dy;
        let rows = (total / step.max(1.0)).trunc();
        self.last = Some((over, total - rows * step.max(1.0)));
        rows as isize
    }
}

impl Viewer {
    /// The wheel was turned, or two fingers moved on the touchpad, by
    /// `dx` across and `dy` down (down where it is more than none), in
    /// device pixels, with the pointer at `at` in the window. Returns
    /// whether anything moved, so that there is something to draw.
    pub fn wheel(&mut self, dx: f64, dy: f64, at: (f64, f64)) -> bool {
        let at = self.content_point(at);
        if at.1 < 0.0 {
            return false;
        }
        let over = self.wheel_over(at);
        let step = match over {
            Over::Pages => {
                self.pointer.wheel.last = None;
                let shown = self.where_shown();
                self.scroll(dx, dy);
                return self.where_shown() != shown;
            }
            Over::Source => self.source_metrics.2,
            Over::Ai => ai_pane::ROW * self.scale,
            Over::List => crate::ui::tokens::ROW * self.scale,
        };
        let by = self.pointer.wheel.rows(over, dy, step);
        if by == 0 {
            return false;
        }
        match over {
            Over::Pages => false,
            Over::Source => {
                let (columns, visible) = self.source_size;
                self.editor
                    .as_mut()
                    .is_some_and(|editor| editor.scroll_rows(by, columns, visible, SCROLL_MARGIN))
            }
            Over::Ai => self.ai_scroll(by),
            Over::List => {
                if self.is_picking() {
                    self.picker_wheel(by)
                } else if self.is_setting() {
                    self.scroll_slider(self.card_point(at), by.signum())
                        .unwrap_or_else(|| self.settings_wheel(by))
                } else if self.layer_open() {
                    self.layer_wheel(by)
                } else {
                    self.review_wheel(by)
                }
            }
        }
    }

    /// What the wheel moves with the pointer at `at`.
    fn wheel_over(&self, at: (f64, f64)) -> Over {
        if self.layer_open() {
            return Over::List;
        }
        // A talk given and the grid of pages are the pages alone.
        if self.grid.is_some() || self.is_presenting() || self.paging == Paging::Slides {
            return Over::Pages;
        }
        let within = |(left, top, width, height): (f64, f64, f64, f64)| {
            at.0 >= left && at.0 < left + width && at.1 >= top && at.1 < top + height
        };
        let listing = self.is_picking() || self.is_setting() || self.is_reviewing();
        if listing && self.pointer.panels.iter().copied().any(within) {
            return Over::List;
        }
        let text_height = f64::from(self.window.1.saturating_sub(self.status_height()));
        if at.1 < 0.0 || at.1 >= text_height {
            return Over::Pages;
        }
        let ai = self.ai_width();
        if ai > 0 && at.0 >= f64::from(self.window.0 - ai) {
            return Over::Ai;
        }
        if self.editor.is_some() && at.0 < f64::from(self.split().0) {
            return Over::Source;
        }
        Over::Pages
    }
}

#[cfg(test)]
mod tests {
    use super::{Over, Wheel};

    #[test]
    fn what_falls_short_of_a_row_is_kept_while_the_same_thing_moves() {
        let mut wheel = Wheel::default();
        assert_eq!(wheel.rows(Over::Source, 10.0, 17.0), 0);
        assert_eq!(wheel.rows(Over::Source, 10.0, 17.0), 1);
        assert_eq!(wheel.rows(Over::Source, -20.0, 17.0), -1);
        // Over another thing it begins again.
        assert_eq!(wheel.rows(Over::Ai, 10.0, 17.0), 0);
        assert_eq!(wheel.rows(Over::Ai, 60.0, 17.0), 4);
    }
}
