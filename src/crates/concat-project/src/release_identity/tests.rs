use super::*;
fn manual() -> Release {
    Release {
        parent: None,
        stage: Stage::Manual,
        project: 8,
        snapshot: [1; 32],
        media: [2; 32],
        transcripts: Some([3; 32]),
        goal: None,
        strategy: None,
        settings: [4; 32],
        artifact: [5; 32],
    }
}

// spectra-scenario: release-identities / Recheck evidence rather than filenames
// spectra-scenario: release-identities / Recheck evidence rather than filenames / Same artifact after transcript correction
#[test]
fn corrected_transcript_preserves_parent_even_with_identical_bytes() {
    let mut r = Registry::default();
    let old = manual();
    let child = Release {
        parent: Some(10),
        transcripts: Some([6; 32]),
        ..old
    };
    assert_eq!(r.register(10, old), Ok(true));
    assert_eq!(r.register(10, old), Ok(false));
    assert_eq!(r.register(11, child), Ok(true));
    assert_eq!(r.get(10), Some(&old));
    assert_eq!(r.get(11).unwrap().parent, Some(10));
    assert_eq!(r.get(11).unwrap().artifact, old.artifact);
    assert!(!r.matches(10, &child));
    assert!(r.matches(11, &child));
    assert!(!r.matches(12, &old));
}
// spectra-scenario: release-identities / Recheck evidence rather than filenames
#[test]
fn each_identity_field_matters() {
    let mut r = Registry::default();
    let v = manual();
    r.register(9, v).unwrap();
    r.register(10, v).unwrap();
    for changed in [
        Release {
            parent: Some(9),
            ..v
        },
        Release {
            stage: Stage::Fine,
            ..v
        },
        Release { project: 9, ..v },
        Release {
            snapshot: [2; 32],
            ..v
        },
        Release {
            media: [3; 32],
            ..v
        },
        Release {
            transcripts: None,
            ..v
        },
        Release {
            transcripts: Some([7; 32]),
            ..v
        },
        Release { goal: Some(1), ..v },
        Release {
            strategy: Some(1),
            ..v
        },
        Release {
            settings: [5; 32],
            ..v
        },
        Release {
            artifact: [6; 32],
            ..v
        },
    ] {
        assert!(!r.matches(10, &changed));
        assert_eq!(r.register(10, changed), Err(Error::Reused));
        assert_eq!(r.get(10), Some(&v));
    }
    let edit = Release {
        transcripts: None,
        parent: Some(10),
        goal: Some(2),
        strategy: Some(3),
        stage: Stage::Rough,
        ..v
    };
    assert_eq!(r.register(11, edit), Ok(true));
    assert!(r.matches(11, &edit));
}
fn post() -> Post {
    Post {
        platform: "threads".into(),
        account: "demo".into(),
        id: "post".into(),
    }
}
fn proof() -> Confirmation {
    Confirmation {
        release: 10,
        artifact: manual().artifact,
        published_at: 1723000000,
    }
}
// spectra-scenario: release-identities / One release can have several publications
#[test]
fn scoped_posts_are_not_render_counts() {
    let mut r = Registry::default();
    r.register(10, manual()).unwrap();
    assert_eq!(r.publications().len(), 0);
    for p in [
        post(),
        Post {
            platform: "example".into(),
            ..post()
        },
        Post {
            account: "second".into(),
            ..post()
        },
        Post {
            id: "other".into(),
            ..post()
        },
    ] {
        assert_eq!(r.bind(p.clone(), Some(proof())), Ok(true));
        assert_eq!(r.bind(p, Some(proof())), Ok(false));
    }
    assert_eq!(r.publications().len(), 4);
    assert!(r.publications().all(|(_, v)| *v == proof()));
}
// spectra-scenario: release-identities / Ambiguity cannot overwrite a link
#[test]
fn wrong_or_unconfirmed_publications_leave_the_registry_unchanged() {
    let mut r = Registry::default();
    r.register(10, manual()).unwrap();
    r.register(
        11,
        Release {
            parent: Some(10),
            stage: Stage::Fine,
            ..manual()
        },
    )
    .unwrap();
    for (proof, error) in [
        (None, Error::Unconfirmed),
        (
            Some(Confirmation {
                release: 99,
                ..proof()
            }),
            Error::Unknown,
        ),
        (
            Some(Confirmation {
                artifact: [9; 32],
                ..proof()
            }),
            Error::Mismatch,
        ),
        (
            Some(Confirmation {
                published_at: 0,
                ..proof()
            }),
            Error::InvalidPost,
        ),
        (
            Some(Confirmation {
                published_at: -1,
                ..proof()
            }),
            Error::InvalidPost,
        ),
    ] {
        assert_eq!(r.bind(post(), proof), Err(error));
    }
    for bad in ["", " ", " leading", "trailing ", "a\nb"] {
        for p in [
            Post {
                platform: bad.into(),
                ..post()
            },
            Post {
                account: bad.into(),
                ..post()
            },
            Post {
                id: bad.into(),
                ..post()
            },
        ] {
            assert_eq!(r.bind(p, Some(proof())), Err(Error::InvalidPost));
        }
    }
    assert_eq!(r.publications().len(), 0);
    assert_eq!(r.bind(post(), Some(proof())), Ok(true));
    for conflict in [
        Confirmation {
            release: 11,
            ..proof()
        },
        Confirmation {
            published_at: 1723000001,
            ..proof()
        },
    ] {
        assert_eq!(r.bind(post(), Some(conflict)), Err(Error::Conflict));
    }
    assert_eq!(r.publications().collect::<Vec<_>>(), [(&post(), &proof())]);
}
// spectra-scenario: release-identities / Invalid lineage is atomic
#[test]
fn invalid_provenance_leaves_no_entry() {
    let mut r = Registry::default();
    let v = manual();
    assert_eq!(r.register(0, v), Err(Error::Incomplete));
    for parent in [0, 10, 99] {
        assert_eq!(
            r.register(
                10,
                Release {
                    parent: Some(parent),
                    ..v
                }
            ),
            Err(Error::Parent)
        );
    }
    for bad in [
        Release { project: 0, ..v },
        Release { goal: Some(0), ..v },
        Release {
            strategy: Some(0),
            ..v
        },
        Release {
            snapshot: [0; 32],
            ..v
        },
        Release {
            media: [0; 32],
            ..v
        },
        Release {
            transcripts: Some([0; 32]),
            ..v
        },
        Release {
            settings: [0; 32],
            ..v
        },
        Release {
            artifact: [0; 32],
            ..v
        },
    ] {
        assert_eq!(r.register(10, bad), Err(Error::Incomplete));
    }
    assert_eq!(r, Registry::default());
    assert_eq!(r.register(10, v), Ok(true));
}
