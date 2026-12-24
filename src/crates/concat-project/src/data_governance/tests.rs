use super::*;

fn entry(account: &str, id: &str, kind: DataKind) -> NewEntry {
    NewEntry {
        account: account.into(),
        id: id.into(),
        kind,
        payload: format!("{account}:{id}"),
        stored_day: 10,
        retention: Retention { days: 30 },
        keep_exception: None,
        purge_held: false,
    }
}

fn must_store(governance: &mut DataGovernance, entry: NewEntry) {
    assert_eq!(governance.store(entry), Ok(true));
}

fn seeded() -> DataGovernance {
    let mut governance = DataGovernance::default();
    must_store(&mut governance, entry("a", "orig", DataKind::Original));
    must_store(&mut governance, entry("a", "cache", DataKind::Cache));
    must_store(&mut governance, entry("a", "deriv", DataKind::Derivative));
    must_store(&mut governance, entry("b", "orig", DataKind::Original));
    must_store(&mut governance, entry("b", "cache", DataKind::Cache));
    governance
}

fn ids(entries: &[EntrySummary]) -> Vec<&str> {
    entries.iter().map(|e| e.id.as_str()).collect()
}

fn summary(account: &str, id: &str, kind: DataKind) -> EntrySummary {
    EntrySummary {
        account: account.into(),
        id: id.into(),
        kind,
        stored_day: 10,
        retention: Retention { days: 30 },
    }
}

fn delete_a() -> DeletionRequest {
    DeletionRequest {
        account: "a".into(),
        reason: "user asked for deletion".into(),
    }
}

// spectra-scenario: data-governance / Closing is not deleting
#[test]
fn closing_releases_the_claim_and_keeps_everything() {
    let mut governance = seeded();
    assert_eq!(governance.claim("a", "cut"), Ok(true));
    assert_eq!(governance.claim("a", "cut"), Ok(false));
    assert_eq!(governance.claims("a"), ["cut"]);

    assert!(governance.close("a", "cut"));
    assert!(!governance.close("a", "cut"), "nothing left to release");
    assert!(governance.claims("a").is_empty());
    assert!(!governance.is_deleted("a"), "a close is not a deletion");
    assert!(!governance.is_revoked("a"));

    // History, cache and derivative are all still there and still served.
    for id in ["orig", "cache", "deriv"] {
        assert_eq!(
            governance.get("a", id).map(|e| e.payload.as_str()),
            Some(format!("a:{id}").as_str()),
            "{id}"
        );
        assert!(governance.serve("a", id).unwrap().is_some(), "{id}");
    }
    // And new work for the account still arrives: closing stopped nothing.
    must_store(&mut governance, entry("a", "late-cache", DataKind::Cache));
    assert_eq!(governance.claim("a", "cut"), Ok(true));
}

// spectra-scenario: data-governance / Another account keeps its data
#[test]
fn deleting_a_leaves_b_and_the_local_files_unchanged() {
    let mut governance = seeded();
    must_store(
        &mut governance,
        entry("a", "export", DataKind::LocalProduct),
    );
    must_store(
        &mut governance,
        entry("a", "project", DataKind::ProjectFile),
    );
    let b_before: Vec<Entry> = ["orig", "cache"]
        .iter()
        .map(|id| governance.get("b", id).unwrap().clone())
        .collect();

    let report = governance.delete(delete_a()).unwrap();

    assert_eq!(report.account, "a");
    assert_eq!(report.reason, "user asked for deletion");
    assert!(!report.already_deleted);
    assert_eq!(ids(&report.deleted), ["cache", "deriv", "orig"]);
    assert!(report.failures.is_empty());
    assert_eq!(
        report.kept,
        [
            Kept {
                entry: summary("a", "export", DataKind::LocalProduct),
                reason: KeptReason::ProtectedKind(DataKind::LocalProduct),
            },
            Kept {
                entry: summary("a", "project", DataKind::ProjectFile),
                reason: KeptReason::ProtectedKind(DataKind::ProjectFile),
            },
        ]
    );

    // A is gone, B and the local finished files are byte-for-byte unchanged.
    for id in ["orig", "cache", "deriv"] {
        assert!(governance.get("a", id).is_none(), "{id}");
    }
    for (want, id) in b_before.iter().zip(["orig", "cache"]) {
        assert_eq!(governance.get("b", id), Some(want), "{id}");
        assert_eq!(governance.serve("b", id).unwrap(), Some(want), "{id}");
    }
    // The local files were not deleted (reported kept above, absent from
    // `deleted`); like every entry of the deleted account they are simply
    // no longer served.
    assert!(governance.get("a", "export").is_none());
    assert!(governance.get("a", "project").is_none());
    assert_eq!(governance.serve("a", "export"), Err(Error::Deleted));
}

// spectra-scenario: data-governance / A cache hit is refused
// spectra-scenario: data-governance / A late result is dropped
#[test]
fn after_deletion_a_cache_hit_is_refused_and_a_late_result_is_dropped() {
    let mut governance = seeded();
    assert_eq!(
        governance
            .serve("a", "cache")
            .unwrap()
            .map(|e| e.id.as_str()),
        Some("cache"),
        "served before the deletion"
    );

    governance.delete(delete_a()).unwrap();

    assert_eq!(governance.serve("a", "cache"), Err(Error::Deleted));
    assert_eq!(governance.serve("a", "cache"), Err(Error::Deleted));
    assert!(governance.get("a", "cache").is_none());

    // A result queued before the deletion finishes afterwards: dropped,
    // not delivered, and it does not bring the account back.
    assert_eq!(
        governance.deliver_late(entry("a", "cache", DataKind::Cache)),
        Ok(Delivery::DroppedDeleted)
    );
    assert_eq!(
        governance.deliver_late(entry("a", "new-deriv", DataKind::Derivative)),
        Ok(Delivery::DroppedDeleted)
    );
    assert_eq!(
        governance.store(entry("a", "cache", DataKind::Cache)),
        Err(Error::Deleted)
    );
    assert_eq!(governance.claim("a", "cut"), Err(Error::Deleted));
    assert!(governance.get("a", "cache").is_none());
    assert!(governance.get("a", "new-deriv").is_none());

    // B's cache is still served; only A was refused.
    assert!(governance.serve("b", "cache").unwrap().is_some());
}

// spectra-scenario: data-governance / An exception is reported
#[test]
fn a_named_exception_is_kept_and_reported_with_its_reason_and_retention() {
    let mut governance = seeded();
    let mut kept = entry("a", "keep-me", DataKind::Original);
    kept.keep_exception = Some("user asked to keep this project".into());
    kept.retention = Retention { days: 365 };
    must_store(&mut governance, kept.clone());

    let report = governance.delete(delete_a()).unwrap();

    assert!(!ids(&report.deleted).contains(&"keep-me"));
    assert_eq!(report.kept.len(), 1);
    assert_eq!(report.kept[0].entry.id, "keep-me");
    assert_eq!(
        report.kept[0].reason,
        KeptReason::NamedException("user asked to keep this project".into())
    );
    assert_eq!(report.kept[0].entry.retention, Retention { days: 365 });
    // Kept means not purged and reported; the deleted account's entries are
    // not served any more, the exception included.
    assert!(governance.get("a", "keep-me").is_none());
    assert_eq!(governance.serve("a", "keep-me"), Err(Error::Deleted));

    // An exception without a named reason cannot be stored at all.
    let mut blank = entry("b", "blank", DataKind::Cache);
    blank.keep_exception = Some("  ".into());
    assert_eq!(governance.store(blank), Err(Error::InvalidException));
}

// spectra-scenario: data-governance / The second deletion changes nothing
#[test]
fn the_second_deletion_changes_nothing_and_nothing_returns() {
    let mut governance = seeded();
    let mut kept = entry("a", "keep-me", DataKind::Original);
    kept.keep_exception = Some("user asked to keep this project".into());
    must_store(&mut governance, kept);
    must_store(
        &mut governance,
        entry("a", "export", DataKind::LocalProduct),
    );

    let first = governance.delete(delete_a()).unwrap();
    assert!(!first.deleted.is_empty());

    // Reopening and new work do not revive the account.
    assert_eq!(governance.claim("a", "cut"), Err(Error::Deleted));
    assert_eq!(
        governance.deliver_late(entry("a", "cache", DataKind::Cache)),
        Ok(Delivery::DroppedDeleted)
    );
    assert!(!governance.close("a", "cut"));

    let second = governance.delete(delete_a()).unwrap();
    assert!(second.already_deleted);
    assert!(
        second.deleted.is_empty(),
        "no new deletions: {:?}",
        second.deleted
    );
    assert!(second.failures.is_empty());
    assert_eq!(second.kept, first.kept);
    assert!(governance.is_deleted("a"));
    assert!(governance.get("a", "cache").is_none());
    assert!(governance.get("b", "cache").is_some());
}

// spectra-scenario: data-governance / Closing is not deleting
#[test]
fn revocation_stops_new_work_releases_claims_and_keeps_history() {
    let mut governance = seeded();
    assert_eq!(governance.claim("a", "cut"), Ok(true));
    assert_eq!(governance.claim("a", "rough"), Ok(true));

    assert_eq!(governance.revoke("a"), Ok(true));
    assert_eq!(governance.revoke("a"), Ok(false));
    assert!(governance.is_revoked("a"));
    assert!(!governance.is_deleted("a"));
    assert!(
        governance.claims("a").is_empty(),
        "revocation releases claims"
    );

    assert_eq!(governance.claim("a", "cut"), Err(Error::Revoked));
    assert_eq!(
        governance.store(entry("a", "new", DataKind::Cache)),
        Err(Error::Revoked)
    );
    assert_eq!(
        governance.deliver_late(entry("a", "new", DataKind::Cache)),
        Ok(Delivery::DroppedRevoked)
    );
    // History and cache remain until a deletion actually happens.
    assert!(governance.get("a", "cache").is_some());
    assert!(governance.serve("a", "cache").unwrap().is_some());

    // Deletion after revocation is the ordinary path and still works.
    let report = governance.delete(delete_a()).unwrap();
    assert_eq!(ids(&report.deleted), ["cache", "deriv", "orig"]);
    assert!(governance.is_deleted("a"));
    assert!(!governance.is_revoked("a"));
    assert_eq!(governance.revoke("a"), Err(Error::Deleted));
}

// spectra-scenario: data-governance / Retention and exceptions are named
#[test]
fn expiry_uses_only_the_declared_retention_and_reports_the_rest() {
    let mut governance = DataGovernance::default();
    let mut old = entry("a", "old", DataKind::Cache);
    old.stored_day = 0;
    old.retention = Retention { days: 7 };
    must_store(&mut governance, old);
    let mut fresh = entry("a", "fresh", DataKind::Cache);
    fresh.stored_day = 0;
    fresh.retention = Retention { days: 30 };
    must_store(&mut governance, fresh);
    let mut kept = entry("a", "keep-me", DataKind::Original);
    kept.stored_day = 0;
    kept.retention = Retention { days: 1 };
    kept.keep_exception = Some("user asked to keep this project".into());
    must_store(&mut governance, kept);

    // Day 6: nothing has reached its declared retention yet.
    let early = governance
        .sweep_expired(
            DeletionRequest {
                account: "a".into(),
                reason: "retention sweep".into(),
            },
            6,
        )
        .unwrap();
    assert!(early.deleted.is_empty());
    assert_eq!(
        early
            .kept
            .iter()
            .map(|k| (k.entry.id.as_str(), &k.reason))
            .collect::<Vec<_>>(),
        [
            ("fresh", &KeptReason::WithinRetention),
            (
                "keep-me",
                &KeptReason::NamedException("user asked to keep this project".into())
            ),
            ("old", &KeptReason::WithinRetention),
        ]
    );

    // Day 7: exactly the entry whose seven declared days elapsed is purged.
    let report = governance
        .sweep_expired(
            DeletionRequest {
                account: "a".into(),
                reason: "retention sweep".into(),
            },
            7,
        )
        .unwrap();
    assert_eq!(ids(&report.deleted), ["old"]);
    assert!(report.failures.is_empty());
    assert!(governance.get("a", "old").is_none());
    assert!(governance.get("a", "fresh").is_some());
    assert!(governance.get("a", "keep-me").is_some());
    assert!(
        !governance.is_deleted("a"),
        "a sweep is not an account deletion"
    );
}

// spectra-scenario: data-governance / The second deletion changes nothing
#[test]
fn a_held_purge_is_reported_as_a_failure_not_silently_skipped() {
    let mut governance = seeded();
    let mut held = entry("a", "held-cache", DataKind::Cache);
    held.purge_held = true;
    must_store(&mut governance, held);
    assert_eq!(governance.claim("a", "cut"), Ok(true));

    let report = governance.delete(delete_a()).unwrap();
    assert_eq!(ids(&report.deleted), ["cache", "deriv", "orig"]);
    assert_eq!(report.released_claims, ["cut"]);
    assert_eq!(report.failures.len(), 1);
    assert_eq!(report.failures[0].entry.id, "held-cache");
    assert_eq!(report.failures[0].reason, FailureReason::PurgeHeld);
    // Even though its bytes are held, the tombstone means it is not served.
    assert!(governance.is_deleted("a"));
    assert_eq!(governance.serve("a", "held-cache"), Err(Error::Deleted));
    assert!(governance.get("a", "held-cache").is_none());

    // The tombstone answers like a missing account and changes no entry.
    assert!(!governance.release_hold("a", "held-cache"));
    // A repeated deletion while the hold remains reports the failure, never
    // a success and never a second deletion.
    let still = governance.delete(delete_a()).unwrap();
    assert!(still.already_deleted);
    assert!(still.deleted.is_empty());
    assert!(still.retried.is_empty());
    assert_eq!(still.failures.len(), 1);
    assert_eq!(still.failures[0].entry.id, "held-cache");
    // Once the holder releases the hold outside the registry, the retry
    // purges it and reports it as a retry, not as another deletion.
    governance
        .entries
        .get_mut(&("a".to_owned(), "held-cache".to_owned()))
        .expect("held entry")
        .purge_held = false;
    let retry = governance.delete(delete_a()).unwrap();
    assert!(retry.already_deleted);
    assert!(retry.deleted.is_empty());
    assert!(retry.failures.is_empty());
    assert_eq!(ids(&retry.retried), ["held-cache"]);
    assert!(governance.get("a", "held-cache").is_none());
}

// spectra-scenario: data-governance / A cache hit is refused
#[test]
fn kept_entries_are_retained_but_not_served_after_deletion() {
    let mut governance = seeded();
    let mut kept = entry("a", "keep-me", DataKind::Original);
    kept.keep_exception = Some("user asked to keep this project".into());
    must_store(&mut governance, kept);
    must_store(
        &mut governance,
        entry("a", "export", DataKind::LocalProduct),
    );

    let report = governance.delete(delete_a()).unwrap();
    assert_eq!(ids(&report.deleted), ["cache", "deriv", "orig"]);
    // The report names the deleted entries without their payloads:
    // `EntrySummary` has no payload field to hand the content back in.
    assert_eq!(
        report.deleted,
        [
            summary("a", "cache", DataKind::Cache),
            summary("a", "deriv", DataKind::Derivative),
            summary("a", "orig", DataKind::Original),
        ]
    );
    assert_eq!(
        report
            .kept
            .iter()
            .map(|k| k.entry.id.as_str())
            .collect::<Vec<_>>(),
        ["export", "keep-me"]
    );
    // Retained is not served: every hit for the deleted account is refused,
    // for a cache fact, a named exception, and a local finished file alike.
    for id in ["cache", "keep-me", "export"] {
        assert_eq!(governance.serve("a", id), Err(Error::Deleted), "{id}");
        assert!(governance.get("a", id).is_none(), "{id}");
    }
    // B is untouched by all of this.
    assert!(governance.serve("b", "cache").unwrap().is_some());
}

// spectra-scenario: data-governance / Another account keeps its data
#[test]
fn protected_entries_are_byte_for_byte_unchanged_after_deletion() {
    let mut governance = seeded();
    must_store(
        &mut governance,
        entry("a", "export", DataKind::LocalProduct),
    );
    must_store(
        &mut governance,
        entry("a", "project", DataKind::ProjectFile),
    );
    // This test module lives inside the registry, so it can compare the
    // stored entries themselves — payload included — across a deletion.
    // Public reads stay refused either way; nothing here adds a way back in.
    let before: Vec<Entry> = ["export", "project"]
        .iter()
        .map(|id| governance.entries[&("a".to_owned(), (*id).to_owned())].clone())
        .collect();
    assert_eq!(before[0].payload, "a:export");
    assert_eq!(before[1].payload, "a:project");

    let first = governance.delete(delete_a()).unwrap();
    let after: Vec<Entry> = ["export", "project"]
        .iter()
        .map(|id| governance.entries[&("a".to_owned(), (*id).to_owned())].clone())
        .collect();
    assert_eq!(after, before);
    assert!(
        first
            .deleted
            .iter()
            .all(|e| !matches!(e.kind, DataKind::LocalProduct | DataKind::ProjectFile))
    );
    assert_eq!(governance.serve("a", "export"), Err(Error::Deleted));
    assert!(governance.get("a", "project").is_none());

    // A repeated deletion still leaves both entries exactly as they were.
    governance.delete(delete_a()).unwrap();
    let twice: Vec<Entry> = ["export", "project"]
        .iter()
        .map(|id| governance.entries[&("a".to_owned(), (*id).to_owned())].clone())
        .collect();
    assert_eq!(twice, before);
}

#[test]
fn invalid_input_is_refused_atomically() {
    let mut governance = DataGovernance::default();
    for bad in ["", " ", " a", "a ", "a\nb"] {
        let mut e = entry("a", "x", DataKind::Cache);
        e.account = bad.into();
        assert_eq!(governance.store(e), Err(Error::InvalidAccount), "{bad:?}");
        let mut e = entry("a", "x", DataKind::Cache);
        e.id = bad.into();
        assert_eq!(governance.store(e), Err(Error::InvalidId), "{bad:?}");
        assert_eq!(
            governance.delete(DeletionRequest {
                account: bad.into(),
                reason: "r".into(),
            }),
            Err(Error::InvalidAccount),
            "{bad:?}"
        );
        assert_eq!(governance.claim(bad, "cut"), Err(Error::InvalidAccount));
        assert_eq!(governance.revoke(bad), Err(Error::InvalidAccount));
    }
    for blank in ["", " ", "reason ", "r\nx"] {
        assert_eq!(
            governance.delete(DeletionRequest {
                account: "a".into(),
                reason: blank.into(),
            }),
            Err(Error::InvalidReason),
            "{blank:?}"
        );
    }
    let mut overflow = entry("a", "x", DataKind::Cache);
    overflow.stored_day = u64::MAX;
    overflow.retention = Retention { days: 1 };
    assert_eq!(governance.store(overflow), Err(Error::InvalidRetention));

    // A conflicting id refuses atomically; an exact replay is a no-op.
    must_store(&mut governance, entry("a", "x", DataKind::Cache));
    assert_eq!(
        governance.store(entry("a", "x", DataKind::Cache)),
        Ok(false)
    );
    let mut changed = entry("a", "x", DataKind::Cache);
    changed.payload = "different".into();
    assert_eq!(governance.store(changed), Err(Error::Conflict));
    assert_eq!(
        governance.get("a", "x").map(|e| e.payload.as_str()),
        Some("a:x")
    );
    assert_eq!(governance, {
        let mut want = DataGovernance::default();
        must_store(&mut want, entry("a", "x", DataKind::Cache));
        want
    });
}

#[test]
fn release_hold_after_deletion_matches_a_missing_account() {
    let mut governance = DataGovernance::default();
    let mut held = entry("a", "held", DataKind::Cache);
    held.purge_held = true;
    must_store(&mut governance, held);
    governance.delete(delete_a()).expect("deletes");
    assert!(
        !governance.release_hold("a", "held"),
        "a deleted account answers like one that never existed"
    );
    let second = governance.delete(delete_a()).expect("deletes again");
    assert!(
        second.deleted.is_empty(),
        "a deleted account never yields new deletions: {:?}",
        second.deleted
    );
    assert_eq!(second.failures.len(), 1, "the held entry is still held");
}

#[test]
fn sweeping_a_deleted_account_reports_no_new_work() {
    let mut governance = DataGovernance::default();
    let mut held = entry("a", "held", DataKind::Cache);
    held.purge_held = true;
    must_store(&mut governance, held);
    let mut named = entry("a", "named", DataKind::Derivative);
    named.keep_exception = Some("user asked to keep it".into());
    must_store(&mut governance, named);
    governance.delete(delete_a()).expect("deletes");
    let report = governance
        .sweep_expired(delete_a(), u64::MAX)
        .expect("sweeps");
    assert!(report.already_deleted, "the tombstone is reported");
    assert!(report.deleted.is_empty(), "nothing is deleted again");
    assert!(
        report.failures.is_empty(),
        "nothing is purged again: {:?}",
        report.failures
    );
    assert!(
        report
            .kept
            .iter()
            .all(|kept| kept.reason == KeptReason::AlreadyDeleted),
        "every entry is counted as already deleted: {:?}",
        report.kept
    );
    assert!(governance.is_deleted("a"), "the account is not revived");
    assert!(governance.serve("a", "held").is_err(), "nothing is served");
}
