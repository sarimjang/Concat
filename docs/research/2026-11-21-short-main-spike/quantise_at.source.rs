pub(crate) fn quantise_at(seconds: f64, rate: FrameRate, origin: f64) -> Rational {
    quantise(seconds + origin, rate) - quantise(origin, rate)
}
