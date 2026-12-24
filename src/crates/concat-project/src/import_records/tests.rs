// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

use super::*;
use serde_json::json;

fn loss_for<'a>(losses: &'a [Loss], kind: LossKind, id: &str) -> Option<&'a Loss> {
    losses
        .iter()
        .find(|loss| loss.kind == kind && loss.id.as_deref() == Some(id))
}

// spectra-scenario: import-records / A duplicate track is named
// spectra-scenario: import-records / A caller reads the losses
#[test]
fn duplicate_track_id_is_named() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}, {"id": "T1", "muted": true}],
            "clips": []
        }]
    });
    let imported = import_document(&document).expect("document imports");
    let project = imported.project.expect("project opens");
    assert_eq!(project.active().tracks.len(), 1, "first track kept");
    let loss = loss_for(&imported.losses, LossKind::Track, "T1")
        .expect("duplicate track id must be named");
    assert_eq!(loss.reason, LossReason::DuplicateId);
    assert_eq!(loss.timeline.as_deref(), Some("TL1"));
    assert!(loss.kept_text, "raw duplicate record preserved");
    assert_eq!(loss.raw, Some(json!({"id": "T1", "muted": true})));
    assert!(
        loss.next.contains("first"),
        "next step names the kept record: {}",
        loss.next
    );
}

// spectra-scenario: import-records / An unknown clip kind survives
#[test]
fn unknown_clip_kind_keeps_raw_text() {
    let raw_clip = json!({
        "id": "C9", "trackId": "T1", "kind": "hologram",
        "mediaId": "m1", "duration": 4.0, "futureField": 7
    });
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "media": [{"id": "m1", "path": "/tmp/clip.mp4"}],
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}],
            "clips": [raw_clip.clone()]
        }]
    });
    let imported = import_document(&document).expect("document imports");
    let project = imported.project.expect("project opens");
    assert_eq!(
        project.active().clips.len(),
        1,
        "clip survives as the reader's fallback kind"
    );
    let loss =
        loss_for(&imported.losses, LossKind::Clip, "C9").expect("unknown clip kind must be named");
    assert_eq!(loss.reason, LossReason::UnknownClipKind);
    assert_eq!(loss.timeline.as_deref(), Some("TL1"));
    assert!(loss.kept_text, "raw text of unknown kind preserved");
    assert_eq!(loss.raw, Some(raw_clip), "raw record kept verbatim");
    assert!(
        loss.stable_key.contains("C9"),
        "stable key names the original id: {}",
        loss.stable_key
    );
}

// spectra-scenario: import-records / Version 3 is refused
#[test]
fn version_3_rejected_before_settle_and_file_unchanged() {
    let document = json!({
        "version": 3,
        "activeTimelineId": "TL1",
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}],
            "clips": [{"id": "C1", "trackId": "T1", "kind": "text", "duration": 2.0}]
        }]
    });
    let path = std::env::temp_dir().join(format!(
        "concat-import-records-v3-{}.json",
        std::process::id()
    ));
    let bytes = serde_json::to_vec_pretty(&document).expect("serialises");
    std::fs::write(&path, &bytes).expect("fixture written");
    let read_back: Value = serde_json::from_slice(&std::fs::read(&path).expect("fixture read"))
        .expect("fixture parses");
    let before = read_back.clone();
    let rejected = import_document(&read_back);
    assert_eq!(
        rejected,
        Err(ImportRejected::NewerVersion {
            found: 3,
            supported: DOCUMENT_VERSION
        }),
        "version 3 refused whole"
    );
    assert_eq!(read_back, before, "input value not mutated");
    assert_eq!(
        std::fs::read(&path).expect("fixture still there"),
        bytes,
        "file bytes unchanged"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn unreadable_entries_keep_raw_and_stable_key() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}, "not-a-track"],
            "clips": [42]
        }]
    });
    let imported = import_document(&document).expect("document imports");
    assert!(imported.project.is_some(), "readable records still open");
    let track = imported
        .losses
        .iter()
        .find(|loss| loss.kind == LossKind::Track && loss.reason == LossReason::UnreadableRecord)
        .expect("unreadable track entry named");
    assert_eq!(track.id, None);
    assert_eq!(track.timeline.as_deref(), Some("TL1"));
    assert!(track.kept_text);
    assert_eq!(track.raw, Some(json!("not-a-track")));
    let clip = imported
        .losses
        .iter()
        .find(|loss| loss.kind == LossKind::Clip && loss.reason == LossReason::UnreadableRecord)
        .expect("unreadable clip entry named");
    assert_eq!(clip.raw, Some(json!(42)));
    // Stable keys: replaying the import gives the same keys.
    let replayed = import_document(&document).expect("document reimports");
    assert_eq!(replayed.losses, imported.losses, "replay is equal");
    assert_eq!(replayed.losses[0].stable_key, imported.losses[0].stable_key);
}

#[test]
fn clip_on_missing_track_and_missing_media_are_named() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "media": [{"id": "m1", "path": "/tmp/clip.mp4"}],
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}],
            "clips": [
                {"id": "ORPHAN", "trackId": "GONE", "kind": "text", "duration": 2.0},
                {"id": "NOMEDIA", "trackId": "T1", "kind": "video", "mediaId": "nope", "duration": 2.0}
            ]
        }]
    });
    let imported = import_document(&document).expect("document imports");
    let orphan = loss_for(&imported.losses, LossKind::Clip, "ORPHAN")
        .expect("clip on a missing track named");
    assert_eq!(orphan.reason, LossReason::TrackMissing);
    assert_eq!(orphan.timeline.as_deref(), Some("TL1"));
    assert!(orphan.kept_text);
    let no_media = loss_for(&imported.losses, LossKind::Clip, "NOMEDIA")
        .expect("clip with missing media named");
    assert_eq!(no_media.reason, LossReason::MediaMissing);
    assert!(no_media.kept_text);
}

#[test]
fn shortened_clip_is_named_once() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "media": [{"id": "m1", "path": "/tmp/clip.mp4"}],
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}],
            "clips": [{
                "id": "C1", "trackId": "T1", "kind": "video", "mediaId": "m1",
                "duration": 2.0, "text": {"content": "not a title"}
            }]
        }]
    });
    let imported = import_document(&document).expect("document imports");
    let project = imported.project.expect("project opens");
    assert_eq!(project.active().clips.len(), 1, "clip itself survives");
    let losses: Vec<&Loss> = imported
        .losses
        .iter()
        .filter(|loss| loss.kind == LossKind::Clip && loss.id.as_deref() == Some("C1"))
        .collect();
    assert_eq!(losses.len(), 1, "shortening named exactly once: {losses:?}");
    assert_eq!(losses[0].reason, LossReason::FieldCleared);
    assert!(losses[0].kept_text);
}

#[test]
fn dropped_timeline_names_its_records() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "timelines": [
            {"id": "TL1", "tracks": [{"id": "T1"}], "clips": []},
            {"id": "TL2", "tracks": [], "clips": [
                {"id": "C2", "trackId": "T9", "kind": "text", "duration": 1.0}
            ]}
        ]
    });
    let imported = import_document(&document).expect("document imports");
    let timeline =
        loss_for(&imported.losses, LossKind::Timeline, "TL2").expect("dropped timeline named");
    assert_eq!(timeline.reason, LossReason::TimelineDropped);
    let clip = loss_for(&imported.losses, LossKind::Clip, "C2")
        .expect("clip on the dropped timeline named");
    assert_eq!(clip.reason, LossReason::SettleDropped);
    assert_eq!(clip.timeline.as_deref(), Some("TL2"));
    assert!(clip.kept_text);
}

// spectra-scenario: import-records / A conflicting field is reported
#[test]
fn residual_conflict_keeps_old_value_and_is_recorded() {
    let existing = vec!["T1".to_owned()];
    let residuals = vec![
        json!({"id": "T1", "muted": true}),
        json!({"id": "T2"}),
        json!({"id": "T2", "visible": false}),
    ];
    let merged = merge_residuals(&existing, &residuals, LossKind::Track, Some("TL1"));
    assert_eq!(
        merged.kept,
        vec![json!({"id": "T2"})],
        "only the non-colliding residual is kept; the old T1 stays"
    );
    assert_eq!(merged.losses.len(), 2, "both collisions recorded");
    assert!(
        merged
            .losses
            .iter()
            .all(|loss| loss.reason == LossReason::ResidualConflict),
        "{:?}",
        merged.losses
    );
    let t1 = loss_for(&merged.losses, LossKind::Track, "T1").expect("T1 conflict named");
    assert_eq!(t1.timeline.as_deref(), Some("TL1"));
    assert!(t1.kept_text);
    assert_eq!(t1.raw, Some(json!({"id": "T1", "muted": true})));
}

// spectra-scenario: import-records / A replay is equal
#[test]
fn losses_are_sorted_and_replay_equal() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "media": [{"id": "", "path": "/tmp/no-id.mp4"}],
        "fonts": [{"family": "", "path": "/tmp/font.ttf"}],
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}, {"id": "T1"}],
            "clips": [
                {"id": "ORPHAN", "trackId": "GONE", "kind": "text", "duration": 2.0}
            ]
        }]
    });
    let first = import_document(&document).expect("document imports");
    let second = import_document(&document).expect("document reimports");
    assert_eq!(second.losses, first.losses, "replay is equal");
    assert!(!first.losses.is_empty(), "losses exist to order");
    let mut sorted = first.losses.clone();
    fn order(loss: &Loss) -> (&str, &str, &str, &str, &str) {
        let mut position = loss.stable_key.splitn(3, '/');
        (
            loss.timeline.as_deref().unwrap_or(""),
            position.next().unwrap_or(""),
            position.next().unwrap_or(""),
            loss.id.as_deref().unwrap_or(""),
            loss.stable_key.as_str(),
        )
    }
    sorted.sort_by(|a, b| order(a).cmp(&order(b)));
    assert_eq!(first.losses, sorted, "fixed order: {sorted:?}");
    let media = loss_for(&first.losses, LossKind::Media, "")
        .or_else(|| first.losses.iter().find(|l| l.kind == LossKind::Media));
    assert!(media.is_some(), "id-less media named: {:?}", first.losses);
}

#[test]
fn clean_document_has_no_losses() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "media": [{"id": "m1", "path": "/tmp/clip.mp4"}],
        "timelines": [{
            "id": "TL1",
            "tracks": [{"id": "T1"}],
            "clips": [{
                "id": "C1", "trackId": "T1", "kind": "video", "mediaId": "m1",
                "duration": 2.0
            }]
        }]
    });
    let imported = import_document(&document).expect("document imports");
    assert!(imported.project.is_some());
    assert_eq!(imported.losses, Vec::new(), "nothing lost, nothing named");
}

#[test]
fn duplicate_timeline_children_are_named_and_keys_unique() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "timelines": [
            {"id": "TL1", "tracks": [{"id": "T1"}], "clips": [
                {"id": "C1", "trackId": "T1", "kind": "text", "duration": 1.0}
            ]},
            {"id": "TL1", "tracks": [{"id": "T1"}], "clips": [
                {"id": "C1", "trackId": "T1", "kind": "text", "duration": 1.0}
            ]}
        ]
    });
    let imported = import_document(&document).expect("document imports");
    let timeline =
        loss_for(&imported.losses, LossKind::Timeline, "TL1").expect("duplicate timeline named");
    assert_eq!(timeline.reason, LossReason::DuplicateId);
    let track = loss_for(&imported.losses, LossKind::Track, "T1")
        .expect("track of the duplicate timeline named, not matched away");
    assert_eq!(track.reason, LossReason::SettleDropped);
    let clip = loss_for(&imported.losses, LossKind::Clip, "C1")
        .expect("clip of the duplicate timeline named, not matched away");
    assert_eq!(clip.reason, LossReason::SettleDropped);
    let mut keys: Vec<&str> = imported
        .losses
        .iter()
        .map(|l| l.stable_key.as_str())
        .collect();
    let total = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(
        keys.len(),
        total,
        "stable keys unique: {:?}",
        imported.losses
    );
}

#[test]
fn conflicting_field_keeps_old_value() {
    let mut kept = serde_json::Map::new();
    kept.insert("futureKnob".to_owned(), json!(7));
    let mut incoming = serde_json::Map::new();
    incoming.insert("futureKnob".to_owned(), json!(9));
    incoming.insert("brandNew".to_owned(), json!(1));
    let merged = merge_fields(&kept, &incoming, Some("TL1"));
    assert_eq!(merged.fields["futureKnob"], json!(7), "earlier value kept");
    assert_eq!(
        merged.fields["brandNew"],
        json!(1),
        "unknown field written back"
    );
    assert_eq!(
        merged.losses.len(),
        1,
        "conflict recorded: {:?}",
        merged.losses
    );
    let loss = &merged.losses[0];
    assert_eq!(loss.kind, LossKind::Field);
    assert_eq!(loss.id.as_deref(), Some("futureKnob"));
    assert_eq!(loss.reason, LossReason::ResidualConflict);
    assert_eq!(
        loss.raw,
        Some(json!(9)),
        "incoming value preserved on the loss"
    );
    assert!(loss.kept_text);
}

#[test]
fn dropped_earlier_duplicate_timeline_is_blamed_not_the_kept_one() {
    // Settle drops the first TL1 (no lane survives) and keeps the
    // second. Attribution must follow that outcome, not just the id:
    // the dropped one is the duplicate, and the kept one is not.
    let dropped = json!({
        "id": "TL1",
        "tracks": [],
        "clips": [{"id": "C-OLD", "trackId": "T1", "kind": "text", "duration": 1.0}]
    });
    let kept = json!({
        "id": "TL1",
        "tracks": [{"id": "T1"}],
        "clips": []
    });
    let document = json!({
        "version": 2,
        "activeTimelineId": "TL1",
        "timelines": [dropped.clone(), kept]
    });
    let imported = import_document(&document).expect("document imports");
    let project = imported.project.expect("project opens");
    assert_eq!(project.timelines.len(), 1, "one TL1 survives");
    assert_eq!(
        project.active().tracks.len(),
        1,
        "the later duplicate is the one settle keeps"
    );
    let timeline_losses: Vec<&Loss> = imported
        .losses
        .iter()
        .filter(|loss| loss.kind == LossKind::Timeline && loss.id.as_deref() == Some("TL1"))
        .collect();
    assert_eq!(
        timeline_losses.len(),
        1,
        "exactly the dropped timeline is named: {timeline_losses:?}"
    );
    let loss = timeline_losses[0];
    assert_eq!(
        loss.reason,
        LossReason::TimelineDropped,
        "the dropped one is named for what happened to it"
    );
    assert_eq!(
        loss.raw,
        Some(dropped),
        "the dropped timeline's raw text is preserved"
    );
    assert!(loss.kept_text);
    assert!(
        !loss.next.contains("remove or rename the later one"),
        "the next step must not blame the kept timeline: {}",
        loss.next
    );
    assert!(
        !imported
            .losses
            .iter()
            .any(|loss| loss.kind == LossKind::Track && loss.id.as_deref() == Some("T1")),
        "the kept track is not named as lost: {:?}",
        imported.losses
    );
}

#[test]
fn active_timeline_fallback_key_does_not_collide_with_a_dropped_timeline() {
    let document = json!({
        "version": 2,
        "activeTimelineId": "GONE",
        "timelines": [
            {"id": "GONE", "tracks": [], "clips": []},
            {"id": "TL2", "tracks": [{"id": "T2"}], "clips": []}
        ]
    });
    let imported = import_document(&document).expect("document imports");
    let project = imported.project.expect("project opens");
    assert_eq!(project.active_timeline_id, "TL2", "active falls back");
    let fallback = imported
        .losses
        .iter()
        .find(|loss| loss.reason == LossReason::ActiveTimelineFallback)
        .expect("active fallback named");
    assert_eq!(fallback.id.as_deref(), Some("GONE"));
    assert_eq!(fallback.timeline.as_deref(), Some("GONE"));
    assert_eq!(fallback.kind, LossKind::Timeline);
    assert!(!fallback.kept_text, "no source record to preserve");
    assert_eq!(fallback.raw, None);
    assert_eq!(
        fallback.next,
        LossReason::ActiveTimelineFallback.next_step()
    );
    let dropped = imported
        .losses
        .iter()
        .find(|loss| loss.reason == LossReason::TimelineDropped)
        .expect("dropped timeline named");
    assert_ne!(
        fallback.stable_key, dropped.stable_key,
        "same id under a different cause needs a different key"
    );
    let mut keys: Vec<&str> = imported
        .losses
        .iter()
        .map(|loss| loss.stable_key.as_str())
        .collect();
    let total = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(
        keys.len(),
        total,
        "stable keys unique: {:?}",
        imported.losses
    );
}

#[test]
fn every_loss_reason_has_a_distinct_nonempty_next_step() {
    let reasons = [
        LossReason::MissingId,
        LossReason::DuplicateId,
        LossReason::IncompleteRecord,
        LossReason::UnreadableRecord,
        LossReason::UnknownClipKind,
        LossReason::TrackMissing,
        LossReason::MediaMissing,
        LossReason::TimelineDropped,
        LossReason::FieldCleared,
        LossReason::ActiveTimelineFallback,
        LossReason::ResidualConflict,
        LossReason::SettleDropped,
    ];
    let steps: Vec<&str> = reasons.iter().map(|reason| reason.next_step()).collect();
    for (reason, step) in reasons.iter().zip(&steps) {
        assert!(!step.is_empty(), "{reason:?} needs a next step");
        assert_eq!(*step, reason.next_step(), "{reason:?} next step is stable");
    }
    let mut unique = steps.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        steps.len(),
        "each reason says something different: {steps:?}"
    );
}
