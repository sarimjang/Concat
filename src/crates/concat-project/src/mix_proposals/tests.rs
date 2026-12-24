use super::*;

use crate::video_evidence::{
    EvidenceSpan, SignalFlags, SourceSpan, TickRange, TimeSpan, Visibility,
};

fn signals(channels: Vec<Option<bool>>) -> SignalFlags {
    SignalFlags {
        channel_speech: channels,
        weak_transient: false,
        update: false,
        deliberate_pause: false,
        running: false,
        action: false,
        reading: false,
        consent: false,
        first_result: false,
        sensitive: false,
    }
}

fn span(start: f64, end: f64, channels: Vec<Option<bool>>) -> EvidenceSpan {
    EvidenceSpan {
        version: CURRENT,
        range: TickRange { start: 0, end: 1 },
        retimed: false,
        transcript_refs: Vec::new(),
        ui_refs: Vec::new(),
        occurrence: "c".to_string(),
        source: Some(SourceSpan {
            media: "m".to_string(),
            start,
            end,
        }),
        timeline: Some(TimeSpan { start, end }),
        visibility: Visibility::Visible,
        signals: signals(channels),
    }
}

fn index(spans: Vec<EvidenceSpan>) -> VideoEvidenceIndex {
    let mut index = VideoEvidenceIndex::new(CURRENT, spans.len() as u32);
    for (tick, mut span) in spans.into_iter().enumerate() {
        span.range = TickRange {
            start: tick as u32,
            end: tick as u32 + 1,
        };
        index.push(span).expect("a span");
    }
    index
}

fn track<'a>(id: &'a str, part: Part, rights: Option<&'a str>) -> Track<'a> {
    Track {
        id,
        part,
        source: Some("file.wav"),
        rights,
        span: (0.0, 10.0),
    }
}

fn request<'a>(index: &'a VideoEvidenceIndex, tracks: &'a [Track<'a>]) -> Request<'a> {
    Request {
        version: CURRENT,
        index,
        tracks,
        mixed: false,
        cues: &[],
        duck: Duck {
            target: Part::Music,
            gain_db: -12.0,
            attack: 0.2,
            release: 0.3,
            floor_db: -18.0,
            fade: 0.1,
        },
        loudness: (-16.0, -14.0),
        ceiling: -1.0,
        meter: None,
        artifact: "a",
    }
}

fn duck_of(result: &MixProposals) -> &Proposal {
    result
        .proposals
        .iter()
        .find(|proposal| matches!(proposal, Proposal::Duck { .. }))
        .expect("a duck")
}

// spectra-scenario: mix-proposals / Pure narration has no music to duck
#[test]
fn pure_narration_has_no_music_gain() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("voice", Part::Speech, Some("own"))];
    let result = plan(request(&evidence, &tracks)).expect("plans");
    assert!(
        !result
            .proposals
            .iter()
            .any(|proposal| matches!(proposal, Proposal::Duck { .. }))
    );
}

// spectra-scenario: mix-proposals / Ducking leaves the speech samples unchanged
#[test]
fn ducking_leaves_speech_samples_unchanged() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("music", Part::Music, Some("licensed"))];
    let result = plan(request(&evidence, &tracks)).expect("plans");
    let duck = duck_of(&result);
    let Proposal::Duck { fade, .. } = duck else {
        panic!("a duck proposal");
    };
    assert_eq!(*fade, 0.1, "the declared fade is part of the proposal");
    for tenth in 20..=40 {
        let at = f64::from(tenth) / 10.0;
        assert_eq!(gain_at(duck, Part::Speech, at), 1.0, "speech at {at}");
    }
    assert!(
        gain_at(duck, Part::Music, 3.0) < 1.0,
        "music ducks under speech"
    );
    assert!(
        gain_at(duck, Part::Music, 1.9) < 1.0,
        "the gain falls before 2"
    );
    assert!(
        gain_at(duck, Part::Music, 4.1) > gain_at(duck, Part::Music, 3.0),
        "the gain returns after 4"
    );
    let target = 10f64.powf(-12.0 / 20.0);
    assert!(
        (gain_at(duck, Part::Music, 3.0) - target).abs() < 1e-12,
        "the full duck reaches the declared gain, not just the floor"
    );
    for tenth in 15..=46 {
        let at = f64::from(tenth) / 10.0;
        assert!(
            gain_at(duck, Part::Music, at) >= 10f64.powf(-18.0 / 20.0),
            "never below the declared floor at {at}"
        );
    }
    // The two ramps are the declared attack and release, not one symmetric fade.
    let half_in = 1.0 + 0.5 * (target - 1.0);
    assert!((gain_at(duck, Part::Music, 1.8 + 0.1) - half_in).abs() < 1e-12);
    let late = gain_at(duck, Part::Music, 4.3 - 0.15);
    assert!((late - (1.0 + 0.5 * (target - 1.0))).abs() < 1e-12);
}

// spectra-scenario: mix-proposals / A mixed track is a limitation
#[test]
fn a_mixed_track_is_a_limitation() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("mix", Part::Music, Some("licensed"))];
    let mut asked = request(&evidence, &tracks);
    asked.mixed = true;
    let result = plan(asked).expect("plans");
    assert!(result.limitations.contains(&Limited::MixedTrack));
    assert!(
        !result
            .proposals
            .iter()
            .any(|proposal| matches!(proposal, Proposal::Duck { .. }))
    );
}

// spectra-scenario: mix-proposals / Music with no rights is refused
#[test]
fn music_without_rights_is_refused() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("music", Part::Music, None)];
    assert_eq!(
        plan(request(&evidence, &tracks)),
        Err(Refusal::MusicWithoutRights)
    );
    let tracks = [track("music", Part::Music, Some("   "))];
    assert_eq!(
        plan(request(&evidence, &tracks)),
        Err(Refusal::MusicWithoutRights),
        "a blank rights basis is not a licence"
    );
}

#[test]
fn a_duck_on_speech_is_refused() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("music", Part::Music, Some("licensed"))];
    let mut asked = request(&evidence, &tracks);
    asked.duck.target = Part::Speech;
    assert_eq!(plan(asked), Err(Refusal::SpeechDucked));
    asked.duck.target = Part::Effect;
    assert_eq!(plan(asked), Err(Refusal::DuckTarget(Part::Effect)));
}

#[test]
fn no_audio_evidence_is_refused() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    assert_eq!(plan(request(&evidence, &[])), Err(Refusal::NoAudio));
}

#[test]
fn an_unknown_channel_is_incomplete_not_silent() {
    let evidence = index(vec![span(2.0, 4.0, vec![None])]);
    let tracks = [track("music", Part::Music, Some("licensed"))];
    let result = plan(request(&evidence, &tracks)).expect("plans");
    assert!(result.limitations.contains(&Limited::IncompleteSpeech));
    assert!(
        !result
            .proposals
            .iter()
            .any(|proposal| matches!(proposal, Proposal::Duck { .. }))
    );
}

// spectra-scenario: mix-proposals / A cue one frame off names the place
#[test]
fn a_cue_one_frame_off_names_the_place() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let cues = [Cue {
        event: 5.0,
        cue: 5.1,
        kind: CueKind::Operation,
        confidence: 0.9,
    }];
    let mut asked = request(&evidence, &tracks);
    asked.cues = &cues;
    let result = plan(asked).expect("plans");
    let Proposal::Cue {
        kind,
        event,
        cue,
        offset,
        ..
    } = result.proposals[0]
    else {
        panic!("not a cue: {:?}", result.proposals);
    };
    assert_eq!(kind, CueKind::Operation);
    assert_eq!((event, cue), (5.0, 5.1));
    assert!((offset - 0.1).abs() < 1e-9, "{offset}");
}

// spectra-scenario: mix-proposals / No measurement is unmeasured
#[test]
fn no_measurement_is_unmeasured() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let result = plan(request(&evidence, &tracks)).expect("plans");
    assert_eq!(result.loudness, Measured::Unmeasured);
    assert_eq!(result.peak, Measured::Unmeasured);
    assert!(result.limitations.contains(&Limited::MissingMeasurement));
}

// spectra-scenario: mix-proposals / A foreign meter is not adopted
#[test]
fn a_foreign_meter_is_not_adopted() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let mut asked = request(&evidence, &tracks);
    asked.meter = Some(Meter {
        id: "other",
        lufs: Some(-15.0),
        dbtp: Some(-2.0),
    });
    let result = plan(asked).expect("plans");
    assert_eq!(result.loudness, Measured::Unmeasured);
    assert_eq!(result.peak, Measured::Unmeasured);
    assert!(result.limitations.contains(&Limited::ForeignMeter));
}

#[test]
fn a_measured_value_within_the_range_is_reported() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let mut asked = request(&evidence, &tracks);
    asked.meter = Some(Meter {
        id: "a",
        lufs: Some(-15.0),
        dbtp: Some(-2.0),
    });
    let result = plan(asked).expect("plans");
    assert_eq!(result.loudness, Measured::Within(-15.0));
    assert_eq!(result.peak, Measured::Within(-2.0));
}

#[test]
fn loudness_outside_the_range_is_refused() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let mut asked = request(&evidence, &tracks);
    asked.meter = Some(Meter {
        id: "a",
        lufs: Some(-10.0),
        dbtp: Some(-3.0),
    });
    assert_eq!(plan(asked), Err(Refusal::OutOfRange { lufs: -10.0 }));
}

// spectra-scenario: mix-proposals / Above the ceiling is refused
#[test]
fn above_the_ceiling_is_refused() {
    let evidence = index(vec![]);
    let tracks = [track("sfx", Part::Effect, Some("own"))];
    let mut asked = request(&evidence, &tracks);
    asked.meter = Some(Meter {
        id: "a",
        lufs: Some(-15.0),
        dbtp: Some(0.0),
    });
    assert_eq!(plan(asked), Err(Refusal::AboveCeiling { dbtp: 0.0 }));
}

// spectra-scenario: mix-proposals / A replay is the same
#[test]
fn a_replay_is_the_same() {
    let evidence = index(vec![
        span(2.0, 4.0, vec![Some(true)]),
        span(6.0, 7.0, vec![Some(true)]),
    ]);
    let tracks = [track("music", Part::Music, Some("licensed"))];
    let asked = request(&evidence, &tracks);
    assert_eq!(plan(asked), plan(asked));
}

#[test]
fn a_changed_version_is_refused() {
    let evidence = index(vec![span(2.0, 4.0, vec![Some(true)])]);
    let tracks = [track("music", Part::Music, Some("licensed"))];
    let mut asked = request(&evidence, &tracks);
    asked.version = CURRENT - 1;
    assert_eq!(
        plan(asked),
        Err(Refusal::Version {
            expected: CURRENT,
            found: CURRENT - 1
        })
    );
}
