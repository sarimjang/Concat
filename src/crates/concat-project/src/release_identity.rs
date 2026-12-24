// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Local release identity, independent of file names, export jobs and posts.
//! The producer supplies verified content digests, not paths or session counters.
//! This in-memory registry neither persists data nor contacts a platform.

use std::collections::BTreeMap;

/// SHA-256 supplied by the content owner. All zeroes denote missing evidence.
pub type Digest = [u8; 32];

/// What was completed, not the authority to perform another edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// A creator's manual cut.
    Manual,
    /// Selected and sequenced footage.
    Rough,
    /// Refined timing.
    Fine,
    /// Motion design pass.
    Motion,
    /// Sound mix pass.
    Mix,
    /// Delivery render.
    Delivery,
}

/// Immutable facts at export. Manifest digests include identities and content
/// in canonical order. Optional revisions are absent only when unused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    /// Parent key within this registry; none for a root.
    pub parent: Option<u64>,
    /// Editing phase.
    pub stage: Stage,
    /// Durable project revision, distinct from an open editor's session.
    pub project: u64,
    /// Complete edit snapshot, including project identity.
    pub snapshot: Digest,
    /// Referenced media manifest.
    pub media: Digest,
    /// Manifest of just the transcript evidence cited by the edit.
    pub transcripts: Option<Digest>,
    /// Revision of the creative objective, if used.
    pub goal: Option<u64>,
    /// Revision of the chosen strategy, if used.
    pub strategy: Option<u64>,
    /// Effective output settings.
    pub settings: Digest,
    /// Bytes of the completed artifact.
    pub artifact: Digest,
}

/// Why an entry was not recorded. No error replaces existing history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Missing key, revision or content evidence.
    Incomplete,
    /// Parent absent or self-referential.
    Parent,
    /// A key already names a different immutable release.
    Reused,
    /// No explicit confirmation for a specific release and artifact.
    Unconfirmed,
    /// Unknown release key.
    Unknown,
    /// Confirmed bytes differ from the registered artifact.
    Mismatch,
    /// Missing, noncanonical or malformed post metadata.
    InvalidPost,
    /// Another binding already owns this scoped post identity.
    Conflict,
}

/// Canonical platform namespace, account scope and opaque post identifier.
/// Supply public identifiers, never credentials or access tokens.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Post {
    /// Platform namespace, e.g. `threads`.
    pub platform: String,
    /// Account identifier scoped to that platform.
    pub account: String,
    /// Identifier scoped to the account, not a media URL.
    pub id: String,
}

/// Positive evidence supplied after a human has confirmed the exact release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confirmation {
    /// Stable release key; never inferred from a matching digest.
    pub release: u64,
    /// Verified digest of the artifact selected for this post.
    pub artifact: Digest,
    /// Actual publication time in positive Unix seconds, not export time.
    pub published_at: i64,
}

/// History within one local workspace. Supply stable keys, not export job IDs.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Registry {
    releases: BTreeMap<u64, Release>,
    posts: BTreeMap<Post, Confirmation>,
}
impl Registry {
    /// Confirmed publications only, ordered by scoped post identity.
    /// This is not a set of measured performance metrics.
    pub fn publications(&self) -> impl ExactSizeIterator<Item = (&Post, &Confirmation)> {
        self.posts.iter()
    }

    /// Bind an already published post. Returns false on exact replay.
    ///
    /// # Errors
    /// Rejects missing confirmation, unknown or conflicting identity, and
    /// invalid metadata before storing any part of the link.
    pub fn bind(&mut self, post: Post, confirmed: Option<Confirmation>) -> Result<bool, Error> {
        let link = confirmed.ok_or(Error::Unconfirmed)?;
        if link.published_at <= 0
            || [&post.platform, &post.account, &post.id]
                .iter()
                .any(|v| v.is_empty() || v.trim() != v.as_str() || v.chars().any(char::is_control))
        {
            return Err(Error::InvalidPost);
        }
        let release = self.get(link.release).ok_or(Error::Unknown)?;
        if release.artifact != link.artifact {
            return Err(Error::Mismatch);
        }
        if let Some(existing) = self.posts.get(&post) {
            return if *existing == link {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        self.posts.insert(post, link);
        Ok(true)
    }

    /// Look up an immutable version; publication is not required.
    pub fn get(&self, key: u64) -> Option<&Release> {
        self.releases.get(&key)
    }
    /// Recheck all facts against the specified historical version, not merely the file.
    pub fn matches(&self, key: u64, current: &Release) -> bool {
        self.get(key) == Some(current)
    }
    /// Return true only for a new entry; an exact replay is a no-op.
    ///
    /// # Errors
    /// Rejects missing evidence, invalid parents or conflicting keys atomically.
    pub fn register(&mut self, key: u64, release: Release) -> Result<bool, Error> {
        if key == 0
            || release.project == 0
            || release.goal == Some(0)
            || release.strategy == Some(0)
            || [
                release.snapshot,
                release.media,
                release.settings,
                release.artifact,
            ]
            .contains(&[0; 32])
            || release.transcripts == Some([0; 32])
        {
            return Err(Error::Incomplete);
        }
        // A parent must predate its child. With no replacement or removal,
        // this also excludes indirect cycles without a graph traversal.
        if release
            .parent
            .is_some_and(|p| p == key || !self.releases.contains_key(&p))
        {
            return Err(Error::Parent);
        }
        if let Some(old) = self.get(key) {
            return if old == &release {
                Ok(false)
            } else {
                Err(Error::Reused)
            };
        }
        self.releases.insert(key, release);
        Ok(true)
    }
}
#[cfg(test)]
mod tests;
