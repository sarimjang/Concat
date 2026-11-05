// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The one shape a feature that embeds Jev returns a judgement in, and how
//! its band is decided (BOUNDARIES a6).
//!
//! A feature asks Jev a question its own rule has an opinion on too, such
//! as whether an effect fits a search that its name does or does not
//! contain. Where both are sure and agree, the code acts (`auto`) or drops
//! the candidate (`reject`); everything else goes to the caller to review.
//! The thresholds are the feature's, tuned on its own data: Jev's
//! probabilities shift with the shape of the state it is shown, so no one
//! pair fits every question.

use serde::Serialize;

/// Which of three ways a judgement goes.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JevBand {
    /// The rule and Jev are both sure, and agree: taken as it is. A feature
    /// acts on its own only in the direction that is safe when wrong.
    Auto,
    /// They disagree, or one is not sure: for the caller to look at.
    Review,
    /// The rule and Jev are both sure it is not so: left out.
    Reject,
}

/// What a feature's own rule says of the question it asked Jev.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleVerdict {
    /// The rule says yes, or picks the option Jev was asked about.
    Yes,
    /// The rule says no.
    No,
    /// The rule cannot tell. A judgement it cannot back is reviewed.
    Unsure,
}

/// A judgement as a tool that embeds Jev returns it: what was decided,
/// how sure Jev was, and which band that puts it in.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JevJudgement<D> {
    /// What the feature decided, in its own terms.
    pub decision: D,
    /// The probability Jev answered with: of yes for a Noul, of the chosen
    /// option for a Choice. Not how likely the whole step is right.
    pub jev_confidence: f64,
    /// Where the thresholds put it.
    pub jev_band: JevBand,
}

/// Where a feature draws its two lines: at or below `reject_at_most` Jev
/// is sure it is not so, at or above `auto_at_least` sure it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandThresholds {
    reject_at_most: f64,
    auto_at_least: f64,
}

impl BandThresholds {
    /// The thresholds, when `0 <= reject_at_most < auto_at_least <= 1`;
    /// `None` otherwise, NaN included, since a pair out of order or off
    /// the scale would put a judgement in two bands or none.
    pub fn new(reject_at_most: f64, auto_at_least: f64) -> Option<BandThresholds> {
        (0.0 <= reject_at_most && reject_at_most < auto_at_least && auto_at_least <= 1.0).then_some(
            BandThresholds {
                reject_at_most,
                auto_at_least,
            },
        )
    }

    /// The band of a judgement Jev made with `jev_confidence` and the rule
    /// made as `rule`. Anything but a probability is reviewed: it is the
    /// direction that is safe when Jev's answer cannot be read as one.
    pub fn band(&self, jev_confidence: f64, rule: RuleVerdict) -> JevBand {
        if !(0.0..=1.0).contains(&jev_confidence) {
            return JevBand::Review;
        }
        match rule {
            RuleVerdict::Yes if jev_confidence >= self.auto_at_least => JevBand::Auto,
            RuleVerdict::No if jev_confidence <= self.reject_at_most => JevBand::Reject,
            _ => JevBand::Review,
        }
    }

    /// `decision` as a judgement, its band decided by [`band`](Self::band).
    pub fn judge<D>(&self, decision: D, jev_confidence: f64, rule: RuleVerdict) -> JevJudgement<D> {
        JevJudgement {
            decision,
            jev_confidence,
            jev_band: self.band(jev_confidence, rule),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use JevBand::{Auto, Reject, Review};
    use RuleVerdict::{No, Unsure, Yes};

    fn thresholds() -> BandThresholds {
        BandThresholds::new(0.2, 0.8).expect("in order")
    }

    #[test]
    fn bands_at_and_around_the_thresholds() {
        for (rule, confidence, band) in [
            (Yes, 0.8, Auto),
            (Yes, 1.0, Auto),
            (Yes, 0.79, Review),
            (Yes, 0.1, Review),
            (No, 0.2, Reject),
            (No, 0.0, Reject),
            (No, 0.21, Review),
            (No, 0.9, Review),
            (Unsure, 0.95, Review),
            (Unsure, 0.05, Review),
            (Yes, 0.5, Review),
            (Yes, f64::NAN, Review),
            (Yes, 1.5, Review),
            (No, -0.1, Review),
        ] {
            assert_eq!(
                thresholds().band(confidence, rule),
                band,
                "{rule:?} at {confidence}"
            );
        }
    }

    #[test]
    fn thresholds_are_checked_when_made() {
        for (reject, auto, accepted) in [
            (0.0, 1.0, true),
            (0.2, 0.8, true),
            (0.5, 0.5, false),
            (0.8, 0.2, false),
            (-0.1, 0.8, false),
            (0.2, 1.1, false),
            (f64::NAN, 0.8, false),
        ] {
            assert_eq!(
                BandThresholds::new(reject, auto).is_some(),
                accepted,
                "{reject}, {auto}"
            );
        }
    }

    #[test]
    fn a_judgement_reads_as_decision_confidence_and_band() {
        let judged = thresholds().judge("concat.zoom", 0.91, Yes);
        assert_eq!(
            serde_json::to_string(&judged).expect("JSON"),
            r#"{"decision":"concat.zoom","jevConfidence":0.91,"jevBand":"auto"}"#
        );
    }
}
