//! Transitions are sampled only on a requested frame. The editor always
//! owns the final layout. Retargeting starts where the last motion reached.
use super::tokens as t;
use crate::gpu::Quad;
use crate::viewer::Scene;
use std::ops::Range;
use std::time::{Duration, Instant};

pub(crate) fn ease(x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    // Solve the time coordinate of cubic-bezier(.2,.8,.2,1).
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..15 {
        let u = f32::midpoint(lo, hi);
        if u * (0.6 - 0.6 * u + u * u) < x {
            lo = u;
        } else {
            hi = u;
        }
    }
    let u = f32::midpoint(lo, hi);
    u * (2.4 - 1.8 * u + 0.4 * u * u)
}

#[derive(Default)]
struct Slide {
    from: f32,
    to: f32,
    start: Option<Instant>,
    ms: u64,
}

impl Slide {
    fn sample(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.to;
        };
        let fraction = now.saturating_duration_since(start).as_secs_f32() * 1000.0 / self.ms as f32;
        self.from + (self.to - self.from) * ease(fraction)
    }

    fn set(&mut self, now: Instant, to: f32, ms: u64) -> f32 {
        if ms == 0 {
            self.start = None;
            self.to = to;
        } else if (self.to - to).abs() > f32::EPSILON {
            self.from = self.sample(now);
            self.to = to;
            self.start = Some(now);
            self.ms = ms;
        }
        if self
            .start
            .is_some_and(|s| now >= s + Duration::from_millis(self.ms))
        {
            self.start = None;
        }
        self.sample(now)
    }
}

/// Indices refer to the unanimated scene, where paper is drawn first.
#[derive(Default)]
pub(crate) struct Layout {
    pub roof: Range<usize>,
    pub effects: Vec<(Range<usize>, f32, f32)>,
    pub card: Option<(usize, f32)>,
    pub floats: Vec<Range<usize>>,
    pub focus: Option<usize>,
    pub view: Option<&'static str>,
    pub filtering: bool,
}

#[derive(Default)]
pub(crate) struct Motion {
    edge: Slide,
    x: Slide,
    y: Slide,
    opacity: Slide,
    view: Option<&'static str>,
    arrived: Option<Instant>,
    previous: Vec<Quad>,
    roof: Vec<Quad>,
    card: Vec<Quad>,
    height: f32,
    floats: Vec<Quad>,
    pub reduced: bool,
    pub direct: bool,
    pub active: bool,
    pub offset: f32,
}

impl Motion {
    pub fn draw(&mut self, scene: &mut Scene, now: Instant, bar: f32, scale: f32) {
        self.active = false;
        self.offset = 0.0;
        if self.reduced {
            self.direct = false;
            return;
        }
        self.layer(scene, now, bar, scale);
        self.panels(scene, now, scale);
        self.direct = false;
        self.active |= [&self.edge, &self.x, &self.y, &self.opacity]
            .iter()
            .any(|v| v.start.is_some());
    }

    fn layer(&mut self, scene: &mut Scene, now: Instant, bar: f32, scale: f32) {
        let ui = &mut scene.ui;
        let target = ui.card.map_or(0.0, |(_, height)| height);
        let shown = self.edge.set(now, target, t::ARRIVE).round();

        let delta = shown - target;
        if ui.card.is_none() {
            self.x.start = None;
            self.y.start = None;
        }
        if target == 0.0 && shown == 0.0 {
            self.card.clear();
            self.previous.clear();
            self.arrived = None;
            self.view = None;
            return;
        }
        for quad in &mut scene.quads[..ui.roof.start] {
            quad.y += delta;
        }
        for rect in scene
            .paper
            .pages
            .iter_mut()
            .chain(&mut scene.paper.pictures)
        {
            rect[1] += delta;
        }
        let changed = self.view != ui.view;
        let Some((start, _)) = ui.card else {
            // The action already happened. Only the pixels of the outgoing
            // layer survive, so a new key goes directly to the document.
            let first = scene.quads.len();
            scene.quads.extend_from_slice(&self.roof);
            move_roof(&mut scene.quads[first..], shown - self.height);
            scene.quads.extend(self.card.iter().copied().map(|mut q| {
                q.y += shown - self.height;
                q
            }));
            ui.effects.push((first..scene.quads.len(), 1.0, bar));
            return;
        };
        self.roof.clear();
        self.roof.extend_from_slice(&scene.quads[ui.roof.clone()]);
        move_roof(&mut scene.quads[ui.roof.clone()], delta);
        if changed {
            if self.view.is_some() {
                self.previous = std::mem::take(&mut self.card);
                self.arrived = Some(now);
            }
            self.view = ui.view;
        }
        if let Some(i) = ui.focus {
            let q = &mut scene.quads[i];
            let ms = if self.direct || changed {
                0
            } else if ui.filtering {
                t::SORT
            } else {
                t::GLIDE
            };
            q.x = self.x.set(now, q.x, ms).round();
            q.y = self.y.set(now, q.y, ms).round();
        } else {
            self.x.start = None;
            self.y.start = None;
        }
        self.card.clear();
        self.card.extend_from_slice(&scene.quads[start..]);
        self.height = target;
        let end = scene.quads.len();
        let mut shift = delta;
        if let Some(then) = self.arrived {
            let ms = now.saturating_duration_since(then).as_secs_f32() * 1000.0;
            if ms < t::ARRIVE as f32 {
                self.active = true;
                shift += 4.0 * scale * (1.0 - ease(ms / t::ARRIVE as f32));
                if ms < t::LEAVE as f32 {
                    scene.quads.extend_from_slice(&self.previous);
                    ui.effects.push((
                        end..scene.quads.len(),
                        1.0 - ease(ms / t::LEAVE as f32),
                        bar,
                    ));
                }
            } else {
                self.arrived = None;
                self.previous.clear();
            }
        }
        self.offset = shift.round();
        for quad in &mut scene.quads[start..end] {
            quad.y += self.offset;
        }
        ui.effects.push((start..end, 1.0, bar));
    }

    fn panels(&mut self, scene: &mut Scene, now: Instant, scale: f32) {
        let ui = &mut scene.ui;
        let opening = !ui.floats.is_empty();
        let amount = self.opacity.set(
            now,
            if opening { 1.0 } else { 0.0 },
            if opening { t::ARRIVE } else { t::GO },
        );
        if !opening {
            if amount > 0.0 && ui.card.is_none() {
                let first = scene.quads.len();
                scene.quads.extend_from_slice(&self.floats);
                ui.effects.push((first..scene.quads.len(), amount, 0.0));
            } else {
                self.floats.clear();
            }
            return;
        }
        self.floats.clear();
        for range in &ui.floats {
            let end = range.end;
            let panel = scene.quads[end - 1];
            let cx = panel.x + panel.width * 0.5;
            let cy = panel.y + panel.height * 0.5;
            let factor = 0.98 + 0.02 * amount;
            for q in &mut scene.quads[range.clone()] {
                q.x = (cx + (q.x - cx) * factor).round();
                q.y = (cy + (q.y - cy) * factor + 6.0 * scale * (1.0 - amount)).round();
                q.width = (q.width * factor).round();
                q.height = (q.height * factor).round();
                self.floats.push(*q);
            }
            ui.effects.push((range.clone(), amount, 0.0));
        }
    }
}

// Stretch the plain upper strip and slide the shadow with the sheet.
fn move_roof(roof: &mut [Quad], delta: f32) {
    if let Some((shadow, flat)) = roof.split_last_mut() {
        shadow.y += delta;
        if let Some(quad) = flat.first_mut() {
            quad.height = (quad.height + delta).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::float_cmp, reason = "endpoint values are exact")]
    fn reverses_in_place_then_stops() {
        let now = Instant::now();
        let mut slide = Slide::default();
        assert_eq!(slide.set(now, 200.0, t::ARRIVE), 0.0);
        let mid = now + Duration::from_millis(70);
        let before = slide.sample(mid);
        assert!(before > 100.0 && before < 200.0);
        assert_eq!(slide.set(mid, 0.0, t::ARRIVE), before);
        assert_eq!(
            slide.set(mid + Duration::from_millis(200), 0.0, t::ARRIVE),
            0.0
        );
        assert!(slide.start.is_none());
        assert_eq!(slide.set(mid, 40.0, 0), 40.0);
    }
}
