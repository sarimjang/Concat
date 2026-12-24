// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Scoped revision proposals bound to one parent candidate and one
//! occurrence. A proposal only names the requested changes, the preserved
//! fields, the affected derived dependencies and the re-verification scope.
//! Nothing here applies an edit, writes a timeline, approves a release, or
//! evaluates a composition.

use crate::release_identity::{Registry, Release};

/// One creative field a revision may change or must preserve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    /// Which footage is shown.
    Camera,
    /// Caption track.
    Captions,
    /// Cut points.
    CutPoints,
    /// Lighting of the pictured occurrence.
    Lighting,
    /// On-picture text.
    OverlayText,
    /// Playback speed.
    Speed,
    /// Voice / audio of the occurrence.
    Voice,
}

/// A field set to one opaque value, in a candidate's current state or in a
/// requested change. Values are compared verbatim; nothing parses them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Assignment {
    /// The field being set.
    pub field: Field,
    /// The value for that field.
    pub value: String,
}

/// A derived item a change may invalidate. Only listed dependencies are
/// affected; every other one is reported unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dependency {
    /// Caption timing or placement.
    Captions,
    /// Render-proof scope.
    RenderCheck,
    /// A speed label shown on picture.
    SpeedLabel,
    /// Timeline timing derived from the occurrence.
    Timing,
    /// Voice placement or level.
    Voice,
}

/// Every dependency a proposal can report.
pub const ALL_DEPENDENCIES: [Dependency; 5] = [
    Dependency::Captions,
    Dependency::RenderCheck,
    Dependency::SpeedLabel,
    Dependency::Timing,
    Dependency::Voice,
];

/// The single occurrence a revision targets. A name shared by several
/// occurrences is ambiguous and is never resolved to the first match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Unique occurrence identity.
    Id(String),
    /// Display name; must match exactly one candidate.
    Name(String),
}

/// One occurrence instance of the parent candidate, with its current field
/// values. Several instances may share media or a name; only the targeted
/// instance is ever named in a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccurrenceCandidate {
    /// Unique occurrence identity.
    pub id: String,
    /// Display name, which is not unique.
    pub name: String,
    /// Current field values of this instance.
    pub state: Vec<Assignment>,
}

/// One complete revision request: the parent candidate identity and
/// version, the single target occurrence, the requested changes and the
/// fields that must be preserved. A missing preserved list is incomplete,
/// never an invitation to change everything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Registry key of the parent candidate.
    pub parent_key: u64,
    /// The parent identity the request was made against.
    pub parent_expected: Release,
    /// Whether the trusted caller authorises this caller for the parent.
    /// Supplied by the caller, never by the requester.
    pub authorized: bool,
    /// The single occurrence to revise.
    pub target: Target,
    /// Requested changes, as a whole batch.
    pub changes: Vec<Assignment>,
    /// Fields that must not change. Required and non-empty.
    pub preserved: Vec<Field>,
}

/// One field whose value would actually move, from its current value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    /// The field that changes.
    pub field: Field,
    /// Its current value, when this instance has one.
    pub from: Option<String>,
    /// The requested value.
    pub to: String,
}

/// The scoped revision proposal. Repeating a request whose values already
/// hold yields an empty `diff` and no affected dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// Registry key of the parent candidate.
    pub parent_key: u64,
    /// The registered parent identity the proposal rests on.
    pub parent: Release,
    /// Identity of the single targeted occurrence.
    pub occurrence: String,
    /// Requested changes, deduplicated and in field order.
    pub changes: Vec<Assignment>,
    /// Fields preserved verbatim, in field order.
    pub preserved: Vec<Field>,
    /// Changes that would move a value. Empty for a repeated request.
    pub diff: Vec<DiffEntry>,
    /// Derived dependencies the diff invalidates, in dependency order.
    pub affected: Vec<Dependency>,
    /// Derived dependencies left unchanged.
    pub unchanged: Vec<Dependency>,
    /// Scope that must be re-verified: the affected dependencies.
    pub recheck: Vec<Dependency>,
}

/// Why no proposal is returned. The whole batch is refused; there is no
/// partial proposal. [`Refusal::Unknown`] covers both an unauthorised
/// caller and a missing parent or occurrence, so the two are
/// indistinguishable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Unauthorised caller, or the parent or occurrence does not exist.
    Unknown,
    /// The request is incomplete: no changes, no preserved fields, an
    /// empty or malformed value, or a preserved field this occurrence
    /// does not hold.
    Incomplete,
    /// The target name or id matches more than one occurrence.
    Ambiguous,
    /// A preserved field is changed, or a field is set to two values.
    Conflict,
    /// The parent identity differs from the registered candidate.
    VersionMismatch,
}

/// Propose one scoped revision of the parent candidate.
///
/// Pure and deterministic: equal inputs yield equal proposals, inputs are
/// never mutated, and nothing is applied, approved or written anywhere.
///
/// # Errors
///
/// Refuses the whole batch when the caller is unauthorised or the parent
/// or occurrence is unknown (indistinguishably), the request is
/// incomplete, the parent version is stale, the target is ambiguous, or
/// a change conflicts with a preserved field or another change.
pub fn propose(
    registry: &Registry,
    candidates: &[OccurrenceCandidate],
    request: &Request,
) -> Result<Proposal, Refusal> {
    // Authorisation is decided before any lookup, so an unauthorised
    // caller learns nothing about which parents or occurrences exist.
    if !request.authorized {
        return Err(Refusal::Unknown);
    }
    let target_text = match &request.target {
        Target::Id(id) | Target::Name(id) => id,
    };
    if request.parent_key == 0
        || !well_formed(target_text)
        || request.changes.is_empty()
        || request.preserved.is_empty()
        || request
            .changes
            .iter()
            .any(|change| !well_formed(&change.value))
    {
        return Err(Refusal::Incomplete);
    }
    let parent = registry.get(request.parent_key).ok_or(Refusal::Unknown)?;
    if *parent != request.parent_expected {
        return Err(Refusal::VersionMismatch);
    }
    let candidate = resolve(candidates, &request.target)?;
    let current = current_state(candidate)?;

    let changes = deduplicated(&request.changes)?;
    if changes
        .iter()
        .any(|change| request.preserved.contains(&change.field))
    {
        return Err(Refusal::Conflict);
    }
    let mut preserved = request.preserved.clone();
    preserved.sort_unstable();
    preserved.dedup();
    if preserved
        .iter()
        .any(|field| !current.iter().any(|held| held.field == *field))
    {
        return Err(Refusal::Incomplete);
    }

    let mut diff = Vec::new();
    let mut affected: Vec<Dependency> = Vec::new();
    for change in &changes {
        let from = current
            .iter()
            .find(|held| held.field == change.field)
            .map(|held| held.value.clone());
        if from.as_deref() != Some(change.value.as_str()) {
            for dependency in dependencies_of(change.field) {
                if !affected.contains(dependency) {
                    affected.push(*dependency);
                }
            }
            diff.push(DiffEntry {
                field: change.field,
                from,
                to: change.value.clone(),
            });
        }
    }
    affected.sort_unstable();
    let unchanged = ALL_DEPENDENCIES
        .into_iter()
        .filter(|dependency| !affected.contains(dependency))
        .collect();
    Ok(Proposal {
        parent_key: request.parent_key,
        parent: *parent,
        occurrence: candidate.id.clone(),
        changes,
        preserved,
        diff,
        recheck: affected.clone(),
        affected,
        unchanged,
    })
}

fn well_formed(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

fn resolve<'a>(
    candidates: &'a [OccurrenceCandidate],
    target: &Target,
) -> Result<&'a OccurrenceCandidate, Refusal> {
    let mut found: Option<&OccurrenceCandidate> = None;
    for candidate in candidates {
        let matches = match target {
            Target::Id(id) => candidate.id == *id,
            Target::Name(name) => candidate.name == *name,
        };
        if matches {
            if found.is_some() {
                return Err(Refusal::Ambiguous);
            }
            found = Some(candidate);
        }
    }
    found.ok_or(Refusal::Unknown)
}

/// The candidate's current values in field order; the same field held
/// twice with different values is a conflict, never a silent first pick.
fn current_state(candidate: &OccurrenceCandidate) -> Result<Vec<Assignment>, Refusal> {
    deduplicated(&candidate.state)
}

fn deduplicated(assignments: &[Assignment]) -> Result<Vec<Assignment>, Refusal> {
    let mut sorted = assignments.to_vec();
    sorted.sort();
    let mut unique: Vec<Assignment> = Vec::with_capacity(sorted.len());
    for assignment in sorted {
        match unique.last() {
            Some(previous) if previous.field == assignment.field => {
                if previous.value != assignment.value {
                    return Err(Refusal::Conflict);
                }
            }
            _ => unique.push(assignment),
        }
    }
    Ok(unique)
}

fn dependencies_of(field: Field) -> &'static [Dependency] {
    match field {
        Field::Camera => &[Dependency::RenderCheck, Dependency::Timing],
        Field::Captions => &[Dependency::Captions, Dependency::RenderCheck],
        Field::CutPoints => &[
            Dependency::Captions,
            Dependency::RenderCheck,
            Dependency::Timing,
            Dependency::Voice,
        ],
        Field::Lighting => &[Dependency::RenderCheck],
        Field::OverlayText => &[Dependency::RenderCheck, Dependency::SpeedLabel],
        Field::Speed => &[
            Dependency::RenderCheck,
            Dependency::SpeedLabel,
            Dependency::Timing,
        ],
        Field::Voice => &[Dependency::RenderCheck, Dependency::Voice],
    }
}

#[cfg(test)]
mod tests;
