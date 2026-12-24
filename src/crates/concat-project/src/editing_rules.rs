// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Read-only tutorial advice. Eligibility is not permission to edit or publish.

/// The only revision accepted for new advice.
pub const CURRENT: u32 = 2;

/// Closed vocabulary: no caller-supplied commands or evidence classifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Retain the wait but consider a faster presentation.
    Speed,
    /// Draw attention to a verified target.
    Attention,
    /// Push in on a target (historical only).
    Camera,
    /// Explain why silence alone is insufficient.
    SilentDeletion,
    /// Explain why rhythm alone is insufficient.
    BeatAlignment,
}

/// Provenance, not a confidence score. Only the first two are hard constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// L0: explicit restriction or privacy.
    Explicit,
    /// L1: content integrity.
    Integrity,
    /// L2: independently validated evidence.
    Independent,
    /// L3: external experience.
    External,
    /// L4: preference or unverified design hypothesis.
    Hypothesis,
}

/// Declarative name and revision, not an executable step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    /// Keep the process visible.
    RetainWait(u32),
    /// Direct attention without changing the recorded outcome.
    HighlightOperation(u32),
}

/// Description for audit, including retired advice. Use [`evaluate`] for eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Stable identity.
    pub rule: Rule,
    /// Revision of this rule, distinct from the catalog revision.
    pub revision: u32,
    /// First-party source identifier.
    pub source: &'static str,
    /// Revision of that source.
    pub source_revision: u32,
    /// Date of the source decision.
    pub date: &'static str,
    /// License for the local rule text, not a license for media.
    pub rights: &'static str,
    /// What supports the suggestion.
    pub level: Level,
    /// Positive condition, subject to the common protections.
    pub applies: &'static str,
    /// Additional restrictions.
    pub veto: &'static str,
    /// A case that must not be generalized away.
    pub counterexample: &'static str,
    /// First catalog revision excluding this suggestion.
    pub withdrawn_from: Option<u32>,
    /// Optional historical reference, never an authorization.
    pub recipe: Option<Recipe>,
}

/// Known context of one interval. Unknown is not a wait.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Unclassified pause.
    #[default]
    Unknown,
    /// Confirmed running throughout the interval.
    ContinuousWait,
    /// Established demonstration context.
    Demonstration,
}

/// Observations and explicit restrictions on the same interval. Default fails closed.
#[derive(Default, Debug, Clone, Copy)]
pub struct Facts {
    /// No unresolved privacy conflict for this assessment.
    pub privacy_resolved: bool,
    /// Creator forbids changing this interval.
    pub locked: bool,
    /// All necessary evidence is available and consistent.
    pub complete: bool,
    /// Permission choice or request.
    pub consent_prompt: bool,
    /// Important action, including silent input.
    pub action: bool,
    /// New information or the only result.
    pub update: bool,
    /// Speech present.
    pub speech: bool,
    /// Necessary reading time.
    pub reading: bool,
    /// Positive classification, not inferred from silence.
    pub context: Context,
    /// Explicit request for a faster pace.
    pub faster: bool,
    /// Target identity and visibility both verified.
    pub visible_verified_target: bool,
    /// Suppress motion-based advice.
    pub reduce_motion: bool,
}

/// Controlling restriction. Stop requires clarification; all others retain the interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// Unresolved privacy issue.
    Stop,
    /// Explicit lock.
    Locked,
    /// Missing or inconsistent evidence.
    Incomplete,
    /// Permission context.
    Consent,
    /// Important action.
    Action,
    /// Important update.
    Update,
    /// Narration.
    Speech,
    /// Necessary reading.
    Reading,
    /// Ambiguous pause.
    UnknownPause,
}

impl Protection {
    /// Provenance of the overriding constraint.
    pub fn level(self) -> Level {
        match self {
            Self::Stop | Self::Locked => Level::Explicit,
            _ => Level::Integrity,
        }
    }
}

/// Why one request is eligible or rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Common restriction outranks individual advice.
    Protected(Protection),
    /// No longer available in this revision.
    Withdrawn,
    /// No request to accelerate.
    NoRequest,
    /// Not a confirmed wait.
    NotWaiting,
    /// Target not confirmed visible.
    TargetMissing,
    /// Camera motion prohibited.
    ReducedMotion,
    /// No safe suggestion on this basis alone.
    Unsupported,
    /// Eligible in the assessed revision, possibly historical.
    Eligible,
}

/// One explanation per request, even for duplicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Requested rule.
    pub rule: Rule,
    /// Controlling reason.
    pub reason: Reason,
    /// Only present for eligible new suggestions, never during replay.
    pub recipe: Option<Recipe>,
}

/// Deterministic advice for one interval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Catalog revision evaluated.
    pub version: u32,
    /// Applies even when no rules were requested.
    pub protection: Option<Protection>,
    /// In request order.
    pub outcomes: Vec<Outcome>,
}

/// No advice was produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionError {
    /// The catalog has no such revision.
    Unknown,
    /// A known historical revision cannot be used for new plans.
    Stale,
}

const fn entry(
    rule: Rule,
    applies: &'static str,
    veto: &'static str,
    counterexample: &'static str,
    recipe: Option<Recipe>,
    withdrawn_from: Option<u32>,
) -> Entry {
    Entry {
        rule,
        revision: 1,
        source: "concat-31r.37/tutorial-advice",
        source_revision: 1,
        date: "2026-12-16",
        rights: "AGPL-3.0-or-later",
        level: Level::Hypothesis,
        applies,
        veto,
        counterexample,
        recipe,
        withdrawn_from,
    }
}

impl Rule {
    const fn description(self) -> Entry {
        use Rule::*;
        match self {
            Speed => entry(
                self,
                "Explicitly requested faster wait",
                "Not continuously running or no request",
                "Silent typing",
                Some(Recipe::RetainWait(1)),
                None,
            ),
            Attention => entry(
                self,
                "Visible verified target",
                "Identity or visibility uncertain",
                "Occluded control",
                Some(Recipe::HighlightOperation(1)),
                None,
            ),
            Camera => entry(
                self,
                "Verified target in view",
                "Missing target or reduced motion",
                "A repeated label behind a window",
                Some(Recipe::HighlightOperation(1)),
                Some(2),
            ),
            SilentDeletion => entry(
                self,
                "Review a silent interval",
                "Silence alone is insufficient",
                "Reading a result",
                None,
                None,
            ),
            BeatAlignment => entry(
                self,
                "Review a rhythmic cut",
                "A beat alone is insufficient",
                "Only evidence of success",
                None,
                None,
            ),
        }
    }
}

/// Local design hypotheses only; no imported text or inferred personal preference.
pub fn catalog() -> &'static [Entry] {
    use Rule::*;
    const ENTRIES: &[Entry] = &[
        Speed.description(),
        Attention.description(),
        Camera.description(),
        SilentDeletion.description(),
        BeatAlignment.description(),
    ];
    ENTRIES
}

impl Facts {
    fn protection(&self) -> Option<Protection> {
        use Protection::*;
        [
            (!self.privacy_resolved, Stop),
            (self.locked, Locked),
            (!self.complete, Incomplete),
            (self.consent_prompt, Consent),
            (self.action, Action),
            (self.update, Update),
            (self.speech, Speech),
            (self.reading, Reading),
            (self.context == Context::Unknown, UnknownPause),
        ]
        .into_iter()
        .find_map(|(applies, reason)| applies.then_some(reason))
    }
}

impl Entry {
    fn reason(&self, version: u32, facts: &Facts, protection: Option<Protection>) -> Reason {
        use Rule::*;
        if let Some(p) = protection {
            return Reason::Protected(p);
        }
        if self.withdrawn_from.is_some_and(|first| version >= first) {
            return Reason::Withdrawn;
        }
        match self.rule {
            Speed if !facts.faster => Reason::NoRequest,
            Speed if facts.context != Context::ContinuousWait => Reason::NotWaiting,
            Attention | Camera if !facts.visible_verified_target => Reason::TargetMissing,
            Camera if facts.reduce_motion => Reason::ReducedMotion,
            SilentDeletion | BeatAlignment => Reason::Unsupported,
            Speed | Attention | Camera => Reason::Eligible,
        }
    }
}

/// Assess new suggestions against the current revision only.
pub fn evaluate(version: u32, facts: &Facts, requests: &[Rule]) -> Result<Report, VersionError> {
    if version == 1 {
        return Err(VersionError::Stale);
    }
    assess(version, facts, requests, false)
}

/// Explain a supported revision without issuing any usable recipe references.
pub fn replay(version: u32, facts: &Facts, requests: &[Rule]) -> Result<Report, VersionError> {
    assess(version, facts, requests, true)
}

fn assess(
    version: u32,
    facts: &Facts,
    requests: &[Rule],
    historical: bool,
) -> Result<Report, VersionError> {
    if !matches!(version, 1 | CURRENT) {
        return Err(VersionError::Unknown);
    }
    let protection = facts.protection();
    let outcomes = requests
        .iter()
        .map(|&rule| {
            let entry = rule.description();
            let reason = entry.reason(version, facts, protection);
            let recipe = if !historical && reason == Reason::Eligible {
                entry.recipe
            } else {
                None
            };
            Outcome {
                rule,
                reason,
                recipe,
            }
        })
        .collect();
    Ok(Report {
        version,
        protection,
        outcomes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reason::*;
    use Rule::*;
    fn wait() -> Facts {
        Facts {
            privacy_resolved: true,
            complete: true,
            context: Context::ContinuousWait,
            faster: true,
            ..Facts::default()
        }
    }
    const REQUESTS: [Rule; 5] = [Speed, Attention, Camera, SilentDeletion, BeatAlignment];
    // spectra-scenario: editing-rules / Audit the built-in advice
    #[test]
    fn traceable_advice() {
        assert_eq!(catalog().len(), REQUESTS.len());
        for rule in REQUESTS {
            let entry = catalog().iter().find(|e| e.rule == rule).unwrap();
            assert_eq!(entry.level, Level::Hypothesis);
            assert_eq!((entry.revision, entry.source_revision), (1, 1));
            assert_eq!(entry.date, "2026-12-16");
            assert_eq!(entry.rights, "AGPL-3.0-or-later");
            for s in [
                entry.source,
                entry.applies,
                entry.veto,
                entry.counterexample,
            ] {
                assert!(!s.trim().is_empty());
            }
            assert_eq!(entry.withdrawn_from, (rule == Camera).then_some(2));
        }
    }
    // spectra-scenario: editing-rules / Silence and rhythm cannot remove the only result
    #[test]
    fn unique_result() {
        let facts = Facts {
            update: true,
            ..wait()
        };
        let r = evaluate(2, &facts, &[SilentDeletion, BeatAlignment]).unwrap();
        assert_eq!(
            r.outcomes,
            [SilentDeletion, BeatAlignment].map(|rule| Outcome {
                rule,
                reason: Protected(Protection::Update),
                recipe: None
            })
        );
    }
    // spectra-scenario: editing-rules / Protection beats creative advice
    #[test]
    fn hard_limits() {
        use Protection::*;
        assert_eq!(
            evaluate(2, &Facts::default(), &[]).unwrap().protection,
            Some(Stop)
        );
        let facts = Facts {
            visible_verified_target: true,
            ..wait()
        };
        for (input, why) in [
            (
                Facts {
                    privacy_resolved: false,
                    locked: true,
                    complete: false,
                    ..facts
                },
                Stop,
            ),
            (
                Facts {
                    locked: true,
                    ..facts
                },
                Locked,
            ),
            (
                Facts {
                    complete: false,
                    ..facts
                },
                Incomplete,
            ),
            (
                Facts {
                    consent_prompt: true,
                    ..facts
                },
                Consent,
            ),
            (
                Facts {
                    action: true,
                    ..facts
                },
                Action,
            ),
            (
                Facts {
                    update: true,
                    ..facts
                },
                Update,
            ),
            (
                Facts {
                    speech: true,
                    ..facts
                },
                Speech,
            ),
            (
                Facts {
                    reading: true,
                    ..facts
                },
                Reading,
            ),
            (
                Facts {
                    context: Context::Unknown,
                    ..facts
                },
                UnknownPause,
            ),
        ] {
            let r = evaluate(2, &input, &REQUESTS).unwrap();
            assert_eq!(r.protection, Some(why));
            let expected_level = if matches!(why, Stop | Locked) {
                Level::Explicit
            } else {
                Level::Integrity
            };
            assert_eq!(why.level(), expected_level);
            assert_eq!(
                r.outcomes,
                REQUESTS.map(|rule| Outcome {
                    rule,
                    reason: Protected(why),
                    recipe: None
                })
            );
        }
    }
    // spectra-scenario: editing-rules / Advice requires positive context
    // spectra-scenario: editing-rules / Advice requires positive context / Mixed requests on a wait
    #[test]
    fn mixed_requests() {
        let requests = [Speed, Attention, Speed];
        let r = evaluate(2, &wait(), &requests).unwrap();
        assert_eq!(r.protection, None);
        let speed = Outcome {
            rule: Speed,
            reason: Eligible,
            recipe: Some(Recipe::RetainWait(1)),
        };
        assert_eq!(
            r.outcomes,
            [
                speed,
                Outcome {
                    rule: Attention,
                    reason: TargetMissing,
                    recipe: None
                },
                speed
            ]
        );
        assert_eq!(r, evaluate(2, &wait(), &requests).unwrap());
        for (facts, expected) in [
            (
                Facts {
                    faster: false,
                    ..wait()
                },
                NoRequest,
            ),
            (
                Facts {
                    context: Context::Demonstration,
                    ..wait()
                },
                NotWaiting,
            ),
        ] {
            let v = evaluate(2, &facts, &[Speed, SilentDeletion, BeatAlignment]).unwrap();
            assert_eq!(
                v.outcomes.iter().map(|o| o.reason).collect::<Vec<_>>(),
                [expected, Unsupported, Unsupported]
            );
            assert!(v.outcomes.iter().all(|o| o.recipe.is_none()));
        }
    }
    // spectra-scenario: editing-rules / Withdrawn camera advice cannot re-enter a new plan
    #[test]
    fn replay_is_not_authority() {
        let visible = Facts {
            context: Context::Demonstration,
            visible_verified_target: true,
            ..wait()
        };
        let requests = [Camera, Attention];
        assert_eq!(evaluate(1, &visible, &requests), Err(VersionError::Stale));
        for v in [0, 3, u32::MAX] {
            assert_eq!(evaluate(v, &visible, &requests), Err(VersionError::Unknown));
            assert_eq!(replay(v, &visible, &requests), Err(VersionError::Unknown));
        }
        let r = evaluate(2, &visible, &requests).unwrap();
        assert_eq!(
            r.outcomes,
            [
                Outcome {
                    rule: Camera,
                    reason: Withdrawn,
                    recipe: None
                },
                Outcome {
                    rule: Attention,
                    reason: Eligible,
                    recipe: Some(Recipe::HighlightOperation(1))
                }
            ]
        );
        for version in [1, 2] {
            let old = replay(version, &visible, &requests).unwrap();
            assert_eq!(old.version, version);
            assert_eq!(old, replay(version, &visible, &requests).unwrap());
            assert!(old.outcomes.iter().all(|o| o.recipe.is_none()));
            assert_eq!(
                old.outcomes[0].reason,
                if version == 1 { Eligible } else { Withdrawn }
            );
            assert_eq!(old.outcomes[1].reason, Eligible);
        }
        assert_eq!(
            replay(
                1,
                &Facts {
                    reduce_motion: true,
                    ..visible
                },
                &requests
            )
            .unwrap()
            .outcomes[0]
                .reason,
            ReducedMotion
        );
        assert_eq!(
            replay(1, &wait(), &requests).unwrap().outcomes[0].reason,
            TargetMissing
        );
    }
}
