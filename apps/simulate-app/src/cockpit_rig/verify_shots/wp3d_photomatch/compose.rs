//! Side-by-side (`*_pair.png`), 50/50 overlay (`*_overlay.png`), edge/luminance diff
//! (`*_diff.png`), and clean model (`*_model.png`) compositor for WP-3D photo matching.

use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage, imageops};

use super::super::SHOT_SIZE;
use super::super::photomatch::PinholePose;
use super::Wp3dMatch;
use crate::error::AppSimError;

const SILHOUETTE_THRESHOLD: u8 = 6;
const CLOSE_RADIUS: usize = 3;
const MEASURED: Rgb<u8> = Rgb([40, 220, 60]);
const REPROJECTED: Rgb<u8> = Rgb([235, 40, 40]);
const OUTLINE: Rgb<u8> = Rgb([255, 210, 0]);

/// Render framing aligning a photo's focal length and aspect inside [`SHOT_SIZE`].
pub(super) struct Framing {
    pub(super) render_fov_y_rad: f64,
    scale: f64,
    origin_px: [u32; 2],
    size_px: [u32; 2],
}

impl Framing {
    pub(super) fn new(pose: &PinholePose, [w, h]: [f64; 2], [rw, rh]: [u32; 2]) -> Self {
        let (rw, rh) = (f64::from(rw), f64::from(rh));
        let scale = (rw / w).min(rh / h);
        let render_focal = pose.focal_px * scale;
        let size = [(w * scale).floor(), (h * scale).floor()];
        let px = |v: f64| v.max(0.0) as u32;
        Self {
            render_fov_y_rad: 2.0 * (0.5 * rh / render_focal).atan(),
            scale,
            origin_px: [px(0.5 * (rw - size[0])), px(0.5 * (rh - size[1]))],
            size_px: [px(size[0]), px(size[1])],
        }
    }
}

pub(super) fn out_path(dir: &Path, id: &str, kind: &str) -> PathBuf {
    dir.join(format!("{id}_{kind}.png"))
}

fn save_rgb(img: &RgbImage, path: &Path) -> Result<(), AppSimError> {
    img.save(path).map_err(|e| AppSimError::Screenshot {
        detail: format!("{}: {e}", path.display()),
    })
}

fn luma(px: Rgb<u8>) -> u8 {
    let y = 0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
    y.round().clamp(0.0, 255.0) as u8
}

/// Writes `<id>_model.png`, `<id>_pair.png`, `<id>_overlay.png`, and `<id>_diff.png`.
pub(super) fn write_comparisons(
    dir: &Path,
    m: &Wp3dMatch,
    framing: &Framing,
    photo: &RgbImage,
    shown: &[u8],
    hidden: Option<&[u8]>,
) -> Result<(), AppSimError> {
    let [w, h] = framing.size_px;
    let photo = imageops::resize(photo, w, h, imageops::FilterType::Triangle);
    let model = crop(shown, framing);
    let mask = if let Some(hbuf) = hidden {
        let empty = crop(hbuf, framing);
        let raw: Vec<bool> = model
            .pixels()
            .zip(empty.pixels())
            .map(|(a, b)| {
                a.0.iter()
                    .zip(b.0)
                    .any(|(x, y)| x.abs_diff(y) > SILHOUETTE_THRESHOLD)
            })
            .collect();
        morph(&morph(&raw, w, true), w, false)
    } else {
        vec![true; (w as usize) * (h as usize)]
    };
    let marks = landmark_marks(m, framing.scale);
    save_rgb(&model, &out_path(dir, &m.photo.id, "model"))?;

    let mut pair = RgbImage::new(w.saturating_mul(2), h);
    imageops::replace(&mut pair, &photo, 0, 0);
    imageops::replace(&mut pair, &model, i64::from(w), 0);
    for (measured, reprojected) in &marks {
        ring(&mut pair, *measured, MEASURED);
        cross(&mut pair, *reprojected, REPROJECTED);
        cross(
            &mut pair,
            [reprojected[0] + f64::from(w), reprojected[1]],
            REPROJECTED,
        );
    }
    save_rgb(&pair, &out_path(dir, &m.photo.id, "pair"))?;

    let mut overlay = photo.clone();
    for (i, (px, model_px)) in overlay.pixels_mut().zip(model.pixels()).enumerate() {
        if mask.get(i).copied().unwrap_or(false) {
            *px = blend(*px, *model_px, 0.50);
        }
    }
    if hidden.is_some() {
        outline(&mut overlay, &mask, w);
    }
    for (measured, reprojected) in &marks {
        ring(&mut overlay, *measured, MEASURED);
        cross(&mut overlay, *reprojected, REPROJECTED);
    }
    save_rgb(&overlay, &out_path(dir, &m.photo.id, "overlay"))?;

    let mut diff = RgbImage::new(w, h);
    for (i, ((d, p), r)) in diff
        .pixels_mut()
        .zip(photo.pixels())
        .zip(model.pixels())
        .enumerate()
    {
        let delta = luma(*p).abs_diff(luma(*r));
        *d = if mask.get(i).copied().unwrap_or(false) {
            Rgb([delta, delta, delta])
        } else {
            Rgb([luma(*p) / 6; 3])
        };
    }
    if hidden.is_some() {
        outline(&mut diff, &mask, w);
    }
    save_rgb(&diff, &out_path(dir, &m.photo.id, "diff"))
}

fn landmark_marks(m: &Wp3dMatch, scale: f64) -> Vec<([f64; 2], [f64; 2])> {
    m.used
        .iter()
        .filter_map(|(_, point, [u, v])| {
            let [pu, pv] = m.solved.pose.project(*point)?;
            Some(([u * scale, v * scale], [pu * scale, pv * scale]))
        })
        .collect()
}

fn crop(rgba: &[u8], framing: &Framing) -> RgbImage {
    let [x0, y0] = framing.origin_px;
    let [w, h] = framing.size_px;
    let stride = SHOT_SIZE[0] as usize;
    RgbImage::from_fn(w, h, |x, y| {
        let at = ((y + y0) as usize * stride + (x + x0) as usize) * 4;
        let px = |k: usize| rgba.get(at + k).copied().unwrap_or(0);
        Rgb([px(0), px(1), px(2)])
    })
}

fn morph(mask: &[bool], w: u32, grow: bool) -> Vec<bool> {
    let w = w as usize;
    let h = mask.len() / w.max(1);
    let get = |x: usize, y: usize| mask.get(y * w + x).copied().unwrap_or(false);
    (0..mask.len())
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let xs = x.saturating_sub(CLOSE_RADIUS)..=(x + CLOSE_RADIUS).min(w.saturating_sub(1));
            let ys = y.saturating_sub(CLOSE_RADIUS)..=(y + CLOSE_RADIUS).min(h.saturating_sub(1));
            let mut win = ys.flat_map(|yy| xs.clone().map(move |xx| (xx, yy)));
            if grow {
                win.any(|(xx, yy)| get(xx, yy))
            } else {
                win.all(|(xx, yy)| get(xx, yy))
            }
        })
        .collect()
}

fn blend(a: Rgb<u8>, b: Rgb<u8>, t: f64) -> Rgb<u8> {
    let mix = |x: u8, y: u8| (f64::from(x) * (1.0 - t) + f64::from(y) * t).round() as u8;
    Rgb([mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])])
}

fn outline(img: &mut RgbImage, mask: &[bool], w: u32) {
    let w = w as usize;
    let at = |i: Option<usize>| i.and_then(|i| mask.get(i).copied()).unwrap_or(false);
    for i in 0..mask.len() {
        let inside = at(Some(i));
        let edge = inside
            && !(at(i.checked_sub(1))
                && at(i.checked_add(1))
                && at(i.checked_sub(w))
                && at(i.checked_add(w)));
        if edge {
            img.put_pixel((i % w) as u32, (i / w) as u32, OUTLINE);
        }
    }
}

fn plot(img: &mut RgbImage, x: f64, y: f64, c: Rgb<u8>) {
    if x >= 0.0 && y >= 0.0 && x < f64::from(img.width()) && y < f64::from(img.height()) {
        img.put_pixel(x as u32, y as u32, c);
    }
}

fn ring(img: &mut RgbImage, [x, y]: [f64; 2], c: Rgb<u8>) {
    for k in 0..48 {
        let a = f64::from(k) * std::f64::consts::TAU / 48.0;
        for r in [6.0, 7.0] {
            plot(img, x + r * a.cos(), y + r * a.sin(), c);
        }
    }
}

fn cross(img: &mut RgbImage, [x, y]: [f64; 2], c: Rgb<u8>) {
    for d in -5..=5_i32 {
        let d = f64::from(d);
        plot(img, x + d, y, c);
        plot(img, x, y + d, c);
    }
}
