use super::*;

/// Mono reference in the output clock after any retiming. For stereo run
/// the sample comparison on each channel; do not downmix to prove sync.
pub struct AudioPlan<'a> {
    /// Planned samples starting at timelineTime zero.
    pub reference: &'a [i16],
    /// Samples per second.
    pub rate: u32,
    /// Output frames at which an identifiable audio cue begins.
    pub cues: &'a [usize],
    /// Length of each exact synchronization witness in samples.
    pub window: usize,
    /// Allowed integrated loudness interval in LUFS.
    pub lufs: (f64, f64),
    /// Upper true peak limit in dBTP.
    pub ceiling: f64,
}
/// Whole-artifact measurement from an independent loudness meter.
#[derive(Clone, Copy)]
pub struct Meter<'a> {
    /// Identity of the actual measured artifact.
    pub id: &'a str,
    /// Integrated loudness, if measured.
    pub lufs: Option<f64>,
    /// Oversampled true peak, never the PCM sample peak.
    pub dbtp: Option<f64>,
}
/// Decoded audio for this artifact, with timing expressed in sample frames.
pub struct Sound<'a> {
    /// Actual PCM and sample rate when decoding succeeded.
    pub pcm: Option<(&'a [i16], u32)>,
    /// First decoded sample's offset from the video origin, if known.
    pub origin: Option<i64>,
    /// Separate meter result for this file.
    pub meter: Option<Meter<'a>>,
}
/// Technical measurements. An absent value is not zero.
#[derive(Default, Debug)]
pub struct AudioReport {
    /// Count of decoded samples for this channel.
    pub samples: Option<usize>,
    /// First sample differing from the common control track.
    pub first_difference: Option<usize>,
    /// Output frame and signed measured delay in samples, positive if late.
    pub lag: Vec<(usize, i64)>,
    /// Integrated LUFS measured on this artifact.
    pub lufs: Option<f64>,
    /// True peak dBTP measured on this artifact.
    pub dbtp: Option<f64>,
}
impl AudioReport {
    /// Signal checks never constitute a listening review.
    pub fn listening_reviewed(&self) -> bool {
        false
    }
}

fn sample_at(fps: FrameRate, frame: usize, rate: u32) -> Option<usize> {
    let time = fps.time_of_frame(i64::try_from(frame).ok()?);
    let clock = FrameRate::checked(i64::from(rate), 1)?;
    time.numerator().checked_mul(i64::from(rate))?;
    usize::try_from(clock.frame_at(time)).ok()
}

// Never select the first of several plausible alignments. A constant
// window (including silence) has no identifiable onset.
fn unique(samples: &[i16], cue: &[i16]) -> Option<usize> {
    if cue.iter().all(|x| *x == cue[0]) {
        return None;
    }
    let mut hits = samples
        .windows(cue.len())
        .enumerate()
        .filter(|(_, s)| *s == cue);
    let (i, _) = hits.next()?;
    hits.next().is_none().then_some(i)
}
fn delay(plan: &AudioPlan<'_>, start: usize, pcm: &[i16], origin: i64) -> Option<i64> {
    let cue = plan.reference.get(start..start.checked_add(plan.window)?)?;
    if unique(plan.reference, cue)? != start {
        return None;
    }
    let found = unique(pcm, cue)?;
    origin
        .checked_add(i64::try_from(found).ok()?)?
        .checked_sub(i64::try_from(start).ok()?)
}

pub(super) fn compare(
    r: &mut Report,
    plan: &AudioPlan<'_>,
    fps: FrameRate,
    output: &Output<'_>,
) -> AudioReport {
    let mut a = AudioReport::default();
    let sound = output.sound.as_ref();
    let meter = sound.and_then(|s| s.meter).filter(|m| m.id == output.id);
    a.lufs = meter.and_then(|m| m.lufs).filter(|x| x.is_finite());
    a.dbtp = meter.and_then(|m| m.dbtp).filter(|x| x.is_finite());
    let (lo, hi) = plan.lufs;
    if !lo.is_finite()
        || !hi.is_finite()
        || hi < lo
        || !plan.ceiling.is_finite()
        || plan.reference.is_empty()
        || plan.window == 0
        || plan.cues.is_empty()
        || sample_at(fps, r.expected, plan.rate) != Some(plan.reference.len())
    {
        r.note(Lane::Plan, None, Check::Contract, Status::Unchecked);
        return a;
    }
    for (check, ok) in [
        (Check::Loudness, a.lufs.map(|v| (lo..=hi).contains(&v))),
        (Check::TruePeak, a.dbtp.map(|v| v <= plan.ceiling)),
    ] {
        if ok != Some(true) {
            r.note(
                Lane::Output,
                None,
                check,
                if ok.is_none() {
                    Status::Unchecked
                } else {
                    Status::Failed
                },
            );
        }
    }
    let pcm = sound.and_then(|s| s.pcm);
    let origin = sound.and_then(|s| s.origin);
    if let Some((samples, rate)) = pcm {
        a.samples = Some(samples.len());
        if samples.len() != plan.reference.len()
            || rate != plan.rate
            || origin.is_some_and(|v| v != 0)
        {
            r.note(Lane::Output, None, Check::Soundtrack, Status::Failed);
        }
        a.first_difference = samples
            .iter()
            .zip(plan.reference)
            .position(|(x, y)| x != y)
            .or_else(|| {
                (samples.len() != plan.reference.len())
                    .then_some(samples.len().min(plan.reference.len()))
            });
        if let Some(i) = a.first_difference {
            r.note(Lane::Output, None, Check::Samples(i), Status::Failed);
        }
    }
    if pcm.is_none() || origin.is_none() {
        r.note(Lane::Output, None, Check::Soundtrack, Status::Unchecked);
    }
    for &i in plan.cues {
        let lag = pcm
            .filter(|(_, rate)| *rate == plan.rate && i < r.expected)
            .and_then(|(samples, _)| delay(plan, sample_at(fps, i, plan.rate)?, samples, origin?));
        if let Some(value) = lag {
            a.lag.push((i, value));
        }
        if lag != Some(0) {
            r.note(
                Lane::Output,
                Some(i),
                Check::Sync,
                if lag.is_some() {
                    Status::Failed
                } else {
                    Status::Unchecked
                },
            );
        }
    }
    a
}
