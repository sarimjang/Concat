// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The module store entry points: freezing resources, building standalone
//! packages and staging deliveries for rechecked handoff.
//!
//! The store never reads a live path at publication time: resources enter
//! only as bytes through [`ingest_resource`], are frozen in the kernel
//! [`ResourceStore`], and deliveries are consumed by the delivery attempt
//! itself — a delivery refused after revocation discards its content.

use std::collections::BTreeMap;

use concat_project::authority::Principal;
use concat_project::modules::{
    Definition, FrozenResource, ModuleError, ResourceDescriptor, Workspace, build_package,
};

/// One staged package delivery: content held for a named principal until
/// the delivery attempt rechecks authorization at that moment.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedDelivery {
    /// The published definition digest the package carries.
    pub digest: String,
    /// The standalone package text.
    pub package_text: String,
    /// The principal it was staged for.
    pub principal: Principal,
}

/// Bounded staged deliveries. A delivery attempt consumes its entry
/// whether it succeeds or is refused, so revoked content is discarded,
/// never retryable from the same staging.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModuleDeliveryStore {
    staged: BTreeMap<String, StagedDelivery>,
    next: u64,
}

impl ModuleDeliveryStore {
    /// An empty delivery store.
    pub fn new() -> Self {
        ModuleDeliveryStore::default()
    }

    /// Staged deliveries not yet attempted.
    pub fn len(&self) -> usize {
        self.staged.len()
    }

    /// Whether nothing is staged.
    pub fn is_empty(&self) -> bool {
        self.staged.is_empty()
    }

    /// Stage one package for one principal; returns its delivery id.
    pub fn stage(&mut self, principal: Principal, digest: String, package_text: String) -> String {
        self.next += 1;
        let id = format!("delivery-{}", self.next);
        self.staged.insert(
            id.clone(),
            StagedDelivery {
                digest,
                package_text,
                principal,
            },
        );
        id
    }

    /// Take (consume) one staged delivery, if present.
    pub fn take(&mut self, id: &str) -> Option<StagedDelivery> {
        self.staged.remove(id)
    }
}

/// Freeze resource bytes into the workspace's store under their declared
/// descriptor. Bytes whose hash differs from the descriptor refuse.
pub fn ingest_resource(
    workspace: &mut Workspace,
    descriptor: ResourceDescriptor,
    bytes: &[u8],
) -> Result<String, ModuleError> {
    let limits = workspace.limits().clone();
    workspace.resources_mut().ingest(descriptor, bytes, &limits)
}

/// Build a standalone package text from a definition, its pinned
/// resolver and the workspace's frozen resources.
pub fn build_package_text(
    workspace: &Workspace,
    definition: &Definition,
    resolver: &BTreeMap<String, Definition>,
) -> Result<String, ModuleError> {
    let frozen: BTreeMap<String, FrozenResource> = workspace.resources().snapshot();
    Ok(build_package(definition, resolver, &frozen, workspace.limits())?.text)
}

#[cfg(test)]
mod tests;
