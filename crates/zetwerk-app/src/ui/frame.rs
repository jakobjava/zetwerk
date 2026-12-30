//! The exposed frame around one or two sheets. Only the thin strips outside
//! the sheets and the rounded corners need pixels. The compositor keeps them
//! until the window geometry changes, independently of document edits.

use super::tokens as t;
use crate::chrome::Image;
use crate::gpu::{Quad, TextureId};
use crate::viewer::Scene;
use std::sync::Arc;
use tiny_skia::{Pixmap, PremultipliedColorU8};
use typst::utils::hash128;

#[derive(Clone, Copy)]
pub struct Frame {
    pub size: (u32, u32),
    pub top: u32,
    pub lifted: bool,
    pub scale: f64,
    pub split: Option<u32>,
}

impl Frame {
    pub fn gap(self) -> u32 {
        if self.split.is_none() {
            return 0;
        }
        ((self.scale * t::SHEET_GAP).round() as u32)
            .min(self.size.0 / 6)
            .min(self.size.1 / 6)
    }

    /// Left edge and width of the seam. The outside margins have the same width.
    pub fn seam(self) -> (u32, u32) {
        let gap = self.gap();
        let mid = self.split.unwrap_or(0);
        (mid.saturating_sub(gap / 2), gap)
    }

    pub fn paint(self, scene: &mut Scene, has: &dyn Fn(TextureId) -> bool) {
        let (w, h) = self.size;
        let (seam, gap) = self.seam();
        let radius = (t::CORNER_PAGE * self.scale).ceil() as u32;
        let upper = (self.top + radius).min(h);
        // Above the reach of the shadow the lighting is constant across
        // each scanline. Stretch one column instead of caching a large mask.
        let flat = self
            .top
            .saturating_sub((90.0 * self.scale).ceil() as u32)
            .min(upper);
        let first = scene.quads.len();
        if flat > 0 {
            self.strip(scene, has, [0, 0, 1, flat]);
            if let Some(quad) = scene.quads.last_mut() {
                quad.width = w as f32;
            }
        }
        self.strip(scene, has, [0, flat, w, upper - flat]);
        scene.ui.roof = first..scene.quads.len();
        if self.split.is_some() {
            let lower = h.saturating_sub(radius + gap).max(upper);
            self.strip(scene, has, [0, lower, w, h - lower]);
            for x in [0, seam, w - gap] {
                self.strip(scene, has, [x, upper, gap, lower - upper]);
            }
        }
    }

    fn strip(self, scene: &mut Scene, has: &dyn Fn(TextureId) -> bool, rect: [u32; 4]) {
        let [x, y, w, h] = rect;
        if w == 0 || h == 0 {
            return;
        }
        let id = TextureId(hash128(&(
            "frame",
            self.size,
            self.scale.to_bits(),
            self.top,
            self.lifted,
            self.split,
            rect,
        )));
        if !has(id) {
            let Some(mut map) = Pixmap::new(w, h) else {
                return;
            };
            for (i, pixel) in map.pixels_mut().iter_mut().enumerate() {
                let col = i as u32 % w + x;
                let row = i as u32 / w + y;
                *pixel = self.pixel(f64::from(col) + 0.5, f64::from(row) + 0.5);
            }
            scene.images.push(Image {
                id,
                pixmap: Arc::new(map),
            });
        }
        scene.quads.push(Quad {
            texture: id,
            x: x as f32,
            y: y as f32 - self.top as f32,
            width: w as f32,
            height: h as f32,
        });
    }

    fn pixel(self, x: f64, y: f64) -> PremultipliedColorU8 {
        let (width, height) = (f64::from(self.size.0), f64::from(self.size.1));
        let (left, gap) = self.seam();
        let (left, gap) = (f64::from(left), f64::from(gap));
        let top = f64::from(self.top);
        let bottom = if self.split.is_some() {
            height - gap
        } else {
            height + t::CORNER_PAGE * self.scale
        };
        let mut light = 1.0;
        let mut coverage = 1.0_f64;
        let mut sheet = |start: f64, end: f64| {
            let radius = (t::CORNER_PAGE * self.scale)
                .min((end - start) * 0.5)
                .min((bottom - top) * 0.5)
                .max(0.0);
            let dx = (start - x).max(x - end) + radius;
            let dy = (top - y).max(y - bottom) + radius;
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
            coverage = coverage.min((d + 0.5).clamp(0.0, 1.0));
            if coverage > 0.0 {
                light *= shadow(d / self.scale, self.lifted);
            }
        };
        if self.split.is_some() {
            sheet(gap, left);
            sheet(left + gap, width - gap);
        } else {
            sheet(0.0, width);
        }
        let fade = (y / (self.scale * t::LIGHT_HEIGHT)).min(1.0);
        let mut colour = t::rgb(t::FRAME_TOP);
        for (c, end) in colour.iter_mut().zip(t::rgb(t::SIDE)) {
            let v = f64::from(*c) * (1.0 - fade) + f64::from(end) * fade;
            *c = (v * light * coverage).round() as u8;
        }
        PremultipliedColorU8::from_rgba(
            colour[0],
            colour[1],
            colour[2],
            (coverage * 255.0).round() as u8,
        )
        .unwrap_or(PremultipliedColorU8::TRANSPARENT)
    }
}

/// A Gaussian-blurred edge, approximating the normal CDF with a logistic
/// curve. CSS uses half the blur radius as the standard deviation.
fn shadow(distance: f64, lifted: bool) -> f64 {
    let mut light = 1.0;
    for (spread, blur, opacity) in if lifted {
        t::SHADOW_LIFTED
    } else {
        t::SHADOW_WINDOW
    } {
        let d = distance - spread;
        let amount = if blur == 0.0 {
            if d <= 0.0 { 1.0 } else { 0.0 }
        } else {
            1.0 / (1.0 + (3.4 * d / blur).exp())
        };
        light *= 1.0 - opacity * amount;
    }
    light
}

#[derive(Clone, Copy, Hash)]
pub enum Elevation {
    Card,
    Float,
}

impl Elevation {
    /// The compositor retains the mask across changes of content and position.
    pub fn paint(
        self,
        scene: &mut Scene,
        has: &dyn Fn(TextureId) -> bool,
        scale: f64,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        let (layers, radius) = match self {
            Self::Card => (t::SHADOW_CARD, t::CORNER_PANE),
            Self::Float => (t::SHADOW_FLOAT, t::CORNER_FLOAT),
        };
        let pad = ((layers[1].0 + layers[1].1 * 1.6) * scale).ceil() as u32;
        let (mask_width, mask_height) = (width as u32 + 2 * pad, height as u32 + 2 * pad);
        let id = TextureId(hash128(&(
            "shadow",
            self,
            mask_width,
            mask_height,
            scale.to_bits(),
        )));
        if !has(id) {
            let Some(mut map) = Pixmap::new(mask_width, mask_height) else {
                return;
            };
            let half = (width / scale / 2.0, height / scale / 2.0);
            let corner = radius.min(half.0).min(half.1);
            for (i, row) in map
                .pixels_mut()
                .chunks_exact_mut(mask_width as usize)
                .enumerate()
            {
                let vertical = (i as f64 + 0.5 - f64::from(pad)) / scale - half.1;
                let edge = if vertical.abs() < half.1 - corner {
                    pad as usize
                } else {
                    row.len()
                };
                for (j, pixel) in row.iter_mut().enumerate() {
                    if j >= edge && j + edge < mask_width as usize {
                        continue;
                    }
                    let horizontal = (j as f64 + 0.5 - f64::from(pad)) / scale - half.0;
                    let dx = horizontal.abs() - half.0 + corner;
                    let mut light = 1.0;
                    for (dy, blur, opacity) in layers {
                        let distance = dx
                            .max(0.0)
                            .hypot(((vertical - dy).abs() - half.1 + corner).max(0.0))
                            - corner;
                        light *= 1.0 - opacity / (1.0 + (3.4 * distance / blur).exp());
                    }
                    *pixel = PremultipliedColorU8::from_rgba(
                        0,
                        0,
                        0,
                        ((1.0 - light) * 255.0).round() as u8,
                    )
                    .unwrap_or(PremultipliedColorU8::TRANSPARENT);
                }
            }
            scene.images.push(Image {
                id,
                pixmap: Arc::new(map),
            });
        }
        scene.quads.push(Quad {
            texture: id,
            x: x as f32 - pad as f32,
            y: y as f32 - pad as f32,
            width: mask_width as f32,
            height: mask_height as f32,
        });
    }
}
