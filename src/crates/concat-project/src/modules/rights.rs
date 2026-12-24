// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Which published modules a caller can refer to, and to whom one that calls
//! them can be published.

use std::collections::BTreeMap;

use super::{
    Definition, DependencyRights, ModuleError, PublishTarget, PublishedRecord, Workspace, brief,
};
use crate::authority::Principal;

impl Workspace {
    fn right(&self, principal: &Principal, digest: &str) -> Option<&DependencyRights> {
        let key = (principal.clone(), digest.to_owned());
        self.dependency_rights.get(&key)
    }

    fn sees(&self, principal: &Principal, record: &PublishedRecord) -> bool {
        let right = || self.right(principal, &record.definition_digest);
        record.acl.contains(principal) || right().is_some_and(|right| right.can_read_use)
    }

    /// `extra`, and for any other digest the published definitions that
    /// `principal` can see with all that is below them. The rest are left
    /// out, so that one of them is answered as one that does not exist.
    pub(super) fn merged_resolver(
        &self,
        principal: &Principal,
        extra: &BTreeMap<String, Definition>,
    ) -> BTreeMap<String, Definition> {
        let mut merged = extra.clone();
        let records = self.published.values();
        for record in records.filter(|record| self.sees(principal, record)) {
            let own = (&record.definition_digest, &record.definition);
            for (digest, definition) in record.closure.iter().chain([own]) {
                if !merged.contains_key(digest) {
                    merged.insert(digest.clone(), definition.clone());
                }
            }
        }
        merged
    }

    /// Refuses unless `principal` can call every definition of `closure` but
    /// its root, and publish that root to `target`, if there is one yet. A
    /// recorded right decides alone. Without one only the first publisher
    /// can, while in the audience, and for nobody outside of it.
    pub(super) fn check_dependency_rights(
        &self,
        principal: &Principal,
        closure: &[String],
        target: Option<&PublishTarget>,
    ) -> Result<(), ModuleError> {
        let (mut refused, mut narrow) = (Vec::new(), Vec::new());
        for digest in &closure[1..] {
            let own = self.publishers.get(digest) == Some(principal);
            let record = self.published.get(digest).filter(|_| own);
            match (self.right(principal, digest), record) {
                (Some(right), _) => {
                    let scope = target.map(|target| &target.scope);
                    let passes = scope.is_none_or(|scope| right.redistribute_to.contains(scope));
                    if !right.can_read_use || !passes {
                        refused.push(digest.clone());
                    }
                }
                (None, Some(record)) if record.acl.contains(principal) => {
                    let audience = target.map(|target| target.audience.difference(&record.acl));
                    let lacking: Vec<String> = audience.into_iter().flatten().map(named).collect();
                    if !lacking.is_empty() {
                        narrow.push(format!("{digest} ({})", first(&lacking, 2)));
                    }
                }
                (None, _) => refused.push(digest.clone()),
            }
        }
        let mut why = Vec::new();
        if !refused.is_empty() {
            why.push(format!(
                "not first published by you, or not readable by you: {}; publish each, or change \
                 it so it gets a new digest and publish that (publishing a digest again changes neither its publisher nor its readers)",
                first(&refused, 4)
            ));
        }
        if !narrow.is_empty() {
            why.push(format!(
                "not readable by all of the target audience: {}; publish to a narrower audience, \
                 or publish a changed copy of each to this audience (publishing the same digest \
                 again never widens it)",
                first(&narrow, 4)
            ));
        }
        if why.is_empty() {
            return Ok(());
        }
        Err(ModuleError::DependencyRefused(why.join("; ")))
    }
}

/// The first `most` of `names`, and how many more there are. With names that
/// are short themselves no message gets so long that its middle is cut.
fn first(names: &[String], most: usize) -> String {
    let listed = names[..names.len().min(most)].join(", ");
    match names.len().saturating_sub(most) {
        0 => listed,
        more => format!("{listed} and {more} more"),
    }
}

fn named(principal: &Principal) -> String {
    match principal {
        Principal::Owner => Principal::Owner.to_string(),
        Principal::Delegated(id) => Principal::Delegated(brief(id).into_owned()).to_string(),
    }
}
