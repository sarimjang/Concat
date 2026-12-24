use super::*;

use crate::Editor;

fn request<'a>(instruments: &'a [Instrument]) -> Request<'a> {
    Request {
        version: CURRENT,
        seed: 19,
        tempo_bpm: 120.0,
        beats_per_bar: 4,
        bars: 2,
        steps_per_beat: 1,
        sample_rate: 8000,
        channels: 1,
        instruments,
        level: 0.5,
        external_sample: None,
    }
}

fn peak_of(pcm: &[u8]) -> f64 {
    let mut peak = 0i32;
    for pair in pcm.as_chunks::<2>().0 {
        let sample = i16::from_le_bytes([pair[0], pair[1]]);
        peak = peak.max(i32::from(sample).abs());
    }
    f64::from(peak) / 32768.0
}

// spectra-scenario: soundtrack-assets / The same description gives the same sound / A replay is byte for byte the same
// spectra-scenario: soundtrack-assets / A replay is byte for byte the same
#[test]
fn a_replay_is_byte_for_byte_the_same() {
    let instruments = [Instrument::Sine];
    let first = synthesize(&request(&instruments)).expect("renders");
    let second = synthesize(&request(&instruments)).expect("renders again");
    assert_eq!(first.pcm(), second.pcm());
    assert_eq!(
        first.description().byte_digest,
        second.description().byte_digest
    );
    let description = first.description();
    assert_eq!(description.seed, 19);
    assert_eq!(description.version, CURRENT);
    assert_eq!(description.origin, ORIGIN);
    assert_eq!(description.rights, RIGHTS);
    assert!(description.parameter_summary.contains("seed=19"));
    assert!(description.parameter_summary.contains("bpm=120"));
    assert_eq!(description.frames, 32_000);
    assert_eq!(first.pcm().len(), description.frames * 2);
    assert_eq!(description.byte_digest, digest_of(first.pcm()));
}

// spectra-scenario: soundtrack-assets / The same description gives the same sound / Another seed is another sound
// spectra-scenario: soundtrack-assets / Another seed is another sound
#[test]
fn another_seed_is_another_sound() {
    let instruments = [Instrument::Harmonic];
    let seed19 = synthesize(&request(&instruments)).expect("renders");
    let mut other = request(&instruments);
    other.seed = 20;
    let seed20 = synthesize(&other).expect("renders");
    assert_ne!(seed19.pcm(), seed20.pcm());
    assert_ne!(
        seed19.description().byte_digest,
        seed20.description().byte_digest
    );
}

// spectra-scenario: soundtrack-assets / Only owned synthesis, with recorded rights / No external sample is used
// spectra-scenario: soundtrack-assets / No external sample is used
#[test]
fn an_external_sample_is_refused() {
    let instruments = [Instrument::Sine];
    for name in ["https://example.invalid/loop.wav", "/tmp/loop.wav"] {
        let mut named = request(&instruments);
        named.external_sample = Some(name);
        assert_eq!(synthesize(&named), Err(Error::ExternalSample), "{name}");
    }
}

// spectra-scenario: soundtrack-assets / Bounded and without clipping / Too long is refused
// spectra-scenario: soundtrack-assets / Too long is refused
#[test]
fn too_long_is_refused() {
    let instruments = [Instrument::Sine];
    let mut long = request(&instruments);
    long.bars = 64;
    long.tempo_bpm = 60.0;
    assert_eq!(
        synthesize(&long),
        Err(Error::TooLong {
            duration_sec: 256.0,
            max_sec: MAX_DURATION_SEC,
        })
    );
}

// spectra-scenario: soundtrack-assets / Bounded and without clipping / A loud mix does not clip
// spectra-scenario: soundtrack-assets / A loud mix does not clip
#[test]
fn a_loud_mix_does_not_clip() {
    let instruments = [Instrument::Sine, Instrument::Harmonic];
    let mut loud = request(&instruments);
    loud.level = 1.0;
    loud.bars = 8;
    let asset = synthesize(&loud).expect("renders");
    let peak = peak_of(asset.pcm());
    assert!(peak > 0.0, "the mix is not silent");
    assert!(peak <= HEADROOM, "peak {peak} exceeds headroom {HEADROOM}");
    assert!(
        (peak - HEADROOM).abs() < 1e-9,
        "the loud mix is scaled down to the headroom, not left below it: {peak}"
    );
    assert_eq!(asset.description().peak, peak);
    assert_eq!(asset.description().note_count, 64);
}

// spectra-scenario: soundtrack-assets / Assets are returned, never placed / Nothing is placed
// spectra-scenario: soundtrack-assets / Nothing is placed
#[test]
fn nothing_is_placed() {
    let editor = Editor::new();
    let clips_before = editor.project().active().clips.len();
    let tracks_before = editor.project().active().tracks.len();
    let instruments = [Instrument::Sine];
    let asset = synthesize(&request(&instruments)).expect("renders");
    assert!(!asset.pcm().is_empty(), "an asset is returned");
    assert_eq!(editor.project().active().clips.len(), clips_before);
    assert_eq!(editor.project().active().tracks.len(), tracks_before);
}

#[test]
fn too_many_notes_is_refused() {
    let instruments = [Instrument::Sine, Instrument::Harmonic];
    let mut dense = request(&instruments);
    dense.tempo_bpm = 240.0;
    dense.bars = 64;
    dense.steps_per_beat = 8;
    dense.sample_rate = 8000;
    assert!(matches!(
        synthesize(&dense),
        Err(Error::TooManyNotes { .. })
    ));
}

#[test]
fn out_of_range_parameters_are_refused() {
    let instruments = [Instrument::Sine];
    let mut bad_version = request(&instruments);
    bad_version.version = CURRENT + 1;
    assert_eq!(
        synthesize(&bad_version),
        Err(Error::VersionMismatch {
            expected: CURRENT,
            found: CURRENT + 1,
        })
    );

    let mut bad_tempo = request(&instruments);
    bad_tempo.tempo_bpm = f64::NAN;
    assert!(matches!(
        synthesize(&bad_tempo),
        Err(Error::InvalidTempo { .. })
    ));

    let mut bad_channels = request(&instruments);
    bad_channels.channels = 3;
    assert_eq!(
        synthesize(&bad_channels),
        Err(Error::InvalidChannels { channels: 3 })
    );

    assert_eq!(synthesize(&request(&[])), Err(Error::NoInstruments));

    let pair = [Instrument::Sine, Instrument::Sine];
    let duplicated = request(&pair);
    assert_eq!(
        synthesize(&duplicated),
        Err(Error::DuplicateInstrument {
            instrument: Instrument::Sine,
        })
    );
}

// Small local mirrors of the production helpers, so the assertions above
// check rendered bytes rather than trusting the description alone.
fn digest_of(pcm: &[u8]) -> u64 {
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in pcm {
        digest ^= u64::from(byte);
        digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
    }
    digest
}

#[test]
fn a_degenerate_request_can_collide_across_seeds() {
    let instruments = [Instrument::Sine];
    let mut seen: std::collections::BTreeMap<Vec<u8>, u64> = std::collections::BTreeMap::new();
    let mut collision = None;
    for seed in 0..200 {
        let mut asked = request(&instruments);
        asked.seed = seed;
        asked.bars = 1;
        asked.beats_per_bar = 1;
        asked.steps_per_beat = 1;
        let asset = synthesize(&asked).expect("renders");
        if let Some(other) = seen.insert(asset.pcm().to_vec(), seed) {
            collision = Some((other, seed));
            break;
        }
    }
    assert!(
        collision.is_some(),
        "one step has finitely many outcomes, so seeds must collide"
    );
}
