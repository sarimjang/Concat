use super::{beat::Beat, evidence::Evidence, profile::Profile};
pub use Policy::*;
pub use Reason::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Active(u32),
    Withdrawn(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Locked,
    NoRequest,
    Incomplete,
    Consent,
    Action,
    Update,
    Speech,
    NotRunning,
    UnavailableRule,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Stop,
    Keep(Reason),
    ConsiderSpeed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatAdvice {
    Absent,
    Reject,
    Optional,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub policy: Policy,
    pub decision: Decision,
    pub beat_advice: BeatAdvice,
}
/// Evaluate one requested window. Keeping the source is not privacy clearance;
/// even a positive decision only permits proposing a retime, never applying one.
pub fn evaluate(intent: &Profile, facts: &Evidence, beats: &[Beat], policy: Policy) -> Report {
    let decision = if facts.sensitive {
        Decision::Stop
    } else if intent.lock_timing {
        Decision::Keep(Locked)
    } else if policy != Active(1) {
        Decision::Keep(UnavailableRule)
    } else if !facts.complete {
        Decision::Keep(Incomplete)
    } else if facts.consent {
        Decision::Keep(Consent)
    } else if facts.action {
        Decision::Keep(Action)
    } else if facts.update {
        Decision::Keep(Update)
    } else if facts.speech {
        Decision::Keep(Speech)
    } else if !facts.running {
        Decision::Keep(NotRunning)
    } else if !intent.pace_up {
        Decision::Keep(NoRequest)
    } else {
        Decision::ConsiderSpeed
    };
    // A strong beat somewhere in the supplied bed is not an edit point. B2
    // would still have to establish alignment and protect surrounding events.
    let beat_advice = if !beats.iter().any(|beat| beat.strong) {
        BeatAdvice::Absent
    } else if decision == Decision::ConsiderSpeed {
        BeatAdvice::Optional
    } else {
        BeatAdvice::Reject
    };
    Report {
        policy,
        decision,
        beat_advice,
    }
}
