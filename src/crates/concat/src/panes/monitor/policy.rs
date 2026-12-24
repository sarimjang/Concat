// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QualityPolicy {
    Full,
    Half,
    Quarter,
    Auto,
}
impl QualityPolicy {
    pub(super) fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Full,
            1 => Self::Half,
            2 => Self::Quarter,
            _ => Self::Auto,
        }
    }
    pub(super) fn clamp_index(index: i32) -> usize {
        index.clamp(0, 3) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PhysicalViewport {
    pub width: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum PreviewPhase {
    MovingOrInteracting,
    StablePausedFull,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ResolvedPreview {
    pub width: u32,
    pub height: u32,
    pub is_full: bool,
}

impl ResolvedPreview {
    pub(super) fn proxy_eligible(self, enabled: bool, moving: bool) -> bool {
        enabled && moving && !self.is_full
    }
}

/// Resolve physical pixels only; callers multiply logical room by effective scale once.
/// Auto requires a visible viewport even for full resolution. Manual sizing deliberately
/// retains the legacy minimum of two, including zero-sized output metadata.
pub(super) fn resolve_preview(
    policy: QualityPolicy,
    output: (u32, u32),
    viewport: Option<PhysicalViewport>,
    phase: PreviewPhase,
) -> Option<ResolvedPreview> {
    let scale = match policy {
        QualityPolicy::Full => 1.0,
        QualityPolicy::Half => 0.5,
        QualityPolicy::Quarter => 0.25,
        QualityPolicy::Auto => {
            let viewport = viewport?;
            if !viewport.width.is_finite()
                || !viewport.height.is_finite()
                || viewport.width <= 0.0
                || viewport.height <= 0.0
                || output.0 == 0
                || output.1 == 0
            {
                return None;
            }
            match phase {
                PreviewPhase::StablePausedFull => 1.0,
                PreviewPhase::MovingOrInteracting => 0.5_f64
                    .min(viewport.width / f64::from(output.0))
                    .min(viewport.height / f64::from(output.1)),
            }
        }
    };
    let side = |px: u32| ((f64::from(px) * scale).round() as u32).max(2) & !1;
    Some(ResolvedPreview {
        width: side(output.0),
        height: side(output.1),
        is_full: (side(output.0), side(output.1)) == (output.0.max(2) & !1, output.1.max(2) & !1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn viewport(width: f64, height: f64) -> Option<PhysicalViewport> {
        Some(PhysicalViewport { width, height })
    }
    #[test]
    // spectra-scenario: preview-rendering / Full plays originals
    fn tiny_half_is_physically_full() {
        let size = resolve_preview(
            QualityPolicy::Half,
            (2, 2),
            None,
            PreviewPhase::MovingOrInteracting,
        )
        .unwrap();
        assert!(size.is_full, "equal physical Full must not use a proxy");
    }
    #[test]
    // spectra-scenario: preview-rendering / Manual paused and playing use the same tier size
    // spectra-scenario: preview-rendering / Default preferences never read proxies
    // spectra-scenario: preview-rendering / Full plays originals
    fn proxies_require_motion_preference_and_reduced_pixels() {
        for policy in [
            QualityPolicy::Full,
            QualityPolicy::Half,
            QualityPolicy::Auto,
        ] {
            for phase in [
                PreviewPhase::MovingOrInteracting,
                PreviewPhase::StablePausedFull,
            ] {
                let size =
                    resolve_preview(policy, (1920, 1080), viewport(640., 360.), phase).unwrap();
                assert!(!size.proxy_eligible(false, true));
                assert!(!size.proxy_eligible(true, false));
                assert_eq!(size.proxy_eligible(true, true), !size.is_full);
            }
        }
    }
    #[test]
    // spectra-scenario: preview-rendering / Auto physical viewport sizing
    // spectra-scenario: preview-rendering / Auto physical viewport sizing / Auto dimensions
    fn auto_spec_matrix() {
        for (output, physical, expected) in [
            ((1920, 1080), (1280., 720.), (960, 540)),
            ((1920, 1080), (640., 360.), (640, 360)),
            ((1920, 1080), (640. * 2., 360. * 2.), (960, 540)),
            ((3840, 2160), (1920., 1080.), (1920, 1080)),
        ] {
            let got = resolve_preview(
                QualityPolicy::Auto,
                output,
                viewport(physical.0, physical.1),
                PreviewPhase::MovingOrInteracting,
            )
            .unwrap();
            assert_eq!((got.width, got.height), expected);
            assert!(!got.is_full);
        }
    }
    #[test]
    // spectra-scenario: preview-rendering / Manual paused and playing use the same tier size
    fn manual_rounding_is_unchanged_and_ignores_geometry() {
        for (index, scale) in [(0, 1.0_f64), (1, 0.5), (2, 0.25)] {
            for output in [
                (1920, 1080),
                (1001, 999),
                (1, 1),
                (0, 0),
                (3, 7),
                (u32::MAX, u32::MAX),
            ] {
                let side = |v| ((f64::from(v) * scale).round() as u32).max(2) & !1;
                let got = resolve_preview(
                    QualityPolicy::from_index(index),
                    output,
                    viewport(f64::NAN, -1.),
                    PreviewPhase::StablePausedFull,
                )
                .unwrap();
                assert_eq!((got.width, got.height), (side(output.0), side(output.1)));
                assert_eq!(
                    got.is_full,
                    (got.width, got.height) == (output.0.max(2) & !1, output.1.max(2) & !1)
                );
            }
        }
        let got = resolve_preview(
            QualityPolicy::Quarter,
            (1920, 1080),
            None,
            PreviewPhase::MovingOrInteracting,
        )
        .unwrap();
        assert_eq!((got.width, got.height), (480, 270));
    }
    #[test]
    // spectra-scenario: preview-rendering / Hidden or invalid viewport
    fn invalid_auto_geometry_defers_even_when_stable() {
        for phase in [
            PreviewPhase::MovingOrInteracting,
            PreviewPhase::StablePausedFull,
        ] {
            for v in [
                None,
                viewport(0., 720.),
                viewport(-1., 720.),
                viewport(f64::NAN, 720.),
                viewport(1280., f64::INFINITY),
                viewport(1280., 0.),
            ] {
                assert_eq!(
                    resolve_preview(QualityPolicy::Auto, (1920, 1080), v, phase),
                    None
                );
            }
            for output in [(0, 1080), (1920, 0), (0, 0)] {
                assert_eq!(
                    resolve_preview(QualityPolicy::Auto, output, viewport(1280., 720.), phase),
                    None
                );
            }
        }
    }
    #[test]
    fn auto_minimum_even_and_full_output_cap() {
        for output in [(1, 1), (3, 7), (1001, 999), (1920, 1080)] {
            for phase in [
                PreviewPhase::MovingOrInteracting,
                PreviewPhase::StablePausedFull,
            ] {
                let got = resolve_preview(QualityPolicy::Auto, output, viewport(1e9, 1e9), phase)
                    .unwrap();
                let scale = if matches!(phase, PreviewPhase::StablePausedFull) {
                    1.0
                } else {
                    0.5
                };
                let side = |v| ((f64::from(v) * scale).round() as u32).max(2) & !1;
                assert_eq!((got.width, got.height), (side(output.0), side(output.1)));
                assert_eq!(
                    got.is_full,
                    (got.width, got.height) == (output.0.max(2) & !1, output.1.max(2) & !1)
                );
            }
        }
        let got = resolve_preview(
            QualityPolicy::Auto,
            (1920, 1080),
            viewport(0.001, 0.001),
            PreviewPhase::MovingOrInteracting,
        )
        .unwrap();
        assert_eq!((got.width, got.height), (2, 2));
    }
    #[test]
    // spectra-scenario: preview-rendering / Out-of-range index is clamped
    fn indices_are_stable_and_clamped() {
        for (input, expected) in [(-20, 0), (0, 0), (1, 1), (2, 2), (3, 3), (99, 3)] {
            assert_eq!(QualityPolicy::clamp_index(input), expected);
        }
        assert_eq!(QualityPolicy::from_index(3), QualityPolicy::Auto);
    }
}
