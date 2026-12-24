// SPDX-License-Identifier: AGPL-3.0-or-later

//! The smallest contract for one creative session: what the creator asked for
//! now, what is locked, and which engagement values the source can prove.
//!
//! A profile is advice context, not permission to edit, publish or fetch
//! anything. Unknown and unsupported values stay unknown; they never become a
//! zero or an allowed action.

/// Where the post lives. Measurements only transfer within one platform.
///
/// `Other` carries no identity, so two `Other` values never match each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Threads.
    Threads,
    /// Any other platform; nothing transfers.
    Other,
}

/// Where on the platform the post was published.
///
/// `Other` carries no identity, so two `Other` values never match each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A single video post.
    SingleVideo,
    /// Any other surface; nothing transfers.
    Other,
}

/// The primary metric the creator wants to understand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    /// Replies to the post.
    Replies,
    /// Reposts of the post.
    Reposts,
    /// Shares of the post.
    Shares,
    /// Impressions, which are not effective views.
    Impressions,
    /// Completion rate, which has no supported definition yet.
    CompletionRate,
}

/// The part of the episode this session is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope<'a> {
    /// The whole video.
    WholeVideo,
    /// A named segment; an empty name is not an identified scope.
    Segment(&'a str),
}

/// The exact playback area in pixels. Two sizes with the same orientation are
/// still different sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackSize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The device the audience watches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// Phone.
    Phone,
    /// Tablet.
    Tablet,
    /// Desktop.
    Desktop,
}

/// What a piece of guidance is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// Published official guidance.
    Official,
    /// A creative assumption.
    Assumption,
    /// An observation from one account.
    AccountObservation,
}

/// A whole-day ordinal. Callers convert calendar dates before building one;
/// there is no month/day pair that can be out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(pub i64);

/// Public guidance and the day it is being checked against.
///
/// Missing provenance or dates require confirmation rather than a default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guidance<'a> {
    /// Source identifier; absent or blank means unknown.
    pub source: Option<&'a str>,
    /// Revision of the rule; absent or zero means unknown.
    pub revision: Option<u32>,
    /// What kind of statement this is.
    pub kind: SourceKind,
    /// Platform the guidance was written for.
    pub platform: Platform,
    /// Surface the guidance was written for.
    pub surface: Surface,
    /// First day the guidance applies, inclusive.
    pub valid_from: Option<Day>,
    /// Last day the guidance applies, inclusive.
    pub valid_until: Option<Day>,
    /// Day of this evaluation.
    pub evaluation_day: Option<Day>,
}

/// Everything one session states. Nothing is inferred from another episode.
///
/// Text is borrowed with lifetime `'a`, so callers can pass values built at
/// runtime instead of leaking them to `'static`.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// Platform.
    pub platform: Platform,
    /// Surface.
    pub surface: Surface,
    /// Intended audience, if stated.
    pub audience: Option<&'a str>,
    /// Goal in the creator's words.
    pub goal: &'a str,
    /// Primary metric.
    pub metric: Metric,
    /// Revision of the metric definition.
    pub definition_revision: u32,
    /// Episode scope.
    pub scope: Scope<'a>,
    /// Target playback size, if stated.
    pub playback_size: Option<PlaybackSize>,
    /// Target device, if stated.
    pub device: Option<Device>,
    /// Style, if stated; absence is not a default.
    pub style: Option<&'a str>,
    /// Explicit request for a faster pace.
    pub pace_up: bool,
    /// The creator locked the timing.
    pub lock_timing: bool,
    /// The creator asked for less motion.
    pub reduce_motion: bool,
    /// Content that must stay.
    pub required: &'a [&'a str],
    /// Content that must not change.
    pub prohibited: &'a [&'a str],
    /// Professional guidance, kept separate from preferences.
    pub professional: &'a [&'a str],
    /// Personal preferences, kept separate from professional guidance.
    pub personal_preferences: &'a [&'a str],
    /// Optional shares value supplied by the source.
    pub shares: Option<u64>,
    /// Whether the source of the shares value is verified.
    pub shares_verified: bool,
    /// Public guidance for this evaluation.
    pub guidance: Option<Guidance<'a>>,
}

/// Read-only result of one session. It holds no state shared with another.
#[derive(Debug, Clone, Copy)]
pub struct Profile<'a> {
    input: Input<'a>,
}

/// Build a profile from exactly what this session states.
pub fn profile<'a>(input: Input<'a>) -> Profile<'a> {
    Profile { input }
}

impl<'a> Profile<'a> {
    /// Whether a faster pace was requested.
    pub fn pace_up(&self) -> bool {
        self.input.pace_up
    }

    /// Whether the creator locked the timing.
    pub fn lock_timing(&self) -> bool {
        self.input.lock_timing
    }

    /// Whether the creator asked for less motion.
    pub fn reduce_motion(&self) -> bool {
        self.input.reduce_motion
    }

    /// Verified shares for this Threads single video, or unknown.
    pub fn measured_shares(&self) -> Option<u64> {
        let input = &self.input;
        if input.platform == Platform::Threads
            && input.surface == Surface::SingleVideo
            && input.definition_revision == 1
            && input.shares_verified
        {
            input.shares
        } else {
            None
        }
    }

    /// Platform this session targets.
    pub fn platform(&self) -> Platform {
        self.input.platform
    }

    /// Surface this session targets.
    pub fn surface(&self) -> Surface {
        self.input.surface
    }

    /// Intended audience, if stated.
    pub fn audience(&self) -> Option<&'a str> {
        self.input.audience
    }

    /// Goal in the creator's words.
    pub fn goal(&self) -> &'a str {
        self.input.goal
    }

    /// Primary metric.
    pub fn metric(&self) -> Metric {
        self.input.metric
    }

    /// Revision of the metric definition.
    pub fn definition_revision(&self) -> u32 {
        self.input.definition_revision
    }

    /// Episode scope.
    pub fn scope(&self) -> Scope<'a> {
        self.input.scope
    }

    /// Target playback size, if stated.
    pub fn playback_size(&self) -> Option<PlaybackSize> {
        self.input.playback_size
    }

    /// Target device, if stated.
    pub fn device(&self) -> Option<Device> {
        self.input.device
    }

    /// Style, if stated.
    pub fn style(&self) -> Option<&'a str> {
        self.input.style
    }

    /// Content that must stay.
    pub fn required(&self) -> &'a [&'a str] {
        self.input.required
    }

    /// Content that must not change.
    pub fn prohibited(&self) -> &'a [&'a str] {
        self.input.prohibited
    }

    /// Professional guidance.
    pub fn professional(&self) -> &'a [&'a str] {
        self.input.professional
    }

    /// Personal preferences.
    pub fn personal_preferences(&self) -> &'a [&'a str] {
        self.input.personal_preferences
    }

    /// Whether the primary metric can be evaluated for this session.
    pub fn metric_eligible(&self) -> bool {
        let input = &self.input;
        let supported = matches!(
            input.metric,
            Metric::Replies | Metric::Reposts | Metric::Shares
        ) && input.platform == Platform::Threads
            && input.surface == Surface::SingleVideo
            && input.definition_revision == 1;
        supported
            && self.audience_identified()
            && self.scope_identified()
            && (input.metric != Metric::Shares || self.measured_shares().is_some())
    }

    /// Context that still has to be confirmed before the profile is usable.
    pub fn needs_confirmation(&self) -> Confirmation {
        Confirmation {
            audience: !self.audience_identified(),
            scope: !self.scope_identified(),
            metric: !self.metric_eligible(),
            guidance: !self.guidance_applicable(),
        }
    }

    /// The source identifier of the guidance, for tracing.
    pub fn guidance_source(&self) -> Option<&'a str> {
        self.input.guidance?.source
    }

    /// Whether the public guidance applies to this session.
    pub fn guidance_applicable(&self) -> bool {
        let input = &self.input;
        let Some(guidance) = input.guidance else {
            return false;
        };
        guidance.kind == SourceKind::Official
            && guidance
                .source
                .is_some_and(|source| !source.trim().is_empty())
            && guidance.revision.is_some_and(|revision| revision != 0)
            && same_platform(guidance.platform, input.platform)
            && same_surface(guidance.surface, input.surface)
            && match (
                guidance.valid_from,
                guidance.valid_until,
                guidance.evaluation_day,
            ) {
                (Some(from), Some(until), Some(day)) => from <= day && day <= until,
                _ => false,
            }
    }

    fn audience_identified(&self) -> bool {
        self.input
            .audience
            .is_some_and(|audience| !audience.trim().is_empty())
    }

    fn scope_identified(&self) -> bool {
        match self.input.scope {
            Scope::WholeVideo => true,
            Scope::Segment(name) => !name.trim().is_empty(),
        }
    }
}

/// Missing context, separate from a value that is merely unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confirmation {
    /// No audience was stated.
    pub audience: bool,
    /// A named scope has an empty name.
    pub scope: bool,
    /// The requested measurement cannot be evaluated in this context.
    pub metric: bool,
    /// Guidance is missing, mismatched or expired.
    pub guidance: bool,
}

impl Confirmation {
    /// Whether anything needs confirmation.
    pub fn any(&self) -> bool {
        self.audience || self.scope || self.metric || self.guidance
    }
}

/// Two values match only when they are the same identified value. `Other`
/// carries no identity, so it never matches another `Other`.
fn same_platform(a: Platform, b: Platform) -> bool {
    a == b && a != Platform::Other
}

/// See [`same_platform`]; `Other` surfaces are never identified.
fn same_surface(a: Surface, b: Surface) -> bool {
    a == b && a != Surface::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guidance<'a>() -> Guidance<'a> {
        Guidance {
            source: Some("threads-insights"),
            revision: Some(1),
            kind: SourceKind::Official,
            platform: Platform::Threads,
            surface: Surface::SingleVideo,
            valid_from: Some(Day(100)),
            valid_until: Some(Day(200)),
            evaluation_day: Some(Day(150)),
        }
    }

    fn base<'a>() -> Input<'a> {
        Input {
            platform: Platform::Threads,
            surface: Surface::SingleVideo,
            audience: Some("novice phone viewers"),
            goal: "understand the tutorial",
            metric: Metric::Replies,
            definition_revision: 1,
            scope: Scope::WholeVideo,
            playback_size: Some(PlaybackSize {
                width: 1080,
                height: 1920,
            }),
            device: Some(Device::Phone),
            style: None,
            pace_up: false,
            lock_timing: false,
            reduce_motion: false,
            required: &[],
            prohibited: &[],
            professional: &[],
            personal_preferences: &[],
            shares: None,
            shares_verified: false,
            guidance: Some(guidance()),
        }
    }

    // spectra-scenario: editing-profiles / Explicit intents and locks are preserved
    #[test]
    fn keeps_explicit_intents_and_locks() {
        let p = profile(Input {
            pace_up: true,
            lock_timing: true,
            reduce_motion: false,
            ..base()
        });
        assert!(p.pace_up());
        assert!(p.lock_timing());
        assert!(!p.reduce_motion());
        assert_eq!(p.measured_shares(), None);
    }

    // spectra-scenario: editing-profiles / Independent pace and motion intents are both kept
    #[test]
    fn keeps_independent_pace_and_motion() {
        let p = profile(Input {
            pace_up: true,
            reduce_motion: true,
            ..base()
        });
        assert!(p.pace_up());
        assert!(p.reduce_motion());
    }

    // spectra-scenario: editing-profiles / Switching episodes does not inherit the previous profile
    #[test]
    fn does_not_inherit_between_episodes() {
        let first = profile(Input {
            pace_up: true,
            shares: Some(12),
            shares_verified: true,
            ..base()
        });
        let second = profile(Input {
            pace_up: false,
            reduce_motion: true,
            shares: None,
            shares_verified: false,
            ..base()
        });
        assert_eq!(first.measured_shares(), Some(12));
        assert_eq!(second.measured_shares(), None);
        assert!(!second.pace_up());
        assert!(second.reduce_motion());
        assert!(first.pace_up());
    }

    // spectra-scenario: editing-profiles / Unverified shares are dropped
    #[test]
    fn drops_unverified_shares() {
        let p = profile(Input {
            shares: Some(7),
            shares_verified: false,
            ..base()
        });
        assert_eq!(p.measured_shares(), None);
    }

    // spectra-scenario: editing-profiles / Missing shares stay unknown
    #[test]
    fn keeps_missing_shares_unknown() {
        let p = profile(Input {
            shares: None,
            shares_verified: true,
            ..base()
        });
        assert_eq!(p.measured_shares(), None);
    }

    // spectra-scenario: editing-profiles / A verified zero is an observation
    #[test]
    fn keeps_verified_zero() {
        let p = profile(Input {
            metric: Metric::Shares,
            shares: Some(0),
            shares_verified: true,
            ..base()
        });
        assert_eq!(p.measured_shares(), Some(0));
        assert!(p.metric_eligible());
    }

    // spectra-scenario: editing-profiles / A verified zero is an observation / shares normalization
    #[test]
    fn normalizes_every_share_row() {
        let rows = [
            (Some(0), true, Some(0)),
            (Some(7), true, Some(7)),
            (Some(0), false, None),
            (Some(7), false, None),
            (None, true, None),
        ];
        for (shares, verified, expected) in rows {
            let p = profile(Input {
                shares,
                shares_verified: verified,
                ..base()
            });
            assert_eq!(
                p.measured_shares(),
                expected,
                "shares {shares:?}, verified {verified}"
            );
        }
    }

    // spectra-scenario: editing-profiles / Scoped faster tutorial
    #[test]
    fn keeps_scoped_brief() {
        let p = profile(Input {
            scope: Scope::Segment("00:32-00:44"),
            playback_size: Some(PlaybackSize {
                width: 1080,
                height: 1920,
            }),
            device: Some(Device::Phone),
            style: Some("fashionable"),
            pace_up: true,
            lock_timing: true,
            reduce_motion: true,
            required: &["the only result"],
            prohibited: &["protected identity"],
            professional: &["explain operations in order"],
            personal_preferences: &["warm colors"],
            shares: Some(4),
            shares_verified: true,
            ..base()
        });
        assert_eq!(p.platform(), Platform::Threads);
        assert_eq!(p.surface(), Surface::SingleVideo);
        assert_eq!(p.audience(), Some("novice phone viewers"));
        assert_eq!(p.goal(), "understand the tutorial");
        assert_eq!(p.metric(), Metric::Replies);
        assert_eq!(p.definition_revision(), 1);
        assert_eq!(p.scope(), Scope::Segment("00:32-00:44"));
        assert_eq!(
            p.playback_size(),
            Some(PlaybackSize {
                width: 1080,
                height: 1920
            })
        );
        assert_eq!(p.device(), Some(Device::Phone));
        assert_eq!(p.style(), Some("fashionable"));
        assert!(p.pace_up());
        assert!(p.lock_timing());
        assert!(p.reduce_motion());
        assert_eq!(p.required(), &["the only result"]);
        assert_eq!(p.prohibited(), &["protected identity"]);
        assert_eq!(p.professional(), &["explain operations in order"]);
        assert_eq!(p.personal_preferences(), &["warm colors"]);
        assert_eq!(p.measured_shares(), Some(4));
        assert!(p.metric_eligible());
        assert!(!p.needs_confirmation().any());

        let other_episode = profile(base());
        assert_eq!(other_episode.style(), None);
    }

    // spectra-scenario: editing-profiles / Scoped faster tutorial
    #[test]
    fn keeps_playback_dimensions() {
        let wide = PlaybackSize {
            width: 1080,
            height: 1920,
        };
        let small = PlaybackSize {
            width: 720,
            height: 1280,
        };
        for size in [wide, small] {
            let p = profile(Input {
                playback_size: Some(size),
                ..base()
            });
            assert_eq!(p.playback_size(), Some(size));
        }
        assert_ne!(
            profile(Input {
                playback_size: Some(wide),
                ..base()
            })
            .playback_size(),
            profile(Input {
                playback_size: Some(small),
                ..base()
            })
            .playback_size()
        );
    }

    // spectra-scenario: editing-profiles / Scoped faster tutorial
    #[test]
    fn keeps_dynamic_text() {
        let audience = String::from("novice phone viewers");
        let scope = format!("00:32-{}", 44);
        let style = String::from("fashionable");
        let required = String::from("the only result");
        let prohibited = String::from("protected identity");
        let required_items = [required.as_str()];
        let prohibited_items = [prohibited.as_str()];
        let p = profile(Input {
            audience: Some(audience.as_str()),
            scope: Scope::Segment(scope.as_str()),
            style: Some(style.as_str()),
            required: &required_items,
            prohibited: &prohibited_items,
            ..base()
        });
        assert_eq!(p.audience(), Some("novice phone viewers"));
        assert_eq!(p.scope(), Scope::Segment("00:32-44"));
        assert_eq!(p.style(), Some("fashionable"));
        assert_eq!(p.required(), &["the only result"]);
        assert_eq!(p.prohibited(), &["protected identity"]);
    }

    // spectra-scenario: editing-profiles / Unsupported metrics are not viewing evidence
    #[test]
    fn rejects_unsupported_metrics() {
        assert!(
            profile(Input {
                metric: Metric::Replies,
                ..base()
            })
            .metric_eligible()
        );
        assert!(
            profile(Input {
                metric: Metric::Reposts,
                ..base()
            })
            .metric_eligible()
        );
        let shares = profile(Input {
            metric: Metric::Shares,
            shares: Some(3),
            shares_verified: true,
            ..base()
        });
        assert!(shares.metric_eligible());
        assert_eq!(shares.measured_shares(), Some(3));

        for (name, input) in [
            (
                "shares without a verified value",
                Input {
                    metric: Metric::Shares,
                    ..base()
                },
            ),
            (
                "impressions as effective views",
                Input {
                    metric: Metric::Impressions,
                    ..base()
                },
            ),
            (
                "unsupported completion rate",
                Input {
                    metric: Metric::CompletionRate,
                    ..base()
                },
            ),
        ] {
            let p = profile(input);
            assert!(!p.metric_eligible(), "{name}");
            assert_eq!(p.measured_shares(), None, "{name}");
        }

        for (name, input) in [
            (
                "other platform",
                Input {
                    platform: Platform::Other,
                    shares: Some(3),
                    shares_verified: true,
                    ..base()
                },
            ),
            (
                "other surface",
                Input {
                    surface: Surface::Other,
                    shares: Some(3),
                    shares_verified: true,
                    ..base()
                },
            ),
            (
                "other definition revision",
                Input {
                    definition_revision: 2,
                    shares: Some(3),
                    shares_verified: true,
                    ..base()
                },
            ),
        ] {
            let p = profile(input);
            assert!(!p.metric_eligible(), "{name}");
            assert_eq!(p.measured_shares(), None, "{name}");
        }

        let missing_audience = profile(Input {
            audience: None,
            ..base()
        });
        assert_eq!(missing_audience.audience(), None);
        assert!(!missing_audience.metric_eligible());
        assert!(missing_audience.needs_confirmation().audience);

        let empty_scope = profile(Input {
            scope: Scope::Segment(""),
            ..base()
        });
        assert_eq!(empty_scope.scope(), Scope::Segment(""));
        assert!(!empty_scope.metric_eligible());
        assert!(empty_scope.needs_confirmation().scope);

        let no_device = profile(Input {
            device: None,
            playback_size: None,
            ..base()
        });
        assert_eq!(no_device.device(), None);
        assert_eq!(no_device.playback_size(), None);
        assert!(no_device.metric_eligible());
    }

    #[test]
    fn eligible_guidance_cannot_clear_an_unsupported_goal() {
        let p = profile(Input {
            metric: Metric::CompletionRate,
            ..base()
        });
        assert!(p.guidance_applicable());
        assert!(!p.metric_eligible());
        assert!(p.needs_confirmation().any());
        assert!(p.needs_confirmation().metric);
    }

    #[test]
    fn absent_guidance_needs_no_invented_source_or_platform() {
        let p = profile(Input {
            guidance: None,
            ..base()
        });
        assert_eq!(p.guidance_source(), None);
        assert!(p.needs_confirmation().guidance);
        assert!(p.metric_eligible());
    }

    // spectra-scenario: editing-profiles / A popular tip is not a platform rule
    #[test]
    fn checks_guidance_boundaries() {
        let at = |evaluation_day: Day| {
            profile(Input {
                guidance: Some(Guidance {
                    evaluation_day: Some(evaluation_day),
                    ..guidance()
                }),
                ..base()
            })
        };
        assert!(at(Day(100)).guidance_applicable());
        assert!(at(Day(200)).guidance_applicable());

        for (name, guidance) in [
            (
                "missing source",
                Guidance {
                    source: None,
                    ..guidance()
                },
            ),
            (
                "blank source",
                Guidance {
                    source: Some("   "),
                    ..guidance()
                },
            ),
            (
                "missing revision",
                Guidance {
                    revision: None,
                    ..guidance()
                },
            ),
            (
                "zero revision",
                Guidance {
                    revision: Some(0),
                    ..guidance()
                },
            ),
            (
                "missing valid from",
                Guidance {
                    valid_from: None,
                    ..guidance()
                },
            ),
            (
                "missing valid until",
                Guidance {
                    valid_until: None,
                    ..guidance()
                },
            ),
            (
                "missing evaluation day",
                Guidance {
                    evaluation_day: None,
                    ..guidance()
                },
            ),
            (
                "reversed dates",
                Guidance {
                    valid_from: Some(Day(200)),
                    valid_until: Some(Day(100)),
                    ..guidance()
                },
            ),
            (
                "future",
                Guidance {
                    evaluation_day: Some(Day(99)),
                    ..guidance()
                },
            ),
            (
                "expired",
                Guidance {
                    evaluation_day: Some(Day(201)),
                    ..guidance()
                },
            ),
            (
                "mismatched platform",
                Guidance {
                    platform: Platform::Other,
                    ..guidance()
                },
            ),
            (
                "mismatched surface",
                Guidance {
                    surface: Surface::Other,
                    ..guidance()
                },
            ),
            (
                "hypothesis",
                Guidance {
                    kind: SourceKind::Assumption,
                    ..guidance()
                },
            ),
            (
                "account observation",
                Guidance {
                    kind: SourceKind::AccountObservation,
                    ..guidance()
                },
            ),
        ] {
            let p = profile(Input {
                guidance: Some(guidance),
                prohibited: &["do not change the only result"],
                lock_timing: true,
                ..base()
            });
            assert!(!p.guidance_applicable(), "{name}");
            assert!(p.needs_confirmation().guidance, "{name}");
            assert_eq!(p.prohibited(), &["do not change the only result"], "{name}");
            assert!(p.lock_timing(), "{name}");
        }

        for (name, platform, surface) in [
            (
                "other platform is not identified",
                Platform::Other,
                Surface::SingleVideo,
            ),
            (
                "other surface is not identified",
                Platform::Threads,
                Surface::Other,
            ),
        ] {
            let p = profile(Input {
                platform,
                surface,
                guidance: Some(Guidance {
                    platform,
                    surface,
                    ..guidance()
                }),
                ..base()
            });
            assert!(!p.guidance_applicable(), "{name}");
            assert!(p.needs_confirmation().guidance, "{name}");
        }

        let expired = profile(Input {
            guidance: Some(Guidance {
                evaluation_day: Some(Day(201)),
                ..guidance()
            }),
            ..base()
        });
        assert_eq!(expired.guidance_source(), Some("threads-insights"));
        assert!(!profile(base()).needs_confirmation().guidance);
    }
}
