// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Pure-CPU region-of-interest (ROI) translation tracking for mask keyframes.
//!
//! Reuses the pyramidal Lucas-Kanade optical flow and Shi-Tomasi corner
//! detector from [`crate::stabilize::track`] over points strictly bounded to
//! the target rectangle. All external coordinates live in `media-source` pixel
//! space (origin top-left, y down); `stabilize-space` never crosses this
//! module's boundary.

use concat_core::frame::Frame;

use crate::stabilize::track::{Gray, Pyramid};

/// A pixel rectangle in `media-source` space (origin top-left, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionRect {
    /// Left edge in pixels.
    pub x0: f64,
    /// Top edge in pixels.
    pub y0: f64,
    /// Right edge in pixels (`> x0`).
    pub x1: f64,
    /// Bottom edge in pixels (`> y0`).
    pub y1: f64,
}

impl RegionRect {
    /// Width in pixels.
    pub fn width(self) -> f64 {
        self.x1 - self.x0
    }

    /// Height in pixels.
    pub fn height(self) -> f64 {
        self.y1 - self.y0
    }

    /// Area in square pixels (0 for degenerate boxes).
    pub fn area(self) -> f64 {
        (self.x1 - self.x0).max(0.0) * (self.y1 - self.y0).max(0.0)
    }

    /// Translates the rectangle by `(dx, dy)` while preserving width and height.
    pub fn translated(self, dx: f64, dy: f64) -> RegionRect {
        RegionRect {
            x0: self.x0 + dx,
            y0: self.y0 + dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }

    /// Fraction of `target`'s area covered by `self`, in `0.0..=1.0`.
    pub fn coverage_of(self, target: RegionRect) -> f64 {
        let target_area = target.area();
        if target_area <= 0.0 {
            return 0.0;
        }
        let ix0 = self.x0.max(target.x0);
        let iy0 = self.y0.max(target.y0);
        let ix1 = self.x1.min(target.x1);
        let iy1 = self.y1.min(target.y1);
        let inter = (ix1 - ix0).max(0.0) * (iy1 - iy0).max(0.0);
        inter / target_area
    }

    /// Whether the rectangle is finite and has positive width and height.
    pub fn is_valid(self) -> bool {
        self.x0.is_finite()
            && self.y0.is_finite()
            && self.x1.is_finite()
            && self.y1.is_finite()
            && self.x0 < self.x1
            && self.y0 < self.y1
    }
}

/// One tracked position at a `sourceTime` instant in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackSample {
    /// Sample instant in `sourceTime` seconds.
    pub source_time: f64,
    /// Tracked rectangle in `media-source` pixels.
    pub rect: RegionRect,
}

/// Explicit tracking loss record when the target can no longer be followed.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackLoss {
    /// `sourceTime` seconds at which tracking was lost.
    pub at_source_time: f64,
    /// Human-readable reason explaining why tracking stopped.
    pub reason: String,
}

/// Outcome of feeding one frame into [`RegionTracker`].
#[derive(Clone, Debug, PartialEq)]
pub enum StepOutcome {
    /// Target was tracked to `sample`.
    Tracked(TrackSample),
    /// Tracking was lost at this frame; no further frames will be tracked.
    Lost(TrackLoss),
}

/// Tuning parameters for [`RegionTracker`].
#[derive(Clone, Copy, Debug)]
pub struct TrackConfig {
    /// Grid cell size (px) when seeding corners.
    pub corner_cell: usize,
    /// Maximum corners per grid cell.
    pub corners_per_cell: usize,
    /// Minimum spacing (px) between corners.
    pub corner_spacing: f32,
    /// Minimum active corners required inside the ROI to attempt a step.
    pub min_corners: usize,
    /// Target number of corners to maintain inside the ROI.
    pub target_corners: usize,
    /// Maximum forward-backward round-trip error in pixels.
    pub round_trip_px: f32,
    /// Maximum residual from median translation (px) to count as an inlier.
    pub inlier_tol_px: f32,
    /// Minimum number of agreeing inliers required to accept a step.
    pub min_inliers: usize,
    /// Minimum fraction of attempted ROI points that must agree as inliers.
    pub min_inlier_ratio: f32,
    /// Maximum mean absolute luma difference (0..255) over inlier 5x5 patches.
    pub max_patch_mad: f32,
}

impl Default for TrackConfig {
    fn default() -> Self {
        Self {
            corner_cell: 16,
            corners_per_cell: 4,
            corner_spacing: 6.0,
            min_corners: 5,
            target_corners: 32,
            round_trip_px: 1.0,
            inlier_tol_px: 1.5,
            min_inliers: 4,
            min_inlier_ratio: 0.35,
            max_patch_mad: 28.0,
        }
    }
}

/// Pure-CPU ROI translation tracker built on [`Pyramid::of`], [`Pyramid::flow`],
/// and [`Pyramid::corners`].
pub struct RegionTracker {
    config: TrackConfig,
    seed: RegionRect,
    current: RegionRect,
    prev: Option<Pyramid>,
    points: Vec<(f32, f32)>,
    samples: Vec<TrackSample>,
    loss: Option<TrackLoss>,
}

impl RegionTracker {
    /// Creates a new tracker initialized with `seed` in `media-source` pixels.
    pub fn new(seed: RegionRect, config: TrackConfig) -> Result<Self, String> {
        if !seed.is_valid() {
            return Err(
                "seed rectangle must have finite coordinates with x0 < x1 and y0 < y1".to_owned(),
            );
        }
        Ok(Self {
            config,
            seed,
            current: seed,
            prev: None,
            points: Vec::new(),
            samples: Vec::new(),
            loss: None,
        })
    }

    /// Advances the tracker with a decoded RGBA [`Frame`] at `source_time` seconds.
    pub fn push_frame(&mut self, source_time: f64, frame: &Frame) -> StepOutcome {
        self.push_gray(source_time, Gray::of_frame(frame))
    }

    /// Advances the tracker with a luma [`Gray`] picture at `source_time` seconds.
    pub fn push_gray(&mut self, source_time: f64, gray: Gray) -> StepOutcome {
        if let Some(loss) = &self.loss {
            return StepOutcome::Lost(loss.clone());
        }
        let (w, h) = (gray.width as f64, gray.height as f64);
        let pyramid = Pyramid::of(gray);

        // First frame: validate overlap and seed ROI corners.
        if self.prev.is_none() {
            if !overlaps_frame(self.current, w, h) {
                return self.fail(
                    source_time,
                    "seed rectangle does not overlap the source frame",
                );
            }
            let seeded = roi_corners(
                &pyramid,
                self.current,
                &self.config,
                &[],
                self.config.target_corners,
            );
            if seeded.len() < self.config.min_corners {
                return self.fail(
                    source_time,
                    format!(
                        "insufficient trackable texture inside seed ROI ({} corners, need at least {})",
                        seeded.len(),
                        self.config.min_corners
                    ),
                );
            }
            let sample = TrackSample {
                source_time,
                rect: self.current,
            };
            self.points = seeded;
            self.prev = Some(pyramid);
            self.samples.push(sample);
            return StepOutcome::Tracked(sample);
        }

        let prev = self.prev.as_ref().expect("prev pyramid present");
        let attempted = self.points.len();
        if attempted < self.config.min_corners {
            return self.fail(
                source_time,
                format!(
                    "too few active ROI corners to continue tracking ({attempted} < {})",
                    self.config.min_corners
                ),
            );
        }

        // Forward-backward LK optical flow on every active ROI point.
        let mut pairs: Vec<((f32, f32), (f32, f32), f32, f32)> = Vec::with_capacity(attempted);
        for &p in &self.points {
            let Some(q) = prev.flow(&pyramid, p) else {
                continue;
            };
            let Some(back) = pyramid.flow(prev, q) else {
                continue;
            };
            let rt = (back.0 - p.0).hypot(back.1 - p.1);
            if rt <= self.config.round_trip_px {
                pairs.push((p, q, q.0 - p.0, q.1 - p.1));
            }
        }

        if pairs.len() < self.config.min_inliers {
            return self.fail(
                source_time,
                format!(
                    "optical flow lost target ({} forward-backward matches, need at least {})",
                    pairs.len(),
                    self.config.min_inliers
                ),
            );
        }

        // Robust median translation estimate.
        let med_dx = median(pairs.iter().map(|p| p.2));
        let med_dy = median(pairs.iter().map(|p| p.3));

        // Filter inliers agreeing with the median translation and check patch appearance.
        let mut inliers: Vec<((f32, f32), (f32, f32), f32, f32)> = Vec::new();
        let mut mad_sum = 0.0f32;
        for &(p, q, dx, dy) in &pairs {
            if (dx - med_dx).hypot(dy - med_dy) <= self.config.inlier_tol_px {
                mad_sum += patch_mad(prev.base(), pyramid.base(), p, q);
                inliers.push((p, q, dx, dy));
            }
        }

        let ratio = inliers.len() as f32 / attempted as f32;
        if inliers.len() < self.config.min_inliers || ratio < self.config.min_inlier_ratio {
            return self.fail(
                source_time,
                format!(
                    "tracking lost due to occlusion or inconsistent motion ({} inliers / {} points)",
                    inliers.len(),
                    attempted
                ),
            );
        }

        let mean_mad = mad_sum / inliers.len() as f32;
        if mean_mad > self.config.max_patch_mad {
            return self.fail(
                source_time,
                format!(
                    "tracking lost due to appearance change or occlusion (patch MAD {mean_mad:.1} > {:.1})",
                    self.config.max_patch_mad
                ),
            );
        }

        // Refine sub-pixel translation from agreeing inliers.
        let sum_dx: f64 = inliers.iter().map(|p| f64::from(p.2)).sum();
        let sum_dy: f64 = inliers.iter().map(|p| f64::from(p.3)).sum();
        let dx = sum_dx / inliers.len() as f64;
        let dy = sum_dy / inliers.len() as f64;

        let next_rect = self.current.translated(dx, dy);
        // Preserve exact seed dimensions against floating-point drift.
        let next_rect = RegionRect {
            x0: next_rect.x0,
            y0: next_rect.y0,
            x1: next_rect.x0 + self.seed.width(),
            y1: next_rect.y0 + self.seed.height(),
        };

        if !overlaps_frame(next_rect, w, h) {
            return self.fail(source_time, "tracked target left the source frame bounds");
        }

        // Keep surviving inlier points still inside the updated ROI and top up with hysteresis.
        let mut next_points: Vec<(f32, f32)> = inliers
            .into_iter()
            .map(|(_, q, _, _)| q)
            .filter(|&(x, y)| point_in_rect(x, y, next_rect))
            .collect();
        let refill_floor = (self.config.target_corners / 2).max(self.config.min_corners * 2);
        if next_points.len() < refill_floor {
            let max_new = self.config.target_corners.saturating_sub(next_points.len());
            let fresh = roi_corners(&pyramid, next_rect, &self.config, &next_points, max_new);
            next_points.extend(fresh);
        }

        self.current = next_rect;
        self.points = next_points;
        self.prev = Some(pyramid);
        let sample = TrackSample {
            source_time,
            rect: next_rect,
        };
        self.samples.push(sample);
        StepOutcome::Tracked(sample)
    }

    /// All tracked samples recorded prior to completion or loss.
    pub fn samples(&self) -> &[TrackSample] {
        &self.samples
    }

    /// Explicit loss record if tracking failed on any frame.
    pub fn loss(&self) -> Option<&TrackLoss> {
        self.loss.as_ref()
    }

    fn fail(&mut self, at_source_time: f64, reason: impl Into<String>) -> StepOutcome {
        let loss = TrackLoss {
            at_source_time,
            reason: reason.into(),
        };
        self.loss = Some(loss.clone());
        StepOutcome::Lost(loss)
    }
}

/// Default simplification deviation tolerance in `media-source` pixels for a
/// rectangle of `seed`'s dimensions: 1% of the shorter side, clamped to
/// `[0.5, 4.0]` px, so linear interpolation preserves >= 98% spatial coverage
/// without enlarging the mask.
pub fn default_tolerance_px(seed: RegionRect) -> f64 {
    let short = seed.width().min(seed.height());
    (short * 0.01).clamp(0.5, 4.0)
}

/// Simplifies an ordered translation trajectory using temporal
/// Ramer-Douglas-Peucker in `media-source` pixel space.
///
/// Always retains the first and last sample and preserves exact seed
/// dimensions without enlarging any box.
pub fn simplify_trajectory(samples: &[TrackSample], tolerance_px: f64) -> Vec<TrackSample> {
    if samples.len() <= 2 {
        return samples.to_vec();
    }
    let tol = if tolerance_px.is_finite() && tolerance_px >= 0.0 {
        tolerance_px
    } else {
        0.0
    };
    let mut keep = vec![false; samples.len()];
    keep[0] = true;
    keep[samples.len() - 1] = true;
    rdp_mark(samples, 0, samples.len() - 1, tol, &mut keep);
    samples
        .iter()
        .zip(keep)
        .filter_map(|(s, k)| k.then_some(*s))
        .collect()
}

fn rdp_mark(
    samples: &[TrackSample],
    start: usize,
    end: usize,
    tolerance_px: f64,
    keep: &mut [bool],
) {
    if end <= start + 1 {
        return;
    }
    let a = samples[start];
    let b = samples[end];
    let dt = b.source_time - a.source_time;
    let mut best_idx = None;
    let mut best_err = 0.0f64;

    for (i, sample) in samples.iter().enumerate().take(end).skip(start + 1) {
        let u = if dt.abs() > 1e-12 {
            ((sample.source_time - a.source_time) / dt).clamp(0.0, 1.0)
        } else {
            (i - start) as f64 / (end - start) as f64
        };
        let pred_x = a.rect.x0 + u * (b.rect.x0 - a.rect.x0);
        let pred_y = a.rect.y0 + u * (b.rect.y0 - a.rect.y0);
        let err = (sample.rect.x0 - pred_x).hypot(sample.rect.y0 - pred_y);
        if err > best_err {
            best_err = err;
            best_idx = Some(i);
        }
    }

    if let Some(idx) = best_idx
        && best_err > tolerance_px
    {
        keep[idx] = true;
        rdp_mark(samples, start, idx, tolerance_px, keep);
        rdp_mark(samples, idx, end, tolerance_px, keep);
    }
}

/// Linearly interpolates a simplified trajectory at `source_time` seconds.
pub fn interpolate_rect(keyframes: &[TrackSample], source_time: f64) -> Option<RegionRect> {
    let first = keyframes.first()?;
    if keyframes.len() == 1 || source_time <= first.source_time {
        return Some(first.rect);
    }
    let last = keyframes.last()?;
    if source_time >= last.source_time {
        return Some(last.rect);
    }
    let pos = keyframes.partition_point(|k| k.source_time < source_time);
    let b = keyframes[pos];
    let a = keyframes[pos.saturating_sub(1)];
    let dt = b.source_time - a.source_time;
    let u = if dt.abs() > 1e-12 {
        ((source_time - a.source_time) / dt).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let x0 = a.rect.x0 + u * (b.rect.x0 - a.rect.x0);
    let y0 = a.rect.y0 + u * (b.rect.y0 - a.rect.y0);
    Some(RegionRect {
        x0,
        y0,
        x1: x0 + a.rect.width(),
        y1: y0 + a.rect.height(),
    })
}

fn overlaps_frame(rect: RegionRect, w: f64, h: f64) -> bool {
    let cx = 0.5 * (rect.x0 + rect.x1);
    let cy = 0.5 * (rect.y0 + rect.y1);
    cx >= 0.0 && cy >= 0.0 && cx <= w && cy <= h
}

fn point_in_rect(x: f32, y: f32, rect: RegionRect) -> bool {
    let (x, y) = (f64::from(x), f64::from(y));
    x >= rect.x0 && x <= rect.x1 && y >= rect.y0 && y <= rect.y1
}

/// Safe border margin matching `stabilize::track::RADIUS + 3` (`7 + 3 = 10`).
const CORNER_MARGIN: usize = 10;

/// Detects Shi-Tomasi corners strictly inside `rect`'s bounded pixel window
/// on `pyramid.base()`, skipping the rest of the frame, and selects up to
/// `max_new` points via round-robin passes across ROI grid cells so large ROIs
/// are sampled uniformly top-to-bottom.
fn roi_corners(
    pyramid: &Pyramid,
    rect: RegionRect,
    config: &TrackConfig,
    taken: &[(f32, f32)],
    max_new: usize,
) -> Vec<(f32, f32)> {
    if max_new == 0 {
        return Vec::new();
    }
    let base = pyramid.base();
    let (w, h) = (base.width, base.height);
    if w <= 2 * CORNER_MARGIN + 2 || h <= 2 * CORNER_MARGIN + 2 {
        return Vec::new();
    }
    let rx0 = (rect.x0.floor() as isize).max(CORNER_MARGIN as isize) as usize;
    let ry0 = (rect.y0.floor() as isize).max(CORNER_MARGIN as isize) as usize;
    let rx1 = (rect.x1.ceil() as isize)
        .min(w as isize - CORNER_MARGIN as isize)
        .max(0) as usize;
    let ry1 = (rect.y1.ceil() as isize)
        .min(h as isize - CORNER_MARGIN as isize)
        .max(0) as usize;
    if rx0 >= rx1 || ry0 >= ry1 {
        return Vec::new();
    }

    // Subwindow padded by 4 px so Scharr (±1), 5x5 box sum (±2), and 8-neighbor
    // local-maxima checks stay cleanly inside `[0, w) x [0, h)` without clamping.
    let pad = 4usize;
    let ox0 = rx0 - pad;
    let oy0 = ry0 - pad;
    let sw = (rx1 + pad) - ox0;
    let sh = (ry1 + pad) - oy0;

    let mut prod_xx = vec![0.0f32; sw * sh];
    let mut prod_xy = vec![0.0f32; sw * sh];
    let mut prod_yy = vec![0.0f32; sw * sh];

    let sample_at = |x: usize, y: usize| base.data[y * w + x];
    for sy in 1..sh - 1 {
        let y = oy0 + sy;
        for sx in 1..sw - 1 {
            let x = ox0 + sx;
            let gx = (3.0 * (sample_at(x + 1, y - 1) - sample_at(x - 1, y - 1))
                + 10.0 * (sample_at(x + 1, y) - sample_at(x - 1, y))
                + 3.0 * (sample_at(x + 1, y + 1) - sample_at(x - 1, y + 1)))
                / 32.0;
            let gy = (3.0 * (sample_at(x - 1, y + 1) - sample_at(x - 1, y - 1))
                + 10.0 * (sample_at(x, y + 1) - sample_at(x, y - 1))
                + 3.0 * (sample_at(x + 1, y + 1) - sample_at(x + 1, y - 1)))
                / 32.0;
            let idx = sy * sw + sx;
            prod_xx[idx] = gx * gx;
            prod_xy[idx] = gx * gy;
            prod_yy[idx] = gy * gy;
        }
    }

    let box_xx = roi_box5(&prod_xx, sw, sh);
    let box_xy = roi_box5(&prod_xy, sw, sh);
    let box_yy = roi_box5(&prod_yy, sw, sh);

    let mut score = vec![0.0f32; sw * sh];
    let mut strongest = 0.0f32;
    for sy in 3..sh - 3 {
        for sx in 3..sw - 3 {
            let idx = sy * sw + sx;
            let (a, b, c) = (box_xx[idx], box_xy[idx], box_yy[idx]);
            let lambda = 0.5 * (a + c - ((a - c) * (a - c) + 4.0 * b * b).sqrt());
            score[idx] = lambda;
            if sy >= pad && sy < sh - pad && sx >= pad && sx < sw - pad {
                strongest = strongest.max(lambda);
            }
        }
    }

    let floor = (strongest * 0.01).max(25.0);
    let roi_w = rx1 - rx0;
    let roi_h = ry1 - ry0;
    let target_cells = (max_new + taken.len()).max(1);
    let cell = (((roi_w * roi_h) as f64 / target_cells as f64).sqrt().ceil() as usize)
        .max(config.corner_cell.max(1));
    let columns = roi_w.div_ceil(cell).max(1);
    let rows = roi_h.div_ceil(cell).max(1);
    let per_cell = config
        .corners_per_cell
        .max(max_new.div_ceil(columns * rows));
    let mut cells: Vec<Vec<(f32, f32, f32)>> = vec![Vec::new(); columns * rows];

    for y in ry0..ry1 {
        let sy = y - oy0;
        for x in rx0..rx1 {
            let sx = x - ox0;
            let at = sy * sw + sx;
            let s = score[at];
            if s < floor {
                continue;
            }
            let peak = [
                at - sw - 1,
                at - sw,
                at - sw + 1,
                at - 1,
                at + 1,
                at + sw - 1,
                at + sw,
                at + sw + 1,
            ]
            .iter()
            .all(|&n| score[n] <= s);
            if peak && point_in_rect(x as f32, y as f32, rect) {
                let cx = (x - rx0) / cell;
                let cy = (y - ry0) / cell;
                cells[cy * columns + cx].push((s, x as f32, y as f32));
            }
        }
    }

    let spacing_sq = config.corner_spacing * config.corner_spacing;
    let near = |p: (f32, f32), list: &[(f32, f32)]| {
        list.iter()
            .any(|q| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) < spacing_sq)
    };
    let mut room = vec![per_cell; columns * rows];
    for &(tx, ty) in taken {
        if (tx as usize) >= rx0
            && (tx as usize) < rx1
            && (ty as usize) >= ry0
            && (ty as usize) < ry1
        {
            let cx = (tx as usize - rx0) / cell;
            let cy = (ty as usize - ry0) / cell;
            let cell_idx = cy * columns + cx;
            room[cell_idx] = room[cell_idx].saturating_sub(1);
        }
    }
    for candidates in &mut cells {
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    }

    let interleave = |n: usize| -> Vec<usize> {
        let mut order = Vec::with_capacity(n);
        let (mut lo, mut hi) = (0usize, n.saturating_sub(1));
        while lo < hi {
            order.push(lo);
            order.push(hi);
            lo += 1;
            hi -= 1;
        }
        if n > 0 && lo == hi {
            order.push(lo);
        }
        order
    };
    let row_order = interleave(rows);
    let col_order = interleave(columns);

    let mut next_idx = vec![0usize; cells.len()];
    let mut chosen = Vec::with_capacity(max_new);
    loop {
        let mut added_in_pass = false;
        for &r in &row_order {
            for &c in &col_order {
                if chosen.len() >= max_new {
                    return chosen;
                }
                let cell_idx = r * columns + c;
                if room[cell_idx] == 0 {
                    continue;
                }
                let candidates = &cells[cell_idx];
                while next_idx[cell_idx] < candidates.len() {
                    let (_, px, py) = candidates[next_idx[cell_idx]];
                    next_idx[cell_idx] += 1;
                    let p = (px, py);
                    if near(p, taken) || near(p, &chosen) {
                        continue;
                    }
                    chosen.push(p);
                    room[cell_idx] -= 1;
                    added_in_pass = true;
                    break;
                }
            }
        }
        if !added_in_pass {
            break;
        }
    }
    chosen
}

fn roi_box5(values: &[f32], sw: usize, sh: usize) -> Vec<f32> {
    let mut across = vec![0.0f32; sw * sh];
    for sy in 1..sh - 1 {
        let row = &values[sy * sw..(sy + 1) * sw];
        for sx in 3..sw - 3 {
            across[sy * sw + sx] = row[sx - 2] + row[sx - 1] + row[sx] + row[sx + 1] + row[sx + 2];
        }
    }
    let mut out = vec![0.0f32; sw * sh];
    for sy in 3..sh - 3 {
        for sx in 3..sw - 3 {
            out[sy * sw + sx] = across[(sy - 2) * sw + sx]
                + across[(sy - 1) * sw + sx]
                + across[sy * sw + sx]
                + across[(sy + 1) * sw + sx]
                + across[(sy + 2) * sw + sx];
        }
    }
    out
}

fn median(values: impl Iterator<Item = f32>) -> f32 {
    let mut v: Vec<f32> = values.collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        v[mid]
    } else {
        0.5 * (v[mid - 1] + v[mid])
    }
}

fn patch_mad(prev: &Gray, next: &Gray, p: (f32, f32), q: (f32, f32)) -> f32 {
    let mut sum = 0.0f32;
    let mut count = 0.0f32;
    for dy in -2..=2 {
        for dx in -2..=2 {
            let a = prev.sample(p.0 + dx as f32, p.1 + dy as f32);
            let b = next.sample(q.0 + dx as f32, q.1 + dy as f32);
            sum += (a - b).abs();
            count += 1.0;
        }
    }
    sum / count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a textured synthetic window at `(wx, wy)` with size `(ww, wh)`
    /// onto a static structured background.
    fn render_scene(
        width: usize,
        height: usize,
        wx: f64,
        wy: f64,
        ww: f64,
        wh: f64,
        occlude_flat: bool,
    ) -> Gray {
        let mut data = vec![40.0f32; width * height];
        // Subtle static background grid.
        for y in 0..height {
            for x in 0..width {
                let bg =
                    36.0 + if x % 32 == 0 || y % 32 == 0 {
                        18.0
                    } else {
                        0.0
                    } + ((x / 16 + y / 16) % 2) as f32 * 8.0;
                data[y * width + x] = bg;
            }
        }
        // Textured moving window (checkerboard + UI-like title bar & buttons).
        let x0 = wx.round() as isize;
        let y0 = wy.round() as isize;
        let x1 = (wx + ww).round() as isize;
        let y1 = (wy + wh).round() as isize;
        for y in y0.max(0)..y1.min(height as isize) {
            for x in x0.max(0)..x1.min(width as isize) {
                let lx = (x - x0) as usize;
                let ly = (y - y0) as usize;
                let val = if occlude_flat {
                    128.0
                } else if ly < 16 {
                    // Title bar with high-contrast dots.
                    if lx % 14 < 6 && ly % 8 < 4 {
                        230.0
                    } else {
                        65.0
                    }
                } else {
                    // Distinct textured grid inside the window.
                    let cell = ((lx / 12) + (ly / 12)) % 2;
                    let stripe = if lx % 12 < 3 || ly % 12 < 3 {
                        40.0
                    } else {
                        0.0
                    };
                    let wave = (((lx as f32) * 0.35).sin() * ((ly as f32) * 0.35).cos()) * 45.0;
                    (if cell == 0 { 170.0 } else { 95.0 } + stripe + wave).clamp(0.0, 255.0)
                };
                data[y as usize * width + x as usize] = val;
            }
        }
        Gray {
            width,
            height,
            data,
        }
    }

    #[test]
    // spectra-scenario: mask-tracking / Translating window tracked across frames
    fn tracks_translating_window_with_high_per_frame_coverage() {
        let (w, h) = (640, 360);
        let (ww, wh) = (160.0, 100.0);
        let seed = RegionRect {
            x0: 80.0,
            y0: 60.0,
            x1: 80.0 + ww,
            y1: 60.0 + wh,
        };
        let mut tracker = RegionTracker::new(seed, TrackConfig::default()).expect("valid seed");

        for i in 0..30 {
            let t = i as f64 / 30.0;
            let tx = 80.0 + i as f64 * 6.0;
            let ty = 60.0 + i as f64 * 3.0;
            let frame = render_scene(w, h, tx, ty, ww, wh, false);
            let outcome = tracker.push_gray(t, frame);
            let StepOutcome::Tracked(sample) = outcome else {
                panic!("unexpected tracking loss at frame {i}: {outcome:?}");
            };
            let truth = RegionRect {
                x0: tx,
                y0: ty,
                x1: tx + ww,
                y1: ty + wh,
            };
            let cov = sample.rect.coverage_of(truth);
            assert!(
                cov >= 0.98,
                "frame {i} coverage {cov:.4} < 0.98 (got {:?}, truth {:?})",
                sample.rect,
                truth
            );
            assert!((sample.rect.width() - ww).abs() < 1e-9);
            assert!((sample.rect.height() - wh).abs() < 1e-9);
        }
        assert!(tracker.loss().is_none());
        assert_eq!(tracker.samples().len(), 30);
    }

    #[test]
    // spectra-scenario: mask-tracking / Occluded or untextured region reports explicit loss
    fn reports_explicit_loss_on_flat_occlusion() {
        let (w, h) = (640, 360);
        let (ww, wh) = (160.0, 100.0);
        let seed = RegionRect {
            x0: 100.0,
            y0: 80.0,
            x1: 100.0 + ww,
            y1: 80.0 + wh,
        };
        let mut tracker = RegionTracker::new(seed, TrackConfig::default()).expect("valid seed");

        for i in 0..10 {
            let t = i as f64 / 30.0;
            let tx = 100.0 + i as f64 * 4.0;
            let occlude = i >= 5;
            let frame = render_scene(w, h, tx, 80.0, ww, wh, occlude);
            let outcome = tracker.push_gray(t, frame);
            if i < 5 {
                assert!(matches!(outcome, StepOutcome::Tracked(_)));
            } else {
                assert!(matches!(outcome, StepOutcome::Lost(_)));
            }
        }
        let loss = tracker.loss().expect("expected explicit tracking loss");
        assert!(loss.at_source_time <= 5.0 / 30.0 + 1e-9);
        assert!(!loss.reason.is_empty());
        assert_eq!(tracker.samples().len(), 5);
    }

    #[test]
    // spectra-scenario: mask-tracking / Occluded or untextured region reports explicit loss
    fn refuses_untextured_seed_roi() {
        let flat = Gray::filled(320, 240, 100.0);
        let seed = RegionRect {
            x0: 40.0,
            y0: 40.0,
            x1: 160.0,
            y1: 120.0,
        };
        let mut tracker = RegionTracker::new(seed, TrackConfig::default()).expect("valid seed");
        let outcome = tracker.push_gray(0.0, flat);
        assert!(matches!(outcome, StepOutcome::Lost(_)));
        assert!(tracker.samples().is_empty());
    }

    #[test]
    // spectra-scenario: mask-tracking / Linear drag simplifies to endpoints
    fn linear_drag_simplifies_to_endpoints_with_per_frame_coverage_and_no_oversizing() {
        let (w, h) = (640, 360);
        let (ww, wh) = (160.0, 100.0);
        let seed = RegionRect {
            x0: 60.0,
            y0: 50.0,
            x1: 60.0 + ww,
            y1: 50.0 + wh,
        };
        let mut tracker = RegionTracker::new(seed, TrackConfig::default()).expect("valid seed");
        let mut truths = Vec::new();
        for i in 0..60 {
            let t = i as f64 / 30.0;
            let tx = 60.0 + i as f64 * 4.0;
            let ty = 50.0 + i as f64 * 2.0;
            truths.push((
                t,
                RegionRect {
                    x0: tx,
                    y0: ty,
                    x1: tx + ww,
                    y1: ty + wh,
                },
            ));
            let frame = render_scene(w, h, tx, ty, ww, wh, false);
            assert!(matches!(
                tracker.push_gray(t, frame),
                StepOutcome::Tracked(_)
            ));
        }
        let tol = default_tolerance_px(seed);
        let keys = simplify_trajectory(tracker.samples(), tol);
        assert_eq!(
            keys.len(),
            2,
            "constant velocity drag should simplify to 2 endpoints, got {}",
            keys.len()
        );
        for (t, truth) in truths {
            let interp = interpolate_rect(&keys, t).expect("interpolated rect");
            let cov = interp.coverage_of(truth);
            assert!(cov >= 0.98, "t={t:.3} coverage {cov:.4} < 0.98");
            assert!(
                (interp.width() - ww).abs() < 1e-9,
                "width must not be oversized"
            );
            assert!(
                (interp.height() - wh).abs() < 1e-9,
                "height must not be oversized"
            );
        }
    }

    #[test]
    // spectra-scenario: mask-tracking / Linear drag simplifies to endpoints
    // spectra-scenario: mask-tracking / Linear drag simplifies to endpoints / Piecewise-linear drag simplification
    fn piecewise_linear_turn_simplifies_with_bounded_keys_and_98_percent_every_frame() {
        let (w, h) = (1280, 720);
        let (ww, wh) = (200.0, 120.0);
        let seed = RegionRect {
            x0: 100.0,
            y0: 100.0,
            x1: 100.0 + ww,
            y1: 100.0 + wh,
        };
        let mut tracker = RegionTracker::new(seed, TrackConfig::default()).expect("valid seed");
        let mut truths = Vec::new();
        for i in 0..=59 {
            let t = i as f64 / 30.0;
            let (tx, ty) = if i <= 29 {
                (100.0 + (i as f64 / 29.0) * 300.0, 100.0)
            } else {
                (400.0, 100.0 + ((i - 29) as f64 / 30.0) * 200.0)
            };
            truths.push((
                t,
                RegionRect {
                    x0: tx,
                    y0: ty,
                    x1: tx + ww,
                    y1: ty + wh,
                },
            ));
            let frame = render_scene(w, h, tx, ty, ww, wh, false);
            assert!(matches!(
                tracker.push_gray(t, frame),
                StepOutcome::Tracked(_)
            ));
        }
        let tol = default_tolerance_px(seed);
        let keys = simplify_trajectory(tracker.samples(), tol);
        assert!(
            keys.len() < 10,
            "expected < 10 simplified keyframes vs 60 raw samples, got {}",
            keys.len()
        );
        for (t, truth) in truths {
            let interp = interpolate_rect(&keys, t).expect("interpolated rect");
            let cov = interp.coverage_of(truth);
            assert!(cov >= 0.98, "t={t:.3} coverage {cov:.4} < 0.98");
            assert!((interp.width() - ww).abs() < 1e-6, "width must stay 200 px");
            assert!(
                (interp.height() - wh).abs() < 1e-6,
                "height must stay 120 px"
            );
        }
    }

    #[test]
    fn roi_corners_spreads_across_large_roi_top_and_bottom() {
        let gray = render_scene(640, 480, 120.0, 90.0, 400.0, 300.0, false);
        let pyramid = Pyramid::of(gray);
        let roi = RegionRect {
            x0: 120.0,
            y0: 90.0,
            x1: 520.0,
            y1: 390.0,
        };
        let corners = roi_corners(&pyramid, roi, &TrackConfig::default(), &[], 32);
        assert_eq!(corners.len(), 32);
        let top_half = corners.iter().filter(|&&(_, y)| y < 240.0).count();
        let bottom_half = corners.iter().filter(|&&(_, y)| y >= 240.0).count();
        assert!(top_half > 0, "expected corners in top half of large ROI");
        assert!(
            bottom_half > 0,
            "expected corners in bottom half of large ROI, got top={top_half}, bottom={bottom_half}"
        );
    }
}
