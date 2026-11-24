use super::*; struct ExportClip { start:f64, duration:f64 }
fn timeline_extent(clips: &[ExportClip], rate: FrameRate, origin: f64) -> (Rational, i64) {
    let end = clips
        .iter()
        .map(|clip| quantise_at(clip.start, rate, origin) + quantise(clip.duration, rate))
        .max()
        .unwrap_or(Rational::ZERO);
    (end, rate.frames_in(end))
}
pub(crate) fn quantise(seconds: f64, rate: FrameRate) -> Rational {
    rate.time_of_frame((seconds * rate.fps().as_f64()).round().max(0.0) as i64)
}
pub(crate) fn quantise_at(seconds: f64, rate: FrameRate, origin: f64) -> Rational {
    quantise(seconds + origin, rate) - quantise(origin, rate)
}
include!("/private/tmp/concat-candidate-spike.2z85kp/extent_tests.rs");
