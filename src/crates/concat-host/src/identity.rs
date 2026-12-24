// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The server's signing key and the HMAC-SHA256 verifier for delegation
//! credentials.
//!
//! The key is a private 32-byte file; it is never logged, never serialised
//! and its `Debug` is redacted. The issuer mints it where OS randomness is
//! available (`concat-server` has `getrandom`); this module loads it,
//! verifies signatures and can write a key file for a caller that has one.

use std::fmt;
use std::path::Path;

use concat_project::request_identity::CredentialVerifier;
use sha2::{Digest, Sha256};

/// The server's delegation-signing key.
#[derive(Clone)]
pub struct ServerKey([u8; 32]);

impl ServerKey {
    /// A key from exactly 32 bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        ServerKey(bytes)
    }

    /// Reads a key from a private file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("could not read the server key: {error}"))?;
        let bytes: [u8; 32] = bytes.try_into().map_err(|_| {
            "the server key file is not 32 bytes; it is not a key this build wrote".to_owned()
        })?;
        Ok(ServerKey(bytes))
    }

    /// Writes the key to `path` with owner-only permissions where the
    /// platform has them. Refuses to overwrite an existing file.
    pub fn save_private(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("could not make the key folder: {error}"))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(path)
            .map_err(|error| format!("could not write the server key: {error}"))?;
        use std::io::Write;
        file.write_all(&self.0)
            .map_err(|error| format!("could not write the server key: {error}"))
    }
}

impl fmt::Debug for ServerKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ServerKey(<redacted>)")
    }
}

/// HMAC-SHA256 over the server key: the real [`CredentialVerifier`].
#[derive(Clone, Debug)]
pub struct HmacVerifier {
    key: ServerKey,
}

impl HmacVerifier {
    /// A verifier for `key`.
    pub fn new(key: ServerKey) -> Self {
        HmacVerifier { key }
    }

    /// The signature of `message`, hex encoded. Only the issuer needs this.
    pub fn sign(&self, message: &[u8]) -> String {
        hmac_sha256(&self.key.0, message)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl CredentialVerifier for HmacVerifier {
    fn verify(&self, message: &[u8], signature_hex: &str) -> bool {
        let Some(signature) = unhex(signature_hex) else {
            return false;
        };
        constant_time_eq(&hmac_sha256(&self.key.0, message), &signature)
    }
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    for byte in block {
        inner.update([byte ^ 0x36]);
    }
    inner.update(message);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    for byte in block {
        outer.update([byte ^ 0x5c]);
    }
    outer.update(inner);
    outer.finalize().into()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in a.iter().zip(b) {
        difference |= left ^ right;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use concat_project::authority::{EntryPoint, Principal};
    use concat_project::request_identity::{
        Delegation, DelegationRegistry, IdentityError, IdentityLimits, ProjectScope,
    };

    fn scratch(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "concat-identity-{name}-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch");
        path
    }

    fn key() -> ServerKey {
        ServerKey::from_bytes([7u8; 32])
    }

    #[test]
    fn a_signature_checks_only_the_message_and_the_key() {
        let verifier = HmacVerifier::new(key());
        let signature = verifier.sign(b"delegation body");
        assert!(verifier.verify(b"delegation body", &signature));
        assert!(!verifier.verify(b"delegation body!", &signature));
        assert!(!verifier.verify(b"delegation body", "not hex"));
        assert!(!verifier.verify(b"delegation body", "00"));
        let other = HmacVerifier::new(ServerKey::from_bytes([8u8; 32]));
        assert!(!other.verify(b"delegation body", &signature));
    }

    #[test]
    fn a_key_file_is_private_and_round_trips() {
        let folder = scratch("key");
        let path = folder.join("delegation.key");
        key().save_private(&path).expect("writes");
        assert_eq!(ServerKey::load(&path).expect("reads").0, key().0);
        assert!(key().save_private(&path).is_err(), "no overwrite");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(!format!("{:?}", key()).contains("7"));
        assert!(ServerKey::load(&folder.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_real_signature_admits_a_delegation_and_a_tampered_one_does_not() {
        let verifier = HmacVerifier::new(key());
        let owner = concat_project::request_identity::RequestIdentity::owner();
        let mut registry = DelegationRegistry::new(IdentityLimits::default());
        let mut delegation = Delegation {
            version: 1,
            id: "d1".to_owned(),
            grantor: Principal::Owner,
            subject: Principal::Delegated("w1".to_owned()),
            entries: [EntryPoint::Read].into_iter().collect(),
            project: ProjectScope::Only(["p1".to_owned()].into_iter().collect()),
            issued_at: 100,
            expires_at: 200,
            depth: 1,
            signature: String::new(),
        };
        delegation.signature = verifier.sign(&delegation.canonical_bytes());
        let identity = registry
            .accept(&delegation, &verifier, &owner, 150)
            .expect("a valid signature admits it");
        assert_eq!(identity.delegation_id(), Some("d1"));

        let mut tampered = delegation.clone();
        tampered.entries.insert(EntryPoint::Artifact);
        assert_eq!(
            registry.accept(&tampered, &verifier, &owner, 150),
            Err(IdentityError::BadSignature)
        );
    }
}
