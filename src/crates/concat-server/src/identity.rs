// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Who a connection is, at the transport terminator, and the check every
//! delivery makes again.
//!
//! The shared-token mode is explicit: one token, one caller, the owner.
//! Delegation is accepted only when the server was configured with a
//! verifier; otherwise a presented delegation is refused, never trusted
//! because it parsed.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use concat_api::EntryPoint;
use concat_api::request_identity::{
    CredentialVerifier, DelegationRegistry, IdentityError, IdentityLimits, PresentedCredential,
    RequestIdentity, transport_identity,
};

/// Seconds since the Unix epoch, for expiry.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// An identity plus the live revocation state, checked at delivery.
#[derive(Clone)]
pub struct IdentityGate {
    identity: RequestIdentity,
    registry: Option<Arc<Mutex<DelegationRegistry>>>,
}

impl IdentityGate {
    /// The shared-token caller: the owner, with no delegation to revoke.
    pub fn owner() -> Self {
        IdentityGate {
            identity: RequestIdentity::owner(),
            registry: None,
        }
    }

    /// A gate over a delegated identity and the registry that can revoke it.
    pub fn new(identity: RequestIdentity, registry: Arc<Mutex<DelegationRegistry>>) -> Self {
        IdentityGate {
            identity,
            registry: Some(registry),
        }
    }

    /// The identity itself.
    pub fn identity(&self) -> &RequestIdentity {
        &self.identity
    }

    /// Whether it is still live: not revoked and not expired.
    pub fn is_live(&self, at: u64) -> bool {
        if self.identity.is_expired(at) {
            return false;
        }
        match (&self.registry, self.identity.delegation_id()) {
            (Some(registry), Some(id)) => registry
                .lock()
                .map(|registry| !registry.is_revoked(id))
                .unwrap_or(false),
            _ => true,
        }
    }

    /// Whether one delivery entry is open now, for this project.
    pub fn allows(&self, entry: EntryPoint, at: u64, project: Option<&str>) -> bool {
        self.is_live(at) && self.identity.authorize(entry, at, project).is_ok()
    }
}

/// Where a connection's identity comes from.
#[derive(Clone)]
pub struct IdentitySource {
    verifier: Option<Arc<dyn CredentialVerifier + Send + Sync>>,
    registry: Arc<Mutex<DelegationRegistry>>,
    limits: IdentityLimits,
}

impl IdentitySource {
    /// The explicit shared-token mode: no delegation authority.
    pub fn shared_token() -> Self {
        IdentitySource {
            verifier: None,
            registry: Arc::new(Mutex::new(DelegationRegistry::new(
                IdentityLimits::default(),
            ))),
            limits: IdentityLimits::default(),
        }
    }

    /// A mode that can verify delegations with `verifier`.
    pub fn delegating(
        verifier: Arc<dyn CredentialVerifier + Send + Sync>,
        limits: IdentityLimits,
    ) -> Self {
        IdentitySource {
            verifier: Some(verifier),
            registry: Arc::new(Mutex::new(DelegationRegistry::new(limits.clone()))),
            limits,
        }
    }

    /// The advertised limits.
    pub fn limits(&self) -> &IdentityLimits {
        &self.limits
    }

    /// The live registry, for a revocation control.
    pub fn registry(&self) -> &Arc<Mutex<DelegationRegistry>> {
        &self.registry
    }

    /// Turns what the transport authenticated into a gate. A delegation
    /// without a configured verifier is refused; nothing is trusted just
    /// because it parsed.
    pub fn identify(
        &self,
        presented: PresentedCredential,
        at: u64,
    ) -> Result<IdentityGate, IdentityError> {
        match presented {
            PresentedCredential::SharedToken => Ok(IdentityGate::owner()),
            PresentedCredential::Delegation(delegation) => {
                let verifier = self
                    .verifier
                    .as_deref()
                    .ok_or(IdentityError::NoDelegationAuthority)?;
                let grantor = RequestIdentity::owner();
                let mut registry = self
                    .registry
                    .lock()
                    .map_err(|_| IdentityError::ResourceLimit)?;
                let identity = transport_identity(
                    PresentedCredential::Delegation(delegation),
                    verifier,
                    &mut registry,
                    Some(&grantor),
                    at,
                )?;
                drop(registry);
                Ok(IdentityGate::new(identity, Arc::clone(&self.registry)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_api::Principal;
    use concat_api::request_identity::{Delegation, ProjectScope};
    use concat_host::identity::{HmacVerifier, ServerKey};

    fn delegation(id: &str, entries: &[EntryPoint], expires_at: u64) -> Delegation {
        Delegation {
            version: 1,
            id: id.to_owned(),
            grantor: Principal::Owner,
            subject: Principal::Delegated("w1".to_owned()),
            entries: entries.iter().copied().collect(),
            project: ProjectScope::Only(["p1".to_owned()].into_iter().collect()),
            issued_at: 100,
            expires_at,
            depth: 1,
            signature: String::new(),
        }
    }

    fn signed(verifier: &HmacVerifier, mut delegation: Delegation) -> Delegation {
        delegation.signature = verifier.sign(&delegation.canonical_bytes());
        delegation
    }

    #[test]
    fn the_shared_token_mode_is_the_owner() {
        let source = IdentitySource::shared_token();
        let gate = source
            .identify(PresentedCredential::SharedToken, 0)
            .expect("owner");
        assert_eq!(gate.identity().principal(), &Principal::Owner);
        for entry in EntryPoint::ALL {
            assert!(gate.allows(entry, 0, Some("/any")), "{entry:?}");
        }
    }

    #[test]
    fn a_delegation_without_authority_is_refused() {
        let source = IdentitySource::shared_token();
        assert_eq!(
            source
                .identify(
                    PresentedCredential::Delegation(Box::new(delegation(
                        "d1",
                        &[EntryPoint::Read],
                        200
                    ))),
                    150
                )
                .map(|_| ()),
            Err(IdentityError::NoDelegationAuthority)
        );
    }

    #[test]
    fn a_delegated_gate_is_limited_and_dies_on_revocation_or_expiry() {
        let verifier = HmacVerifier::new(ServerKey::from_bytes([9u8; 32]));
        let source =
            IdentitySource::delegating(Arc::new(verifier.clone()), IdentityLimits::default());
        let gate = source
            .identify(
                PresentedCredential::Delegation(Box::new(signed(
                    &verifier,
                    delegation("d1", &[EntryPoint::Read], 200),
                ))),
                150,
            )
            .expect("delegated");
        assert_eq!(
            gate.identity().principal(),
            &Principal::Delegated("w1".to_owned())
        );
        assert!(gate.allows(EntryPoint::Read, 150, Some("p1")));
        assert!(!gate.allows(EntryPoint::Search, 150, Some("p1")));
        assert!(!gate.allows(EntryPoint::Read, 150, Some("p2")));
        assert!(!gate.allows(EntryPoint::Read, 200, Some("p1")), "expired");

        source.registry().lock().expect("registry").revoke("d1");
        assert!(!gate.is_live(150), "revoked");
        assert!(!gate.allows(EntryPoint::Read, 150, Some("p1")));
    }
}
