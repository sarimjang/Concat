use super::*;
use crate::commands::Command;
use crate::editor::Editor;
use crate::model::{ColorSpace, VideoSettings};
use crate::release_identity::{Digest, Stage};
use crate::render_checks::{Check, Display, Finding, Lane};
use concat_core::{FrameRate, Rational};

fn project() -> Project {
    Editor::new().project().clone()
}

fn video(width: u32) -> VideoSettings {
    VideoSettings {
        width,
        height: 720,
        rate_num: 30,
        rate_den: 1,
        color_space: ColorSpace::Sdr,
        canvas: [0, 0, 0, 255],
    }
}

fn change(width: u32) -> Command {
    Command::SetTimelineVideo {
        timeline_id: "TL1".into(),
        video: video(width),
    }
}

fn digest(value: u8) -> Digest {
    [value; 32]
}

fn release() -> Release {
    Release {
        parent: None,
        stage: Stage::Delivery,
        project: 3,
        snapshot: digest(1),
        media: digest(2),
        transcripts: None,
        goal: None,
        strategy: None,
        settings: digest(3),
        artifact: digest(4),
    }
}

fn approval() -> Approval {
    Approval {
        key: 10,
        release: release(),
        artifact: release().artifact,
        state: ApprovalState::Current,
    }
}

fn accepted() -> Accepted {
    Accepted {
        key: 10,
        release: release(),
        artifact: release().artifact,
    }
}

fn artifact() -> Artifact {
    Artifact {
        digest: release().artifact,
        bytes: 1024,
    }
}

fn report(findings: Vec<Finding>) -> Report {
    Report {
        id: "render-a".into(),
        version: 7,
        fps: FrameRate::from_int(10),
        duration: Some(Rational::from_int(1)),
        matrix: Some("BT709".into()),
        size: (16, 9),
        expected: 1,
        covered: [1, 1],
        findings,
        display: Display::default(),
        audio: None,
    }
}

fn matched() -> Report {
    report(Vec::new())
}

fn finding(lane: Lane, check: Check, status: Status) -> Finding {
    Finding {
        lane,
        frame: Some(0),
        check,
        status,
    }
}

// spectra-scenario: alternate-edits / One undo returns to before
#[test]
fn one_undo_returns_to_before() {
    let original = project();
    let mut version = IsolatedVersion::begin(&original);
    version.apply(vec![change(1280)]).expect("applies");
    assert_eq!(version.steps(), 1);
    assert!(version.can_undo());
    assert_ne!(version.preview(), &original);
    assert!(version.undo());
    assert_eq!(version.preview(), &original);
    assert_eq!(version.before(), &original);
}

// spectra-scenario: alternate-edits / A partial failure leaves nothing
#[test]
fn a_partial_failure_leaves_nothing() {
    let original = project();
    let mut version = IsolatedVersion::begin(&original);
    let refused = version.apply(vec![
        change(1280),
        Command::SplitClips {
            clip_ids: vec![],
            time: f64::NAN,
        },
    ]);
    assert!(matches!(refused, Err(ApplyError::Refused(_))));
    assert_eq!(version.steps(), 0);
    assert!(!version.can_undo());
    assert_eq!(version.preview(), &original);
}

// spectra-scenario: alternate-edits / A replay is a no-op
#[test]
fn a_replay_is_a_no_op() {
    let original = project();
    let mut version = IsolatedVersion::begin(&original);
    let commands = vec![change(1280)];
    version.apply(commands.clone()).expect("applies");
    let steps = version.steps();
    version.apply(commands).expect("replays");
    assert_eq!(
        version.steps(),
        steps,
        "the second application changes nothing"
    );
}

// spectra-scenario: alternate-edits / A changed approval is not the approved one
#[test]
fn an_unapproved_or_mismatched_version_is_not_output() {
    let mut registry = Registry::default();
    registry.register(10, release()).expect("registers");
    assert_eq!(
        authorize(&registry, &approval(), &artifact(), &matched()),
        Ok(accepted())
    );

    let mut changed = approval();
    changed.release.project += 1;
    assert_eq!(
        authorize(&registry, &changed, &artifact(), &matched()),
        Err(OutputRefusal::Identity)
    );

    // The approval names another artifact than the release it approved.
    let crossed = Approval {
        artifact: digest(5),
        ..approval()
    };
    let crossed_artifact = Artifact {
        digest: digest(5),
        bytes: artifact().bytes,
    };
    assert_eq!(
        authorize(&registry, &crossed, &crossed_artifact, &matched()),
        Err(OutputRefusal::Artifact)
    );

    let replaced = Artifact {
        digest: digest(9),
        bytes: artifact().bytes,
    };
    assert_eq!(
        authorize(&registry, &approval(), &replaced, &matched()),
        Err(OutputRefusal::Artifact)
    );

    let unregistered = Approval {
        key: 11,
        ..approval()
    };
    assert_eq!(
        authorize(&registry, &unregistered, &artifact(), &matched()),
        Err(OutputRefusal::Unknown)
    );
    let empty = Artifact {
        digest: release().artifact,
        bytes: 0,
    };
    assert_eq!(
        authorize(&registry, &approval(), &empty, &matched()),
        Err(OutputRefusal::Artifact)
    );

    for state in [
        ApprovalState::Stale,
        ApprovalState::Revoked,
        ApprovalState::Expired,
    ] {
        let stopped = Approval {
            state,
            ..approval()
        };
        assert_eq!(
            authorize(&registry, &stopped, &artifact(), &matched()),
            Err(OutputRefusal::NotCurrent(state))
        );
    }
}

// spectra-scenario: alternate-edits / Privacy blocks even when the preview passes
#[test]
fn privacy_blocks_even_when_preview_passes() {
    let blocked = report(vec![
        finding(
            Lane::Preview,
            Check::Region(crate::render_checks::Role::Action),
            Status::Matched,
        ),
        finding(Lane::Output, Check::Privacy, Status::Blocked),
    ]);
    assert!(!publishable(&blocked));
    let mut registry = Registry::default();
    registry.register(10, release()).expect("registers");
    assert_eq!(
        authorize(&registry, &approval(), &artifact(), &blocked),
        Err(OutputRefusal::Verification(Status::Blocked))
    );
}

// spectra-scenario: alternate-edits / A failed region keeps the failed version
#[test]
fn unchecked_also_blocks() {
    let unchecked = report(vec![finding(
        Lane::Output,
        Check::Timestamp,
        Status::Unchecked,
    )]);
    assert!(!publishable(&unchecked));
    let mut registry = Registry::default();
    registry.register(10, release()).expect("registers");
    assert_eq!(
        authorize(&registry, &approval(), &artifact(), &unchecked),
        Err(OutputRefusal::Verification(Status::Unchecked))
    );
}

#[test]
fn a_failed_region_keeps_the_failed_version() {
    let regional = report(vec![finding(
        Lane::Output,
        Check::Region(crate::render_checks::Role::Action),
        Status::Failed,
    )]);
    assert!(!publishable(&regional));
    let mut registry = Registry::default();
    registry.register(10, release()).expect("registers");
    let refusal = authorize(&registry, &approval(), &artifact(), &regional).expect_err("refused");
    assert_eq!(refusal, OutputRefusal::Verification(Status::Failed));

    let original = project();
    let mut version = IsolatedVersion::begin(&original);
    version.apply(vec![change(1280)]).expect("applies");
    let failed_project = version.into_project();
    assert_ne!(
        failed_project, original,
        "the failed version is kept, not the original"
    );
    let mut versions = Versions::new(original.clone());
    versions.failed(Failed {
        reason: refusal,
        project: failed_project.clone(),
        report: Some(regional),
    });
    assert_eq!(versions.failures().len(), 1);
    assert_eq!(versions.failures()[0].project, failed_project);
    assert_eq!(versions.accepted(), None);
}

// spectra-scenario: alternate-edits / A vetoed alternative stays out of the accepted version
#[test]
fn a_vetoed_alternative_stays_out_of_the_accepted_version() {
    let mut versions = Versions::new(project());
    versions.weigh(Alternative {
        name: "Tighten".into(),
        veto: Some(Veto::Overlap),
    });
    assert!(
        !versions.recorded(accepted(), "Tighten"),
        "a refused alternative cannot be accepted"
    );
    assert_eq!(versions.accepted(), None);
    assert!(
        !versions.recorded(accepted(), "Absent"),
        "it was never weighed"
    );
    assert_eq!(versions.accepted(), None);

    versions.weigh(Alternative {
        name: "Safe".into(),
        veto: None,
    });
    assert!(versions.recorded(accepted(), "Safe"));
    assert_eq!(versions.accepted().map(|a| a.key()), Some(10));
    assert!(
        !versions.recorded(accepted(), "Safe"),
        "a second accept is refused"
    );
    assert_eq!(versions.accepted().map(|a| a.key()), Some(10));
    let listed = &versions.alternatives()[0];
    assert_eq!(listed.name, "Tighten");
    assert_eq!(listed.veto, Some(Veto::Overlap));
}
