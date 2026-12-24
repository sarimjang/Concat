// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Request identity: who a connection is, as the transport authenticated it.
//!
//! A [`RequestIdentity`] is never built from a request's fields. The only
//! public constructors are [`transport_identity`] (the transport
//! terminator's decision) and [`RequestIdentity::owner`] for the explicit
//! shared-token mode. A payload's `actorId` is not a field of anything
//! here, so it cannot be read, let alone trusted.
//!
//! Delegation is an opaque, server-signed credential. It may only narrow
//! the grantor's entries and project scope, it expires, it is revocable,
//! and its depth and count are bounded. Delivery is checked again at hand
//! over, and queued content for a revoked or expired identity is dropped.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::authority::{EntryPoint, Principal};

/// The largest delegation chain this build accepts by default.
pub const MAX_DELEGATION_DEPTH: u8 = 3;

/// A project scope named by a delegation. Project ids are canonical folder
/// paths.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectScope {
    /// Every project the grantor can reach.
    All,
    /// Exactly these projects.
    Only(BTreeSet<String>),
}

impl ProjectScope {
    /// Whether this scope reaches `project`.
    pub fn covers(&self, project: &str) -> bool {
        match self {
            ProjectScope::All => true,
            ProjectScope::Only(projects) => projects.contains(project),
        }
    }

    /// Whether this scope is inside `outer`.
    pub fn narrows(&self, outer: &ProjectScope) -> bool {
        match (self, outer) {
            (_, ProjectScope::All) => true,
            (ProjectScope::All, ProjectScope::Only(_)) => false,
            (ProjectScope::Only(inner), ProjectScope::Only(outer)) => inner.is_subset(outer),
        }
    }
}

/// How an identity came to be.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IdentityKind {
    /// The process that holds the window, through the shared token.
    Owner,
    /// A delegated caller, with the chain it came from.
    Delegated {
        /// Who issued it.
        grantor: Principal,
        /// The credential's unique id.
        delegation_id: String,
        /// When it stops being usable, in seconds since the Unix epoch.
        expires_at: u64,
        /// 1 for a delegation from the owner, then one more per hop.
        depth: u8,
    },
}

/// An authenticated caller. Its fields are private: it is made by the
/// transport terminator, never by a message.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RequestIdentity {
    principal: Principal,
    kind: IdentityKind,
    entries: BTreeSet<EntryPoint>,
    project: ProjectScope,
}

impl RequestIdentity {
    /// The explicit shared-token mode: one token, one caller, the owner.
    /// There is no delegation in this mode, and delegated entry points are
    /// refused because no delegated identity can exist.
    pub fn owner() -> Self {
        RequestIdentity {
            principal: Principal::Owner,
            kind: IdentityKind::Owner,
            entries: EntryPoint::ALL.into_iter().collect(),
            project: ProjectScope::All,
        }
    }

    /// The principal, for ledger and receipt partitioning.
    pub fn principal(&self) -> &Principal {
        &self.principal
    }

    /// How this identity came to be.
    pub fn kind(&self) -> &IdentityKind {
        &self.kind
    }

    /// The entries it may use.
    pub fn entries(&self) -> &BTreeSet<EntryPoint> {
        &self.entries
    }

    /// The projects it may reach.
    pub fn project(&self) -> &ProjectScope {
        &self.project
    }

    /// Whether it is the owner.
    pub fn is_owner(&self) -> bool {
        matches!(self.kind, IdentityKind::Owner)
    }

    /// The delegation id, when delegated.
    pub fn delegation_id(&self) -> Option<&str> {
        match &self.kind {
            IdentityKind::Delegated { delegation_id, .. } => Some(delegation_id),
            IdentityKind::Owner => None,
        }
    }

    /// When it expires; the owner does not.
    pub fn expires_at(&self) -> Option<u64> {
        match &self.kind {
            IdentityKind::Delegated { expires_at, .. } => Some(*expires_at),
            IdentityKind::Owner => None,
        }
    }

    /// Whether `now` is past its expiry.
    pub fn is_expired(&self, now: u64) -> bool {
        self.expires_at().is_some_and(|expires| now >= expires)
    }

    /// The delegation depth: 0 for the owner.
    pub fn depth(&self) -> u8 {
        match &self.kind {
            IdentityKind::Owner => 0,
            IdentityKind::Delegated { depth, .. } => *depth,
        }
    }

    /// Whether one entry is open to it, regardless of project or expiry.
    pub fn may(&self, entry: EntryPoint) -> bool {
        self.is_owner() || self.entries.contains(&entry)
    }

    /// Checks one entry at delivery time: identity, entry, expiry and
    /// project scope.
    pub fn authorize(
        &self,
        entry: EntryPoint,
        now: u64,
        project: Option<&str>,
    ) -> Result<(), IdentityError> {
        if self.is_expired(now) {
            return Err(IdentityError::Expired);
        }
        if !self.may(entry) {
            return Err(IdentityError::NotGranted(entry));
        }
        if let Some(project) = project
            && !self.project.covers(project)
        {
            return Err(IdentityError::OutOfProject);
        }
        Ok(())
    }
}

/// The signed body of a delegation. The signature covers exactly this, in
/// this field order, so a verifier and issuer agree on the bytes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DelegationBody<'a> {
    version: u8,
    id: &'a str,
    grantor: &'a Principal,
    subject: &'a Principal,
    entries: &'a BTreeSet<EntryPoint>,
    project: &'a ProjectScope,
    issued_at: u64,
    expires_at: u64,
    depth: u8,
}

/// A delegation credential. It is presented by the transport, not by a
/// request, and it carries no identity claim of its own beyond the signed
/// body.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Delegation {
    /// The body's format version; 1.
    pub version: u8,
    /// A unique id, used for replay and revocation.
    pub id: String,
    /// Who issued it.
    pub grantor: Principal,
    /// Who it is for.
    pub subject: Principal,
    /// What it may use.
    pub entries: BTreeSet<EntryPoint>,
    /// Which projects it may reach.
    pub project: ProjectScope,
    /// Seconds since the Unix epoch.
    pub issued_at: u64,
    /// Seconds since the Unix epoch; exclusive.
    pub expires_at: u64,
    /// 1 from the owner; one more per hop.
    pub depth: u8,
    /// Hex-encoded server signature over [`Delegation::canonical_bytes`].
    pub signature: String,
}

impl Delegation {
    /// The bytes the server signs: the body without the signature.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&DelegationBody {
            version: self.version,
            id: &self.id,
            grantor: &self.grantor,
            subject: &self.subject,
            entries: &self.entries,
            project: &self.project,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            depth: self.depth,
        })
        .expect("a delegation body serialises")
    }
}

/// Checks a server signature. The real one is HMAC-SHA256 in `concat-host`;
/// this crate only needs the shape so it stays dependency-free.
pub trait CredentialVerifier {
    /// Whether `signature_hex` is the server's signature of `message`.
    fn verify(&self, message: &[u8], signature_hex: &str) -> bool;
}

/// Why an identity was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IdentityError {
    /// The signature is missing or not the server's.
    BadSignature,
    /// The credential is not valid yet.
    NotYetValid,
    /// The credential has expired.
    Expired,
    /// The grantor is not the one the body names.
    WrongGrantor,
    /// The delegation asks for more than the grantor has.
    Widened,
    /// The chain is deeper than the bound.
    DepthExceeded,
    /// The id was seen before with a different body.
    ReplayedId,
    /// A finite bound is full.
    ResourceLimit,
    /// The id was revoked.
    Revoked,
    /// The subject is the grantor.
    SelfDelegation,
    /// The id is empty.
    EmptyId,
    /// The entry is not in the identity's grant.
    NotGranted(EntryPoint),
    /// The project is outside the identity's scope.
    OutOfProject,
    /// This server is not configured to accept delegation.
    NoDelegationAuthority,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentityError::BadSignature => {
                f.write_str("the delegation signature is not the server's")
            }
            IdentityError::NotYetValid => f.write_str("the delegation is not valid yet"),
            IdentityError::Expired => f.write_str("the delegation has expired"),
            IdentityError::WrongGrantor => {
                f.write_str("the delegation's grantor is not the caller")
            }
            IdentityError::Widened => f.write_str("the delegation widens its grantor's scope"),
            IdentityError::DepthExceeded => f.write_str("the delegation chain is too deep"),
            IdentityError::ReplayedId => f.write_str("the delegation id was used for another body"),
            IdentityError::ResourceLimit => f.write_str("the delegation limit is full"),
            IdentityError::Revoked => f.write_str("the delegation is revoked"),
            IdentityError::SelfDelegation => f.write_str("a principal cannot delegate to itself"),
            IdentityError::EmptyId => f.write_str("the delegation has no id"),
            IdentityError::NotGranted(entry) => write!(f, "the entry {entry:?} is not granted"),
            IdentityError::OutOfProject => f.write_str("the project is outside the scope"),
            IdentityError::NoDelegationAuthority => {
                f.write_str("this server has no delegation authority configured")
            }
        }
    }
}

impl std::error::Error for IdentityError {}

/// Finite identity resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityLimits {
    /// Delegations retained for the epoch.
    pub max_delegations: usize,
    /// The longest accepted chain.
    pub max_depth: u8,
    /// The largest request body.
    pub max_request_bytes: usize,
    /// The largest prepared document.
    pub max_prepared_bytes: usize,
    /// How long a prepared document lives.
    pub prepared_ttl: u64,
    /// Receipts retained per principal.
    pub max_receipts: usize,
    /// Events queued for one caller.
    pub max_events: usize,
}

impl Default for IdentityLimits {
    fn default() -> Self {
        IdentityLimits {
            max_delegations: 64,
            max_depth: MAX_DELEGATION_DEPTH,
            max_request_bytes: 16 * 1024,
            max_prepared_bytes: 4 * 1024 * 1024,
            prepared_ttl: 300,
            max_receipts: 256,
            max_events: 1024,
        }
    }
}

/// The delegations this epoch has seen, and which are revoked. Bounded.
#[derive(Debug)]
pub struct DelegationRegistry {
    issued: BTreeMap<String, RequestIdentity>,
    bodies: BTreeMap<String, String>,
    revoked: BTreeSet<String>,
    limits: IdentityLimits,
}

impl DelegationRegistry {
    /// An empty registry with the given bounds.
    pub fn new(limits: IdentityLimits) -> Self {
        DelegationRegistry {
            issued: BTreeMap::new(),
            bodies: BTreeMap::new(),
            revoked: BTreeSet::new(),
            limits,
        }
    }

    /// The advertised bounds.
    pub fn limits(&self) -> &IdentityLimits {
        &self.limits
    }

    /// Revokes one id for the rest of the epoch. Returns whether it was known.
    pub fn revoke(&mut self, id: &str) -> bool {
        self.revoked.insert(id.to_owned());
        self.issued.remove(id).is_some()
    }

    /// Whether an id is revoked.
    pub fn is_revoked(&self, id: &str) -> bool {
        self.revoked.contains(id)
    }

    /// How many delegations are retained.
    pub fn len(&self) -> usize {
        self.issued.len()
    }

    /// Whether none are.
    pub fn is_empty(&self) -> bool {
        self.issued.is_empty()
    }

    /// Accepts a signed delegation from `grantor` at `now`, or refuses it.
    /// A retry of the same id and body returns the same identity; the same
    /// id with another body is refused.
    pub fn accept(
        &mut self,
        delegation: &Delegation,
        verifier: &dyn CredentialVerifier,
        grantor: &RequestIdentity,
        now: u64,
    ) -> Result<RequestIdentity, IdentityError> {
        if !verifier.verify(&delegation.canonical_bytes(), &delegation.signature) {
            return Err(IdentityError::BadSignature);
        }
        if delegation.id.trim().is_empty() {
            return Err(IdentityError::EmptyId);
        }
        if self.revoked.contains(&delegation.id) {
            return Err(IdentityError::Revoked);
        }
        if delegation.grantor != grantor.principal {
            return Err(IdentityError::WrongGrantor);
        }
        if grantor.is_expired(now) {
            return Err(IdentityError::Expired);
        }
        if now < delegation.issued_at {
            return Err(IdentityError::NotYetValid);
        }
        if now >= delegation.expires_at || delegation.expires_at <= delegation.issued_at {
            return Err(IdentityError::Expired);
        }
        if delegation.subject == delegation.grantor {
            return Err(IdentityError::SelfDelegation);
        }
        if !delegation.entries.is_subset(&grantor.entries) {
            return Err(IdentityError::Widened);
        }
        if !delegation.project.narrows(&grantor.project) {
            return Err(IdentityError::Widened);
        }
        let expected_depth = grantor.depth() + 1;
        if delegation.depth != expected_depth {
            return Err(IdentityError::DepthExceeded);
        }
        if delegation.depth > self.limits.max_depth {
            return Err(IdentityError::DepthExceeded);
        }
        let body = crate::authority::fnv1a_hex(&delegation.canonical_bytes());
        if let Some(seen) = self.bodies.get(&delegation.id) {
            if seen != &body {
                return Err(IdentityError::ReplayedId);
            }
            return self
                .issued
                .get(&delegation.id)
                .cloned()
                .ok_or(IdentityError::Revoked);
        }
        if self.issued.len() >= self.limits.max_delegations {
            return Err(IdentityError::ResourceLimit);
        }
        let identity = RequestIdentity {
            principal: delegation.subject.clone(),
            kind: IdentityKind::Delegated {
                grantor: delegation.grantor.clone(),
                delegation_id: delegation.id.clone(),
                expires_at: delegation.expires_at,
                depth: delegation.depth,
            },
            entries: delegation.entries.clone(),
            project: delegation.project.clone(),
        };
        self.bodies.insert(delegation.id.clone(), body);
        self.issued.insert(delegation.id.clone(), identity.clone());
        Ok(identity)
    }
}

/// What a connection presented before its first call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PresentedCredential {
    /// The single shared token: owner, no delegation.
    SharedToken,
    /// A signed delegation.
    Delegation(Box<Delegation>),
}

/// The transport terminator: the only place an identity is made.
///
/// `grantor` is the identity the delegation names as its issuer, already
/// authenticated by the transport (or read from the same credential chain).
pub fn transport_identity(
    presented: PresentedCredential,
    verifier: &dyn CredentialVerifier,
    registry: &mut DelegationRegistry,
    grantor: Option<&RequestIdentity>,
    now: u64,
) -> Result<RequestIdentity, IdentityError> {
    match presented {
        PresentedCredential::SharedToken => Ok(RequestIdentity::owner()),
        PresentedCredential::Delegation(delegation) => {
            let grantor = grantor.ok_or(IdentityError::WrongGrantor)?;
            registry.accept(&delegation, verifier, grantor, now)
        }
    }
}

/// One thing waiting to be delivered to a caller.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Delivery {
    /// Who it is for.
    pub principal: Principal,
    /// The entry it came through.
    pub entry: EntryPoint,
    /// The project it concerns, if any.
    pub project: Option<String>,
    /// When it stops being deliverable.
    pub expires_at: Option<u64>,
    /// Opaque content. Never logged by this type.
    pub payload: String,
}

/// A bounded queue whose entries are re-checked as they are taken.
#[derive(Debug)]
pub struct DeliveryQueue {
    items: VecDeque<Delivery>,
    limit: usize,
}

impl DeliveryQueue {
    /// An empty queue of at most `limit` entries.
    pub fn new(limit: usize) -> Self {
        DeliveryQueue {
            items: VecDeque::new(),
            limit,
        }
    }

    /// Queues one delivery, or refuses when full rather than evicting.
    pub fn push(&mut self, delivery: Delivery) -> Result<(), IdentityError> {
        if self.items.len() >= self.limit {
            return Err(IdentityError::ResourceLimit);
        }
        self.items.push_back(delivery);
        Ok(())
    }

    /// How many wait.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether none wait.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Takes the next delivery `allow` still permits at `now`. Entries that
    /// expired or were revoked are discarded, not returned.
    pub fn take(&mut self, now: u64, allow: impl Fn(&Delivery) -> bool) -> Option<Delivery> {
        while let Some(delivery) = self.items.pop_front() {
            if delivery.expires_at.is_some_and(|expires| now >= expires) {
                continue;
            }
            if !allow(&delivery) {
                continue;
            }
            return Some(delivery);
        }
        None
    }
}

/// Serialises epoch files inside one process, where a platform's file lock
/// may be per-process rather than per-open-file.
static EPOCH_LOCK: Mutex<()> = Mutex::new(());

/// A monotonic epoch counter persisted in one file. The OS file lock makes
/// two processes agree; a crash releases it.
#[derive(Clone, Debug)]
pub struct EpochStore {
    path: PathBuf,
}

impl EpochStore {
    /// A store at `path`; the file is made on first use.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        EpochStore { path: path.into() }
    }

    /// The path of the counter.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn open(&self) -> std::io::Result<std::fs::File> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
    }

    /// The last epoch handed out, without taking a new one.
    pub fn current(&self) -> std::io::Result<u64> {
        let _in_process = EPOCH_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut file = self.open()?;
        file.lock()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        file.unlock()?;
        Ok(text.trim().parse().unwrap_or(0))
    }

    /// The next epoch, persisted before it is returned. Monotonic across
    /// processes and restarts.
    pub fn next(&self) -> std::io::Result<u64> {
        let _in_process = EPOCH_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut file = self.open()?;
        file.lock()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let next = text.trim().parse::<u64>().unwrap_or(0) + 1;
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        write!(file, "{next}")?;
        file.sync_all()?;
        file.unlock()?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test signatures: a prefix and a digest of the body. The real
    /// HMAC-SHA256 verifier is tested in concat-host.
    struct TestVerifier;

    impl CredentialVerifier for TestVerifier {
        fn verify(&self, message: &[u8], signature_hex: &str) -> bool {
            signature_hex == format!("sig:{}", crate::authority::fnv1a_hex(message))
        }
    }

    fn signed(mut delegation: Delegation) -> Delegation {
        delegation.signature = format!(
            "sig:{}",
            crate::authority::fnv1a_hex(&delegation.canonical_bytes())
        );
        delegation
    }

    fn delegation(id: &str, grantor: Principal, subject: &str, depth: u8) -> Delegation {
        Delegation {
            version: 1,
            id: id.to_owned(),
            grantor,
            subject: Principal::Delegated(subject.to_owned()),
            entries: [EntryPoint::Read, EntryPoint::Search].into_iter().collect(),
            project: ProjectScope::Only(["p1".to_owned()].into_iter().collect()),
            issued_at: 100,
            expires_at: 200,
            depth,
            signature: String::new(),
        }
    }

    fn owner() -> RequestIdentity {
        RequestIdentity::owner()
    }

    #[test]
    fn the_owner_has_every_entry_and_every_project() {
        let owner = owner();
        assert!(owner.is_owner());
        assert_eq!(owner.principal(), &Principal::Owner);
        for entry in EntryPoint::ALL {
            assert!(owner.may(entry), "{entry:?}");
        }
        assert!(owner.project().covers("/anywhere"));
        assert_eq!(owner.authorize(EntryPoint::Artifact, 0, Some("/p")), Ok(()));
    }

    #[test]
    fn a_shared_token_identity_is_the_owner_and_has_no_delegation() {
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let identity = transport_identity(
            PresentedCredential::SharedToken,
            &TestVerifier,
            &mut registry,
            None,
            100,
        )
        .expect("owner");
        assert!(identity.is_owner());
        assert!(identity.delegation_id().is_none());
        assert!(registry.is_empty());
    }

    #[test]
    fn a_delegation_narrows_and_cannot_widen() {
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let owner = owner();
        let identity = registry
            .accept(
                &signed(delegation("d1", Principal::Owner, "w1", 1)),
                &TestVerifier,
                &owner,
                150,
            )
            .expect("narrows to Read and Search on p1");
        assert_eq!(identity.entries().len(), 2);
        assert!(identity.project().covers("p1"));
        assert!(!identity.project().covers("p2"));

        let mut wider_entry = delegation("d2", identity.principal().clone(), "w2", 2);
        wider_entry.entries.insert(EntryPoint::Submit);
        assert_eq!(
            registry.accept(&signed(wider_entry), &TestVerifier, &identity, 150),
            Err(IdentityError::Widened)
        );

        let mut wider_project = delegation("d3", identity.principal().clone(), "w3", 2);
        wider_project.project = ProjectScope::All;
        assert_eq!(
            registry.accept(&signed(wider_project), &TestVerifier, &identity, 150),
            Err(IdentityError::Widened)
        );

        let mut narrowed = delegation("d4", identity.principal().clone(), "w4", 2);
        narrowed.entries = [EntryPoint::Read].into_iter().collect();
        assert!(
            registry
                .accept(&signed(narrowed), &TestVerifier, &identity, 150)
                .is_ok()
        );
    }

    #[test]
    fn an_expired_or_unsigned_delegation_is_refused() {
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let owner = owner();
        let expired = delegation("d1", Principal::Owner, "w1", 1);
        assert_eq!(
            registry.accept(&signed(expired), &TestVerifier, &owner, 200),
            Err(IdentityError::Expired)
        );

        let unsigned = delegation("d2", Principal::Owner, "w2", 1);
        assert_eq!(
            registry.accept(&unsigned, &TestVerifier, &owner, 150),
            Err(IdentityError::BadSignature)
        );

        let mut tampered = signed(delegation("d3", Principal::Owner, "w3", 1));
        tampered.entries.insert(EntryPoint::Artifact);
        assert_eq!(
            registry.accept(&tampered, &TestVerifier, &owner, 150),
            Err(IdentityError::BadSignature)
        );
    }

    #[test]
    fn a_delegation_id_is_idempotent_but_cannot_be_reused_for_another_body() {
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let owner = owner();
        let first = delegation("d1", Principal::Owner, "w1", 1);
        let identity = registry
            .accept(&signed(first.clone()), &TestVerifier, &owner, 150)
            .expect("accepts");
        assert_eq!(
            registry.accept(&signed(first), &TestVerifier, &owner, 150),
            Ok(identity),
            "a retry returns the same identity"
        );
        let mut changed = delegation("d1", Principal::Owner, "w1", 1);
        changed.expires_at = 190;
        assert_eq!(
            registry.accept(&signed(changed), &TestVerifier, &owner, 150),
            Err(IdentityError::ReplayedId)
        );
    }

    #[test]
    fn the_chain_depth_and_count_are_bounded() {
        let limits = IdentityLimits {
            max_depth: 1,
            max_delegations: 1,
            ..IdentityLimits::default()
        };
        let mut registry = DelegationRegistry::new(limits);
        let owner = owner();
        let first = registry
            .accept(
                &signed(delegation("d1", Principal::Owner, "w1", 1)),
                &TestVerifier,
                &owner,
                150,
            )
            .expect("first hop");
        let second = delegation("d2", first.principal().clone(), "w2", 2);
        assert_eq!(
            registry.accept(&signed(second), &TestVerifier, &first, 150),
            Err(IdentityError::DepthExceeded)
        );
        let another = delegation("d3", Principal::Owner, "w3", 1);
        assert_eq!(
            registry.accept(&signed(another), &TestVerifier, &owner, 150),
            Err(IdentityError::ResourceLimit)
        );
    }

    #[test]
    fn a_revoked_delegation_is_refused_and_its_queued_delivery_is_dropped() {
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let owner = owner();
        let credential = signed(delegation("d1", Principal::Owner, "w1", 1));
        let identity = registry
            .accept(&credential, &TestVerifier, &owner, 150)
            .expect("accepts");
        let mut queue = DeliveryQueue::new(4);
        queue
            .push(Delivery {
                principal: identity.principal().clone(),
                entry: EntryPoint::Artifact,
                project: Some("p1".to_owned()),
                expires_at: Some(200),
                payload: "finished artifact".to_owned(),
            })
            .expect("queued");
        assert!(registry.revoke("d1"));
        assert_eq!(
            registry.accept(&credential, &TestVerifier, &owner, 150),
            Err(IdentityError::Revoked)
        );
        let taken = queue.take(160, |delivery| {
            !registry.is_revoked("d1")
                && identity
                    .authorize(delivery.entry, 160, delivery.project.as_deref())
                    .is_ok()
        });
        assert_eq!(taken, None, "the queued artifact is not delivered");
        assert!(queue.is_empty());
    }

    #[test]
    fn a_delivery_is_rechecked_for_entry_project_and_expiry() {
        let identity = {
            let mut registry = DelegationRegistry::new(IdentityLimits::default());
            registry
                .accept(
                    &signed(delegation("d1", Principal::Owner, "w1", 1)),
                    &TestVerifier,
                    &owner(),
                    150,
                )
                .expect("accepts")
        };
        assert_eq!(
            identity.authorize(EntryPoint::Artifact, 150, Some("p1")),
            Err(IdentityError::NotGranted(EntryPoint::Artifact))
        );
        assert_eq!(
            identity.authorize(EntryPoint::Read, 150, Some("p2")),
            Err(IdentityError::OutOfProject)
        );
        assert_eq!(
            identity.authorize(EntryPoint::Read, 200, Some("p1")),
            Err(IdentityError::Expired)
        );
        assert_eq!(
            identity.authorize(EntryPoint::Read, 150, Some("p1")),
            Ok(())
        );
    }

    #[test]
    fn the_delivery_queue_is_bounded_and_drops_expired_entries() {
        let mut queue = DeliveryQueue::new(1);
        let entry = |id: &str, expires_at: Option<u64>| Delivery {
            principal: Principal::Delegated(id.to_owned()),
            entry: EntryPoint::Event,
            project: None,
            expires_at,
            payload: "x".to_owned(),
        };
        queue.push(entry("a", Some(100))).expect("queued");
        assert_eq!(
            queue.push(entry("b", None)),
            Err(IdentityError::ResourceLimit)
        );
        assert_eq!(queue.take(100, |_| true), None, "expired is dropped");
        assert!(queue.is_empty());
    }

    #[test]
    fn a_payload_field_cannot_make_an_identity() {
        let json = serde_json::json!({
            "version": 1, "id": "d1", "grantor": "owner",
            "subject": {"delegated": "w1"},
            "entries": ["read"], "project": "all",
            "issuedAt": 100, "expiresAt": 200, "depth": 1,
            "signature": "sig:x", "actorId": "owner"
        });
        let read: Result<Delegation, _> = serde_json::from_value(json);
        assert!(read.is_err(), "an identity claim is not a delegation field");
    }

    #[test]
    fn the_epoch_is_monotonic_persisted_and_unique_under_threads() {
        let scratch = std::env::temp_dir().join(format!(
            "concat-epoch-test-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).expect("scratch");
        let path = scratch.join("authority-epoch");
        let store = EpochStore::new(&path);
        assert_eq!(store.current().expect("current"), 0);
        assert_eq!(store.next().expect("next"), 1);
        assert_eq!(store.next().expect("next"), 2);
        let reopened = EpochStore::new(&path);
        assert_eq!(reopened.current().expect("current"), 2);
        assert_eq!(reopened.next().expect("next"), 3);

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let store = EpochStore::new(&path);
                std::thread::spawn(move || store.next().expect("next"))
            })
            .collect();
        let mut values: Vec<u64> = handles
            .into_iter()
            .map(|handle| handle.join().expect("joined"))
            .collect();
        values.sort_unstable();
        assert_eq!(values, (4..12).collect::<Vec<u64>>());
        let _ = std::fs::remove_dir_all(&scratch);
    }
}
