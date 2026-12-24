// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The module workspace entry points over the kernel's private immutable
//! drafts and exact publication.
//!
//! Authorization follows the M0 pattern: the transport authenticates the
//! principal and hands it in on a [`ModuleHandle`] together with its
//! [`ScopeGrant`]; no request field can name a principal. Every operation
//! rechecks the *current* registry grant for the entry point it needs, so
//! a revocation between attach and call — or between staging a delivery
//! and delivering it — is honoured at the moment of the act.
//!
//! Entry mapping: create/transform/commit/publish/ingest need `Submit`;
//! validate and prepare need `Prepare`; reads (draft, published, copy)
//! need `Read`; sharing needs `Grant`; cancel `Cancel`; revoke
//! `RevokeTask`; outcome lookup `Operation`; package delivery `Artifact`.

use std::collections::BTreeMap;

use concat_project::authority::{AuthorityId, EntryPoint, Epoch, Principal, ScopeGrant};
use concat_project::modules::{
    Access, Definition, DraftHandle, EditOp, Limits, ModuleError, PublishReceipt, PublishTarget,
    PublishedRecord, ResourceDescriptor, ValidationEvidence, Workspace,
};
use serde::{Deserialize, Serialize};

use crate::module_store::{self, ModuleDeliveryStore};

/// A caller-bound module workspace identity, minted by
/// [`ModuleWorkspaceService::attach`]. The principal comes from the
/// authenticated transport, never from a request payload.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleHandle {
    /// The workspace authority this handle belongs to.
    pub authority: AuthorityId,
    /// The workspace epoch it was attached in.
    pub epoch: Epoch,
    /// The authenticated caller.
    pub principal: Principal,
    /// The grant snapshot from attach; the service registry's current
    /// grant for this principal is what operations actually recheck.
    pub grant: ScopeGrant,
}

/// The host module workspace: kernel drafts/publication behind M0-style
/// entry authorization and rechecked deliveries.
pub struct ModuleWorkspaceService {
    workspace: Workspace,
    grants: BTreeMap<Principal, ScopeGrant>,
    deliveries: ModuleDeliveryStore,
}

fn refused() -> ModuleError {
    ModuleError::ScopeViolation
}

impl ModuleWorkspaceService {
    /// A service over one kernel workspace life. The authority identity
    /// is made process-unique, so a handle minted by one service
    /// instance can never validate on another (it reads as a changed
    /// session there, not as a foreign draft).
    pub fn new(authority: impl Into<String>, epoch: u64, limits: Limits) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let unique = format!(
            "{}#{}",
            authority.into(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        ModuleWorkspaceService {
            workspace: Workspace::new(unique, epoch, limits),
            grants: BTreeMap::new(),
            deliveries: ModuleDeliveryStore::new(),
        }
    }

    /// The kernel workspace.
    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// The kernel workspace.
    pub fn workspace_mut(&mut self) -> &mut Workspace {
        &mut self.workspace
    }

    /// Bind an authenticated principal and its grant to this workspace.
    pub fn attach(
        &mut self,
        principal: Principal,
        grant: ScopeGrant,
    ) -> Result<ModuleHandle, ModuleError> {
        let handle = ModuleHandle {
            authority: self.workspace.authority().clone(),
            epoch: self.workspace.epoch(),
            principal: principal.clone(),
            grant: grant.clone(),
        };
        self.grants.insert(principal, grant);
        Ok(handle)
    }

    /// Replace one principal's current grant (the revocation point).
    pub fn set_grant(&mut self, principal: Principal, grant: ScopeGrant) {
        self.grants.insert(principal, grant);
    }

    fn authorize(&self, handle: &ModuleHandle, entry: EntryPoint) -> Result<(), ModuleError> {
        if handle.authority != *self.workspace.authority() || handle.epoch != self.workspace.epoch()
        {
            return Err(ModuleError::SessionChanged);
        }
        let current = self.grants.get(&handle.principal).unwrap_or(&handle.grant);
        if current.allows(entry) {
            Ok(())
        } else {
            Err(ModuleError::ScopeViolation)
        }
    }

    /// Create one immutable draft. Needs `Submit`.
    pub fn create_draft(
        &mut self,
        handle: &ModuleHandle,
        definition: &Definition,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<DraftHandle, ModuleError> {
        self.authorize(handle, EntryPoint::Submit)?;
        self.workspace
            .create_draft(&handle.principal, definition, resolver)
    }

    /// Transform one draft by an atomic edit batch. Needs `Submit`.
    pub fn transform_draft(
        &mut self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        ops: Vec<EditOp>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<DraftHandle, ModuleError> {
        self.authorize(handle, EntryPoint::Submit)?;
        self.workspace
            .transform(&handle.principal, draft, ops, resolver)
    }

    /// Read one draft the caller may reach. Needs `Read`.
    pub fn read_draft(
        &self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
    ) -> Result<Definition, ModuleError> {
        self.authorize(handle, EntryPoint::Read)?;
        self.workspace.read_draft(draft, &handle.principal)
    }

    /// Validate one draft exactly. Needs `Prepare`.
    pub fn validate_draft(
        &self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<ValidationEvidence, ModuleError> {
        self.authorize(handle, EntryPoint::Prepare)?;
        self.workspace
            .validate_draft(&handle.principal, draft, resolver)
    }

    /// Share one draft with another principal. Needs `Grant`.
    pub fn share_draft(
        &mut self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        to: Principal,
        access: Access,
    ) -> Result<(), ModuleError> {
        self.authorize(handle, EntryPoint::Grant)?;
        self.workspace.share(draft, &handle.principal, to, access)
    }

    /// Copy one draft into the caller's own snapshot. Needs `Read` plus
    /// the kernel copy grant; copying never grants publish rights.
    pub fn copy_draft(
        &mut self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        to: &Principal,
    ) -> Result<DraftHandle, ModuleError> {
        self.authorize(handle, EntryPoint::Read)?;
        self.workspace.copy_draft(draft, &handle.principal, to)
    }

    /// Stage a publication. Needs `Prepare`.
    pub fn prepare_publish(
        &mut self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        evidence: &ValidationEvidence,
        target: &PublishTarget,
        operation_id: &str,
        task_id: Option<&str>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<String, ModuleError> {
        self.authorize(handle, EntryPoint::Prepare)?;
        self.workspace.prepare_publish(
            &handle.principal,
            draft,
            evidence,
            target,
            operation_id,
            task_id,
            resolver,
        )
    }

    /// Commit one staged publication. Needs `Submit`; the kernel
    /// rechecks grant/task/evidence again at this boundary.
    pub fn commit_publish(
        &mut self,
        handle: &ModuleHandle,
        staging_id: &str,
    ) -> Result<PublishReceipt, ModuleError> {
        self.authorize(handle, EntryPoint::Submit)?;
        self.workspace.commit_publish(&handle.principal, staging_id)
    }

    /// Publish in one call. Needs `Submit`.
    pub fn publish(
        &mut self,
        handle: &ModuleHandle,
        draft: &DraftHandle,
        evidence: &ValidationEvidence,
        target: &PublishTarget,
        operation_id: &str,
        task_id: Option<&str>,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<PublishReceipt, ModuleError> {
        self.authorize(handle, EntryPoint::Submit)?;
        self.workspace.publish(
            &handle.principal,
            draft,
            evidence,
            target,
            operation_id,
            task_id,
            resolver,
        )
    }

    /// Read one own-operation outcome. Needs `Operation`.
    pub fn operation_outcome(
        &self,
        handle: &ModuleHandle,
        operation_id: &str,
    ) -> Result<PublishReceipt, ModuleError> {
        self.authorize(handle, EntryPoint::Operation)?;
        self.workspace
            .operation_outcome(&handle.principal, operation_id)
    }

    /// Cancel one operation. Needs `Cancel`.
    pub fn cancel_operation(
        &mut self,
        handle: &ModuleHandle,
        operation_id: &str,
    ) -> Result<bool, ModuleError> {
        self.authorize(handle, EntryPoint::Cancel)?;
        Ok(self
            .workspace
            .cancel_operation(&handle.principal, operation_id))
    }

    /// Revoke one task authorization. Needs `RevokeTask`.
    pub fn revoke_task(&mut self, handle: &ModuleHandle, task_id: &str) -> Result<(), ModuleError> {
        self.authorize(handle, EntryPoint::RevokeTask)?;
        self.workspace.revoke_task(task_id);
        Ok(())
    }

    /// Read one published record the caller may reach. Needs `Read`.
    pub fn read_published(
        &self,
        handle: &ModuleHandle,
        digest: &str,
    ) -> Result<PublishedRecord, ModuleError> {
        self.authorize(handle, EntryPoint::Read)?;
        self.workspace
            .read_published(&handle.principal, digest)
            .cloned()
    }

    /// Freeze resource bytes into the store. Needs `Submit`.
    pub fn ingest_resource(
        &mut self,
        handle: &ModuleHandle,
        descriptor: ResourceDescriptor,
        bytes: &[u8],
    ) -> Result<String, ModuleError> {
        self.authorize(handle, EntryPoint::Submit)?;
        module_store::ingest_resource(&mut self.workspace, descriptor, bytes)
    }

    /// Record dependency rights (embedder administration, not a wire op).
    pub fn set_dependency_rights(
        &mut self,
        principal: Principal,
        digest: String,
        rights: concat_project::modules::DependencyRights,
    ) {
        self.workspace
            .set_dependency_rights(principal, digest, rights);
    }

    /// Build a standalone package from the caller's frozen store.
    /// Needs `Artifact`.
    pub fn build_package(
        &self,
        handle: &ModuleHandle,
        definition: &Definition,
        resolver: &BTreeMap<String, Definition>,
    ) -> Result<String, ModuleError> {
        self.authorize(handle, EntryPoint::Artifact)?;
        module_store::build_package_text(&self.workspace, definition, resolver)
    }

    /// Parse a standalone package strictly. Needs `Read`.
    pub fn open_package(
        &self,
        handle: &ModuleHandle,
        text: &str,
    ) -> Result<concat_project::modules::ParsedPackage, ModuleError> {
        self.authorize(handle, EntryPoint::Read)?;
        concat_project::modules::parse_package(text, self.workspace.limits())
    }

    /// Stage a package delivery for a published record. Needs `Read`.
    pub fn prepare_delivery(
        &mut self,
        handle: &ModuleHandle,
        digest: &str,
    ) -> Result<String, ModuleError> {
        self.authorize(handle, EntryPoint::Read)?;
        let record = self.workspace.read_published(&handle.principal, digest)?;
        let package = concat_project::modules::build_package(
            &record.definition,
            &record.closure,
            &record.resources,
            self.workspace.limits(),
        )?;
        Ok(self
            .deliveries
            .stage(handle.principal.clone(), digest.to_owned(), package.text))
    }

    /// Deliver one staged package, rechecking authorization *now*.
    /// The staging is consumed by the attempt: a refused delivery
    /// discards its content. Needs `Artifact`.
    pub fn deliver(
        &mut self,
        handle: &ModuleHandle,
        delivery_id: &str,
    ) -> Result<String, ModuleError> {
        // Consume first: a refused delivery discards its content, so a
        // later retry of the same id finds nothing.
        let staged = self
            .deliveries
            .take(delivery_id)
            .ok_or(ModuleError::NotReadable)?;
        if staged.principal != handle.principal {
            return Err(refused());
        }
        self.authorize(handle, EntryPoint::Artifact)?;
        self.workspace
            .read_published(&handle.principal, &staged.digest)?;
        Ok(staged.package_text)
    }

    /// Staged deliveries not yet attempted.
    pub fn deliveries_len(&self) -> usize {
        self.deliveries.len()
    }
}

#[cfg(test)]
mod tests;
