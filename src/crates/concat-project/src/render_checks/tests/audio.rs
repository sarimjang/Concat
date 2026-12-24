use super::*;
const PCM: [i16; 12] = [0, 0, 0, 0, 17, 73, 1, 2, 3, 0, 0, 0];
fn track() -> AudioPlan<'static> {
    AudioPlan {
        reference: &PCM,
        rate: 40,
        cues: &[1],
        window: 3,
        lufs: (-22., -14.),
        ceiling: -1.,
    }
}
fn render<'a>(id: &'a str, pcm: &'a [i16]) -> Output<'a> {
    Output {
        id,
        sound: Some(Sound {
            pcm: Some((pcm, 40)),
            origin: Some(0),
            meter: Some(Meter {
                id,
                lufs: Some(-18.),
                dbtp: Some(-2.),
            }),
        }),
        ..output(3)
    }
}
fn check(o: Output<'_>) -> Report {
    let frames = vec![Expected::default(); 3];
    let p = Plan {
        audio: Some(track()),
        ..plan(&frames)
    };
    inspect(&p, &evidence(3, |_| {}), &o, (0..3).map(good))
}
// spectra-scenario: render-diagnostics / Compare two versions without trusting their edit commands
#[test]
fn two_versions_use_the_same_cut_and_caption_witnesses() {
    let a = solid(2, 1, 60);
    let b = solid(2, 1, 180);
    let roles = [Role::BeforeCut, Role::AfterCut, Role::Caption];
    let frames: Vec<_> = roles
        .iter()
        .enumerate()
        .map(|(i, &role)| Expected {
            patches: vec![Patch {
                role,
                rect: [2, 2, 4, 3],
                image: if i == 0 { &a } else { &b },
            }],
            ..Default::default()
        })
        .collect();
    let p = Plan {
        audio: Some(track()),
        ..plan(&frames)
    };
    let s = evidence(3, |e| e.retimed = true);
    for (id, values) in [
        ("a", [60, 180, 180]),
        ("b", [60, 180, 180]),
        ("drift", [60, 60, 60]),
    ] {
        let r = inspect(
            &p,
            &s,
            &render(id, &PCM),
            values
                .into_iter()
                .enumerate()
                .map(|(i, v)| pair(i, solid(16, 9, v))),
        );
        assert_eq!(r.id, id);
        if id == "drift" {
            has(&r, Lane::Output, Some(1), Region(Role::AfterCut), Failed);
            has(&r, Lane::Output, Some(2), Region(Role::Caption), Failed);
        } else {
            assert_eq!(r.status(), Matched, "{r:?}");
        }
        let m = r.audio.unwrap();
        assert_eq!(m.lag, [(1, 0)]);
        assert_eq!(
            (m.samples, m.lufs, m.dbtp),
            (Some(12), Some(-18.), Some(-2.))
        );
        assert!(!m.listening_reviewed());
    }
}
// spectra-scenario: render-diagnostics / Compare two versions without trusting their edit commands
#[test]
fn locate_sample_drift_including_container_start() {
    for shift in [-2_i64, 2] {
        let mut pcm = PCM;
        pcm.rotate_right(shift.rem_euclid(12) as usize);
        let r = check(render("shift", &pcm));
        let first = if shift < 0 { 2 } else { 4 };
        has(&r, Lane::Output, None, Samples(first), Failed);
        has(&r, Lane::Output, Some(1), Sync, Failed);
        let a = r.audio.unwrap();
        assert_eq!(a.first_difference, Some(first));
        assert_eq!(a.lag, [(1, shift)]);
    }
    let mut o = render("late", &PCM);
    o.sound.as_mut().unwrap().origin = Some(7);
    let r = check(o);
    has(&r, Lane::Output, Some(1), Sync, Failed);
    assert_eq!(r.audio.unwrap().lag, [(1, 7)]);
    let r = check(render("short", &PCM[..10]));
    has(&r, Lane::Output, None, Soundtrack, Failed);
    has(&r, Lane::Output, None, Samples(10), Failed);
}
// spectra-scenario: render-diagnostics / Unknown sound is not silence
#[test]
fn unavailable_signal_and_foreign_meter_do_not_pass() {
    let r = check(output(3));
    for c in [Soundtrack, Loudness, TruePeak] {
        has(&r, Lane::Output, None, c, Unchecked);
    }
    assert_eq!(r.status(), Unchecked);
    for meter in [
        None,
        Some(Meter {
            id: "other",
            lufs: Some(-18.),
            dbtp: Some(-2.),
        }),
        Some(Meter {
            id: "a",
            lufs: Some(f64::NAN),
            dbtp: Some(f64::INFINITY),
        }),
    ] {
        let mut o = render("a", &PCM);
        o.sound.as_mut().unwrap().meter = meter;
        let r = check(o);
        assert_eq!(r.status(), Unchecked);
        let a = r.audio.unwrap();
        assert_eq!((a.lufs, a.dbtp), (None, None));
    }
    let mut o = render("loud", &PCM);
    o.sound.as_mut().unwrap().meter = Some(Meter {
        id: "loud",
        lufs: Some(-10.),
        dbtp: Some(0.),
    });
    let r = check(o);
    for c in [Loudness, TruePeak] {
        has(&r, Lane::Output, None, c, Failed);
    }
    assert_eq!(r.audio.unwrap().dbtp, Some(0.));
    let mut repeated = PCM;
    repeated[..3].copy_from_slice(&PCM[4..7]);
    for pcm in [&repeated, &[0; 12]] {
        let r = check(render("ambiguous", pcm));
        has(&r, Lane::Output, Some(1), Sync, Unchecked);
        assert!(r.audio.unwrap().lag.is_empty());
    }
    let mut o = render("clock", &PCM);
    o.sound.as_mut().unwrap().origin = None;
    let r = check(o);
    has(&r, Lane::Output, Some(1), Sync, Unchecked);
    assert_eq!(r.status(), Unchecked);
}
