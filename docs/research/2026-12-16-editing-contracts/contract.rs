//! Standalone research slice. Synthetic observations only, no timeline writes.
mod beat;
mod evidence;
mod profile;
mod rules;

#[cfg(test)]
mod integration {
    use super::{
        beat::detect,
        evidence::{summarize, Sample},
        profile::profile,
        rules::*,
    };

    fn quiet_run() -> Vec<Sample> {
        (0..4)
            .map(|tick| Sample {
                tick,
                version: 7,
                speech: Some(false),
                running: true,
                action: false,
                update: false,
                consent: false,
                sensitive: false,
            })
            .collect()
    }

    #[test]
    fn same_silence_different_editorial_decisions() {
        let intent = profile(true, false, false, None, false);
        for (case, expected) in [
            ("wait", Decision::ConsiderSpeed),
            ("typing", Decision::Keep(Action)),
            ("first result", Decision::Keep(Update)),
            ("consent", Decision::Keep(Consent)),
            ("speech", Decision::Keep(Speech)),
            ("no audio coverage", Decision::Keep(Incomplete)),
            ("missing interval", Decision::Keep(Incomplete)),
            ("different source", Decision::Keep(Incomplete)),
            ("unknown pause", Decision::Keep(NotRunning)),
            ("privacy", Decision::Stop),
        ] {
            let mut samples = quiet_run();
            match case {
                "typing" => samples[1].action = true,
                "first result" => samples[3].update = true,
                "consent" => samples[1].consent = true,
                "speech" => samples[2].speech = Some(true),
                "no audio coverage" => samples[1].speech = None,
                "missing interval" => {
                    samples.remove(1);
                }
                "different source" => samples[0].version = 8,
                "unknown pause" => samples[0].running = false,
                "privacy" => samples[1].sensitive = true,
                _ => (),
            }
            let facts = summarize(&samples, 7, 4);
            let report = evaluate(&intent, &facts, &[], Active(1));
            assert_eq!(report.decision, expected, "{case}");
            assert_eq!(report, evaluate(&intent, &facts, &[], Active(1)));
            println!("{case}: {report:?}");
        }
    }

    #[test]
    fn verified_shares_do_not_override_locks_or_invent_intent() {
        let facts = summarize(&quiet_run(), 7, 4);
        for (faster, lock, expected) in [(true, true, Locked), (false, false, NoRequest)] {
            for shares in [None, Some(0), Some(1000)] {
                let intent = profile(faster, lock, true, shares, true);
                assert_eq!(
                    evaluate(&intent, &facts, &[], Active(1)).decision,
                    Decision::Keep(expected)
                );
            }
        }
    }

    #[test]
    fn strong_beats_never_justify_cutting_the_only_result() {
        let mut pcm = vec![0; 4000];
        for i in 0..8 {
            pcm[125 + 500 * i] = if i % 2 == 0 { 24000 } else { 12000 };
        }
        let beats = detect(&pcm, 1000);
        assert_eq!(
            beats
                .iter()
                .map(|b| (b.sample, b.strong))
                .collect::<Vec<_>>(),
            (0..8)
                .map(|i| (125 + 500 * i, i % 2 == 0))
                .collect::<Vec<_>>()
        );
        let mut samples = quiet_run();
        let intent = profile(true, false, false, None, false);
        let wait = evaluate(&intent, &summarize(&samples, 7, 4), &beats, Active(1));
        assert_eq!(wait.decision, Decision::ConsiderSpeed);
        assert_eq!(wait.beat_advice, BeatAdvice::Optional);
        samples[3].update = true;
        let with_music = evaluate(&intent, &summarize(&samples, 7, 4), &beats, Active(1));
        assert_eq!(with_music.decision, Decision::Keep(Update));
        assert_eq!(with_music.beat_advice, BeatAdvice::Reject);
        let without_music = evaluate(
            &intent,
            &summarize(&samples, 7, 4),
            &detect(&[0; 4000], 1000),
            Active(1),
        );
        assert_eq!(without_music.decision, with_music.decision);
        assert_eq!(without_music.beat_advice, BeatAdvice::Absent);
    }

    #[test]
    fn withdrawn_or_unknown_rule_cannot_authorize_a_candidate() {
        let intent = profile(true, false, false, Some(0), false);
        let facts = summarize(&quiet_run(), 7, 4);
        for policy in [Withdrawn(1), Active(2)] {
            assert_eq!(
                evaluate(&intent, &facts, &[], policy).decision,
                Decision::Keep(UnavailableRule)
            );
        }
    }

    #[test]
    fn privacy_precedes_locks_withdrawal_and_missing_evidence() {
        let mut samples = quiet_run();
        samples[0].sensitive = true;
        samples[2].speech = None;
        let intent = profile(true, true, false, None, false);
        let report = evaluate(&intent, &summarize(&samples, 7, 4), &[], Withdrawn(1));
        assert_eq!(report.decision, Decision::Stop);
    }
}
