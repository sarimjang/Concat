fn timeline_extent(clips: &[ExportClip], rate: FrameRate, origin: f64) -> (Rational, i64) {
    let end = clips
        .iter()
        .map(|clip| quantise_at(clip.start, rate, origin) + quantise(clip.duration, rate))
        .max()
        .unwrap_or(Rational::ZERO);
    (end, rate.frames_in(end))
}
