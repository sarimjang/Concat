// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Local data governance: revocation and deletion are different operations.
//!
//! Closing a project releases its claim and nothing else; revoking an
//! account stops new work and releases its claims while its history stays;
//! deleting an account makes its originals, caches and derivatives
//! unreachable, so no cache hit is served and no late result is delivered
//! afterwards. A local finished product and the user's own project files
//! are never deleted by this registry, and every retention exception is
//! kept only with a named reason. This in-memory registry neither persists
//! data nor contacts a platform, and it does not change the meaning of any
//! project's ownership claim.

use std::collections::{BTreeMap, BTreeSet};

/// How long an entry is kept. Supplied by the caller at store time; there is
/// deliberately no default, so nothing is kept under a hidden period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// Retention length in caller-supplied days, counted from `stored_day`.
    pub days: u64,
}

/// Which class of account data an entry is. The last two classes are the
/// user's own local files: they are registered here so a deletion can report
/// them as kept, never so it can remove them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataKind {
    /// The account's original material.
    Original,
    /// A cached fact derived from original material.
    Cache,
    /// A derivative produced from the account's data.
    Derivative,
    /// A finished product already exported on this machine.
    LocalProduct,
    /// The user's own project file.
    ProjectFile,
}

impl DataKind {
    /// Whether this kind is the user's local file, which governance never
    /// deletes.
    pub fn is_protected(self) -> bool {
        matches!(self, Self::LocalProduct | Self::ProjectFile)
    }
}

/// Why an operation was refused. A refusal never mutates the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The account name is empty, untrimmed, or holds a control character.
    InvalidAccount,
    /// An entry, project or lookup id is empty, untrimmed, or holds a
    /// control character.
    InvalidId,
    /// A deletion reason is empty, untrimmed, or holds a control character.
    InvalidReason,
    /// A keep exception was named without a reason.
    InvalidException,
    /// `stored_day` plus the retention length overflows.
    InvalidRetention,
    /// The account was revoked; new work for it is refused.
    Revoked,
    /// The account was deleted; nothing for it is stored, claimed or served.
    Deleted,
    /// The entry id already names different data for this account.
    Conflict,
}

/// An entry as supplied by its producer, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    /// Account (authoriser) the data belongs to.
    pub account: String,
    /// Entry identifier scoped to the account.
    pub id: String,
    /// Class of the data.
    pub kind: DataKind,
    /// The fact or payload being governed.
    pub payload: String,
    /// Caller-supplied day the entry was stored, on the caller's day count.
    pub stored_day: u64,
    /// Declared retention; always supplied, never defaulted.
    pub retention: Retention,
    /// Named reason this entry is kept even when its account is deleted,
    /// e.g. the user asked to keep the project. `None` is the ordinary case.
    pub keep_exception: Option<String>,
    /// An external holder currently prevents purging this entry. A deletion
    /// still tombstones the account, reports the failure, and retries on a
    /// later run once the hold is released.
    pub purge_held: bool,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Account (authoriser) the data belongs to.
    pub account: String,
    /// Entry identifier scoped to the account.
    pub id: String,
    /// Class of the data.
    pub kind: DataKind,
    /// The fact or payload being governed.
    pub payload: String,
    /// Caller-supplied day the entry was stored, on the caller's day count.
    pub stored_day: u64,
    /// Declared retention; always supplied, never defaulted.
    pub retention: Retention,
    /// Named reason this entry is kept even when its account is deleted.
    pub keep_exception: Option<String>,
    /// An external holder currently prevents purging this entry.
    pub purge_held: bool,
}

impl Entry {
    fn from_new_ref(entry: &NewEntry) -> Entry {
        Entry {
            account: entry.account.clone(),
            id: entry.id.clone(),
            kind: entry.kind,
            payload: entry.payload.clone(),
            stored_day: entry.stored_day,
            retention: entry.retention,
            keep_exception: entry.keep_exception.clone(),
            purge_held: entry.purge_held,
        }
    }

    fn from_new(entry: NewEntry) -> Entry {
        Entry::from_new_ref(&entry)
    }

    /// Whether retention has elapsed at `now_day` on the caller's day count.
    fn expired(&self, now_day: u64) -> bool {
        self.stored_day.saturating_add(self.retention.days) <= now_day
    }
}

/// What a deletion run will do, and why. The caller names the account and
/// the reason on every run; there is no silent or default deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionRequest {
    /// The one account to delete. Another account is never touched.
    pub account: String,
    /// Named reason for this deletion run.
    pub reason: String,
}

/// Why an entry survived a deletion or expiry run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptReason {
    /// The user named this exception; the string is that reason.
    NamedException(String),
    /// The user's own local file, which governance never deletes.
    ProtectedKind(DataKind),
    /// Its declared retention has not elapsed yet (expiry sweep only).
    WithinRetention,
    /// Its account was already deleted, so the entry is unreachable and the
    /// sweep neither purges nor revives it.
    AlreadyDeleted,
}

/// Why an entry could not be purged in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureReason {
    /// An external holder still prevents purging it.
    PurgeHeld,
}

/// An entry as a deletion or expiry report names it: identity, class and
/// retention only. A report never carries the entry's payload, so reporting
/// a deletion does not hand the deleted content back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntrySummary {
    /// Account (authoriser) the data belongs to.
    pub account: String,
    /// Entry identifier scoped to the account.
    pub id: String,
    /// Class of the data.
    pub kind: DataKind,
    /// Caller-supplied day the entry was stored, on the caller's day count.
    pub stored_day: u64,
    /// Declared retention; always supplied, never defaulted.
    pub retention: Retention,
}

impl From<&Entry> for EntrySummary {
    fn from(entry: &Entry) -> Self {
        EntrySummary {
            account: entry.account.clone(),
            id: entry.id.clone(),
            kind: entry.kind,
            stored_day: entry.stored_day,
            retention: entry.retention,
        }
    }
}

/// An entry a run tried but failed to purge. It is reported, never silent,
/// and the account stays tombstoned so it is not served meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The entry that could not be purged.
    pub entry: EntrySummary,
    /// Why the purge failed.
    pub reason: FailureReason,
}

/// An entry a run kept, with the reason it was kept. Kept is not served:
/// after an account deletion no entry of that account is reachable, kept
/// exceptions and local files included; they survive in the registry and
/// are re-reported by a repeated run instead of being purged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The surviving entry, named without its payload.
    pub entry: EntrySummary,
    /// Why it survived.
    pub reason: KeptReason,
}

/// Everything one deletion or expiry run did, in entry-id order. A close
/// is not a deletion and never produces this report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionReport {
    /// Account the run was scoped to.
    pub account: String,
    /// Named reason for the run.
    pub reason: String,
    /// Entries purged by this run, named without their payloads. Empty
    /// when a repeated run changes nothing.
    pub deleted: Vec<EntrySummary>,
    /// Entries of an already deleted account that a repeated run purged
    /// once their purge hold was gone. A retry is not another deletion:
    /// they never enter `deleted` and never revive the account.
    pub retried: Vec<EntrySummary>,
    /// Entries kept, each with its reason.
    pub kept: Vec<Kept>,
    /// Entries a purge was attempted on but failed, each with its reason.
    pub failures: Vec<Failed>,
    /// Open project claims this run released. Closing also releases a
    /// claim, but does not delete anything.
    pub released_claims: Vec<String>,
    /// Whether the account was already deleted before this run.
    pub already_deleted: bool,
}

/// What happened to a result that arrived after its work was queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Stored (or already stored identically).
    Accepted,
    /// The account is deleted; the result was discarded, not delivered.
    DroppedDeleted,
    /// The account is revoked; the result was discarded.
    DroppedRevoked,
    /// The entry id already names different data; discarded.
    DroppedConflict,
}

/// Per-account local data, its open claims, and its revocation and deletion
/// tombstones. Keyed by account everywhere, so one account's deletion can
/// never reach another account's entries.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct DataGovernance {
    entries: BTreeMap<(String, String), Entry>,
    claims: BTreeSet<(String, String)>,
    revoked: BTreeSet<String>,
    deleted: BTreeSet<String>,
}

fn named(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

fn validate_new(entry: &NewEntry) -> Result<(), Error> {
    if !named(&entry.account) {
        return Err(Error::InvalidAccount);
    }
    if !named(&entry.id) {
        return Err(Error::InvalidId);
    }
    if entry
        .keep_exception
        .as_deref()
        .is_some_and(|reason| !named(reason))
    {
        return Err(Error::InvalidException);
    }
    if entry.stored_day.checked_add(entry.retention.days).is_none() {
        return Err(Error::InvalidRetention);
    }
    Ok(())
}

fn kept_reason(entry: &Entry, within_retention: bool) -> Option<KeptReason> {
    if let Some(reason) = &entry.keep_exception {
        Some(KeptReason::NamedException(reason.clone()))
    } else if entry.kind.is_protected() {
        Some(KeptReason::ProtectedKind(entry.kind))
    } else if within_retention {
        Some(KeptReason::WithinRetention)
    } else {
        None
    }
}

impl DataGovernance {
    /// Store new data for an account. Returns false on an exact replay.
    ///
    /// # Errors
    /// Refuses invalid names, a blank exception reason, an overflowing
    /// retention, a revoked or deleted account, and an id already naming
    /// different data. A refusal stores nothing.
    pub fn store(&mut self, entry: NewEntry) -> Result<bool, Error> {
        validate_new(&entry)?;
        if self.deleted.contains(&entry.account) {
            return Err(Error::Deleted);
        }
        if self.revoked.contains(&entry.account) {
            return Err(Error::Revoked);
        }
        let key = (entry.account.clone(), entry.id.clone());
        if let Some(existing) = self.entries.get(&key) {
            return if existing_matches(existing, &entry) {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        self.entries.insert(key, Entry::from_new(entry));
        Ok(true)
    }

    /// Deliver a result that finished after it was queued. After a deletion
    /// (or revocation) the result is discarded instead of delivered, so
    /// deleted data can never come back through late work.
    ///
    /// # Errors
    /// Only invalid input is an error; a merely late result is dropped.
    pub fn deliver_late(&mut self, entry: NewEntry) -> Result<Delivery, Error> {
        validate_new(&entry)?;
        if self.deleted.contains(&entry.account) {
            return Ok(Delivery::DroppedDeleted);
        }
        if self.revoked.contains(&entry.account) {
            return Ok(Delivery::DroppedRevoked);
        }
        let key = (entry.account.clone(), entry.id.clone());
        if let Some(existing) = self.entries.get(&key) {
            return Ok(if existing_matches(existing, &entry) {
                Delivery::Accepted
            } else {
                Delivery::DroppedConflict
            });
        }
        self.entries.insert(key, Entry::from_new(entry));
        Ok(Delivery::Accepted)
    }

    /// The stored entry, if any. No entry of a deleted account is
    /// reachable here, even a kept one or one a purge hold still retains.
    pub fn get(&self, account: &str, id: &str) -> Option<&Entry> {
        if self.deleted.contains(account) {
            return None;
        }
        self.entries.get(&(account.to_owned(), id.to_owned()))
    }

    /// Serve a cached fact. After a deletion every hit for the account is
    /// refused, without exception: kept entries are retained and reported,
    /// never served.
    ///
    /// # Errors
    /// `Error::Deleted` for any hit of a deleted account, and
    /// `Error::InvalidAccount` / `Error::InvalidId` for bad names.
    pub fn serve(&self, account: &str, id: &str) -> Result<Option<&Entry>, Error> {
        if !named(account) {
            return Err(Error::InvalidAccount);
        }
        if !named(id) {
            return Err(Error::InvalidId);
        }
        if self.deleted.contains(account) {
            return Err(Error::Deleted);
        }
        Ok(self.entries.get(&(account.to_owned(), id.to_owned())))
    }

    /// Claim a project for an account. Returns false if the claim already
    /// exists.
    ///
    /// # Errors
    /// Refuses invalid names, and a revoked or deleted account.
    pub fn claim(&mut self, account: &str, project: &str) -> Result<bool, Error> {
        if !named(account) {
            return Err(Error::InvalidAccount);
        }
        if !named(project) {
            return Err(Error::InvalidId);
        }
        if self.deleted.contains(account) {
            return Err(Error::Deleted);
        }
        if self.revoked.contains(account) {
            return Err(Error::Revoked);
        }
        Ok(self.claims.insert((account.to_owned(), project.to_owned())))
    }

    /// Close a claimed project: release its claim only. History, caches and
    /// derivatives stay exactly where they were until a deletion, and a
    /// close is never reported as a deletion. Returns true if a claim was
    /// released.
    pub fn close(&mut self, account: &str, project: &str) -> bool {
        self.claims
            .remove(&(account.to_owned(), project.to_owned()))
    }

    /// Open claims of an account, in project order.
    pub fn claims(&self, account: &str) -> Vec<String> {
        self.claims
            .iter()
            .filter(|(owner, _)| owner == account)
            .map(|(_, project)| project.clone())
            .collect()
    }

    /// Revoke an account: stop new work and release its claims, keeping all
    /// of its history and caches until a deletion. Returns false if the
    /// account was already revoked.
    ///
    /// # Errors
    /// Refuses an invalid name or an already deleted account.
    pub fn revoke(&mut self, account: &str) -> Result<bool, Error> {
        if !named(account) {
            return Err(Error::InvalidAccount);
        }
        if self.deleted.contains(account) {
            return Err(Error::Deleted);
        }
        self.release_claims(account);
        Ok(self.revoked.insert(account.to_owned()))
    }

    /// Release an external purge hold on one entry, so a later deletion run
    /// can purge it. Returns true if a held entry was released.
    pub fn release_hold(&mut self, account: &str, id: &str) -> bool {
        // A deleted account is a tombstone: its entries are unreachable, so
        // this answers like a missing account and changes nothing.
        if self.deleted.contains(account) {
            return false;
        }
        match self.entries.get_mut(&(account.to_owned(), id.to_owned())) {
            Some(entry) if entry.purge_held => {
                entry.purge_held = false;
                true
            }
            _ => false,
        }
    }

    /// Whether the account is revoked (and not deleted).
    pub fn is_revoked(&self, account: &str) -> bool {
        self.revoked.contains(account) && !self.deleted.contains(account)
    }

    /// Whether the account has been deleted and tombstoned.
    pub fn is_deleted(&self, account: &str) -> bool {
        self.deleted.contains(account)
    }

    /// Delete one account's originals, caches and derivatives, releasing
    /// its claims. Another account's data and the user's local files are
    /// untouched; named exceptions and local files are reported as kept.
    /// Repeating the deletion changes nothing and revives nothing.
    ///
    /// # Errors
    /// Refuses an invalid account or a blank reason before changing
    /// anything.
    pub fn delete(&mut self, request: DeletionRequest) -> Result<DeletionReport, Error> {
        self.validate_request(&request)?;
        let account = request.account.clone();
        let mut report = DeletionReport {
            account: account.clone(),
            reason: request.reason,
            deleted: Vec::new(),
            retried: Vec::new(),
            kept: Vec::new(),
            failures: Vec::new(),
            released_claims: self.release_claims(&account),
            already_deleted: self.deleted.contains(&account),
        };
        self.revoked.remove(&account);
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|(owner, _)| owner == &account)
            .cloned()
            .collect();
        for key in keys {
            let entry = self.entries.get(&key).expect("listed entry").clone();
            if let Some(reason) = kept_reason(&entry, false) {
                report.kept.push(Kept {
                    entry: EntrySummary::from(&entry),
                    reason,
                });
            } else if entry.purge_held {
                report.failures.push(Failed {
                    entry: EntrySummary::from(&entry),
                    reason: FailureReason::PurgeHeld,
                });
            } else {
                let removed = self.entries.remove(&key).expect("listed entry");
                // A repeated deletion retries the purge of what a hold kept:
                // it is reported as a retry, never as another deletion.
                if report.already_deleted {
                    report.retried.push(EntrySummary::from(&removed));
                } else {
                    report.deleted.push(EntrySummary::from(&removed));
                }
            }
        }
        self.deleted.insert(account);
        Ok(report)
    }

    /// Purge the entries of one account whose declared retention has
    /// elapsed by `now_day`, reporting kept and failed entries exactly as
    /// [`Self::delete`] does. Expiry never touches a protected kind or a
    /// named exception.
    ///
    /// # Errors
    /// Refuses an invalid account or a blank reason before changing
    /// anything.
    pub fn sweep_expired(
        &mut self,
        request: DeletionRequest,
        now_day: u64,
    ) -> Result<DeletionReport, Error> {
        self.validate_request(&request)?;
        let account = request.account.clone();
        let already_deleted = self.deleted.contains(&account);
        let mut report = DeletionReport {
            account: account.clone(),
            reason: request.reason,
            deleted: Vec::new(),
            retried: Vec::new(),
            kept: Vec::new(),
            failures: Vec::new(),
            released_claims: Vec::new(),
            already_deleted,
        };
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|(owner, _)| owner == &account)
            .cloned()
            .collect();
        if already_deleted {
            // Nothing of a deleted account is served or purged again: every
            // remaining entry is counted as already deleted, never as a new
            // deletion, a failure to retry, or a revival.
            for key in keys {
                let entry = self.entries.get(&key).expect("listed entry");
                report.kept.push(Kept {
                    entry: EntrySummary::from(entry),
                    reason: KeptReason::AlreadyDeleted,
                });
            }
            return Ok(report);
        }
        for key in keys {
            let entry = self.entries.get(&key).expect("listed entry").clone();
            if let Some(reason) = kept_reason(&entry, !entry.expired(now_day)) {
                report.kept.push(Kept {
                    entry: EntrySummary::from(&entry),
                    reason,
                });
            } else if entry.purge_held {
                report.failures.push(Failed {
                    entry: EntrySummary::from(&entry),
                    reason: FailureReason::PurgeHeld,
                });
            } else {
                let removed = self.entries.remove(&key).expect("listed entry");
                report.deleted.push(EntrySummary::from(&removed));
            }
        }
        Ok(report)
    }

    fn validate_request(&self, request: &DeletionRequest) -> Result<(), Error> {
        if !named(&request.account) {
            return Err(Error::InvalidAccount);
        }
        if !named(&request.reason) {
            return Err(Error::InvalidReason);
        }
        Ok(())
    }

    fn release_claims(&mut self, account: &str) -> Vec<String> {
        let projects: Vec<_> = self
            .claims
            .iter()
            .filter(|(owner, _)| owner == account)
            .map(|(_, project)| project.clone())
            .collect();
        for project in &projects {
            self.claims.remove(&(account.to_owned(), project.clone()));
        }
        projects
    }
}

fn existing_matches(entry: &Entry, supplied: &NewEntry) -> bool {
    Entry::from_new_ref(supplied) == *entry
}

#[cfg(test)]
mod tests;
