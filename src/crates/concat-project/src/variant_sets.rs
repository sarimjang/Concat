// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bounded creative variant sets: candidates and preview requests only.
//! Nothing here submits a project, starts an external service, or exports
//! a batch. The product, the budget and the revocation state are checked
//! before any candidate is produced, and a cancelled or revoked batch
//! delivers no late result.

/// One material role, present or missing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaterialRole {
    /// Role label. Never a file name.
    pub role: String,
    /// Whether the role is present.
    pub present: bool,
}

/// A playback size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaybackSize {
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// One request for a bounded set of variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantRequest {
    /// Fixed seed the identities are derived from.
    pub seed: u64,
    /// Material roles.
    pub materials: Vec<MaterialRole>,
    /// Style axis.
    pub styles: Vec<String>,
    /// Playback sizes.
    pub sizes: Vec<PlaybackSize>,
    /// Duration of every candidate, in milliseconds.
    pub duration_ms: u64,
    /// Candidate-count budget declared by the caller.
    pub budget: u64,
    /// Whether the whole batch has been revoked.
    pub revoked: bool,
}

/// Why no set is produced. The refusal carries the numbers; zero work
/// was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// An axis is empty, malformed, or self-contradictory.
    Incomplete,
    /// The axis product overflows.
    Overflow {
        /// Number of materials.
        materials: usize,
        /// Number of styles.
        styles: usize,
        /// Number of sizes.
        sizes: usize,
    },
    /// The product exceeds the budget.
    OverBudget {
        /// Checked product.
        product: u64,
        /// Declared budget.
        budget: u64,
    },
    /// The whole batch is revoked.
    Revoked {
        /// Checked product.
        product: u64,
        /// Declared budget.
        budget: u64,
    },
}

/// One candidate. `verified` is always false here: producing a preview
/// request verifies nobody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Stable identity from seed, role, style, size and duration.
    pub id: String,
    /// Material role.
    pub material_role: String,
    /// Style.
    pub style: String,
    /// Playback size.
    pub size: PlaybackSize,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Whether the material role is present.
    pub covered: bool,
    /// Always false in this module.
    pub verified: bool,
}

/// A request to preview one representative candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRequest {
    /// Candidate to preview.
    pub candidate_id: String,
    /// Style representative for.
    pub style: String,
    /// Size representative for.
    pub size: PlaybackSize,
    /// Always false: a preview verifies no other candidate.
    pub verified: bool,
}

/// An exception in this set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exception {
    /// A material role is missing; only its candidates are uncovered.
    MissingMaterial {
        /// The missing role.
        role: String,
        /// How many candidates that leaves uncovered.
        candidates: usize,
    },
}

/// A style/size group with no covered candidate, so no preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncoveredGroup {
    /// Style.
    pub style: String,
    /// Size.
    pub size: PlaybackSize,
    /// Candidate identities in the group.
    pub candidate_ids: Vec<String>,
}

/// The bounded set: candidates and preview requests only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantSet {
    /// Checked axis product.
    pub product: u64,
    /// Declared budget.
    pub budget: u64,
    /// Every candidate, in fixed order.
    pub candidates: Vec<Candidate>,
    /// One representative preview per covered style/size group.
    pub previews: Vec<PreviewRequest>,
    /// Missing roles.
    pub exceptions: Vec<Exception>,
    /// Groups with no covered candidate.
    pub uncovered_groups: Vec<UncoveredGroup>,
}

/// The axis product, or `None` on overflow.
pub fn checked_product(materials: usize, styles: usize, sizes: usize) -> Option<u64> {
    let materials = u64::try_from(materials).ok()?;
    let styles = u64::try_from(styles).ok()?;
    let sizes = u64::try_from(sizes).ok()?;
    materials.checked_mul(styles)?.checked_mul(sizes)
}

/// Builds the set after checking product, budget and revocation.
///
/// The axes are normalised (sorted, duplicates removed) before the
/// product is computed, so reordering the input changes nothing.
/// Overflow, over budget or a wholly revoked batch refuse with the
/// numbers and zero candidates produced.
///
/// # Errors
///
/// Returns [`Refusal::Incomplete`] for an empty or malformed axis, a
/// role declared both present and missing, a zero size or duration;
/// [`Refusal::Overflow`] when the product does not fit; then
/// [`Refusal::Revoked`] or [`Refusal::OverBudget`] before any work.
pub fn build(request: &VariantRequest) -> Result<VariantSet, Refusal> {
    let materials = normalise_materials(&request.materials)?;
    let styles = normalise_styles(&request.styles)?;
    let sizes = normalise_sizes(&request.sizes)?;
    if request.duration_ms == 0 {
        return Err(Refusal::Incomplete);
    }

    // Everything is checked before a single candidate is produced.
    let product =
        checked_product(materials.len(), styles.len(), sizes.len()).ok_or(Refusal::Overflow {
            materials: materials.len(),
            styles: styles.len(),
            sizes: sizes.len(),
        })?;
    if request.revoked {
        return Err(Refusal::Revoked {
            product,
            budget: request.budget,
        });
    }
    if product > request.budget {
        return Err(Refusal::OverBudget {
            product,
            budget: request.budget,
        });
    }

    let mut candidates = Vec::new();
    for material in &materials {
        for style in &styles {
            for size in &sizes {
                candidates.push(Candidate {
                    id: identity(
                        request.seed,
                        &material.role,
                        style,
                        *size,
                        request.duration_ms,
                    ),
                    material_role: material.role.clone(),
                    style: style.clone(),
                    size: *size,
                    duration_ms: request.duration_ms,
                    covered: material.present,
                    verified: false,
                });
            }
        }
    }

    // One pass groups the candidates by style/size, counts each missing
    // role's uncovered candidates, and keeps the first covered
    // representative per group (candidates are generated role-major in
    // sorted order, so that pick is deterministic).
    let mut groups: std::collections::BTreeMap<(String, PlaybackSize), Group> =
        std::collections::BTreeMap::new();
    let mut uncovered_by_role: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for candidate in &candidates {
        let group = groups
            .entry((candidate.style.clone(), candidate.size))
            .or_default();
        group.candidate_ids.push(candidate.id.clone());
        if candidate.covered {
            if group.representative.is_none() {
                group.representative = Some(candidate.id.clone());
            }
        } else {
            *uncovered_by_role
                .entry(candidate.material_role.clone())
                .or_default() += 1;
        }
    }

    let mut exceptions = Vec::new();
    for material in &materials {
        if !material.present {
            exceptions.push(Exception::MissingMaterial {
                role: material.role.clone(),
                candidates: uncovered_by_role
                    .get(&material.role)
                    .copied()
                    .unwrap_or_default(),
            });
        }
    }

    // One representative preview per covered group; a group with none is
    // listed uncovered. A preview verifies nobody, in this group or any
    // other.
    let mut previews = Vec::new();
    let mut uncovered_groups = Vec::new();
    for ((style, size), group) in groups {
        match group.representative {
            Some(candidate_id) => previews.push(PreviewRequest {
                candidate_id,
                style,
                size,
                verified: false,
            }),
            None => uncovered_groups.push(UncoveredGroup {
                style,
                size,
                candidate_ids: group.candidate_ids,
            }),
        }
    }

    Ok(VariantSet {
        product,
        budget: request.budget,
        candidates,
        previews,
        exceptions,
        uncovered_groups,
    })
}

fn well_formed(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

fn normalise_materials(materials: &[MaterialRole]) -> Result<Vec<MaterialRole>, Refusal> {
    if materials.is_empty() || materials.iter().any(|m| !well_formed(&m.role)) {
        return Err(Refusal::Incomplete);
    }
    let mut sorted = materials.to_vec();
    sorted.sort();
    let mut unique: Vec<MaterialRole> = Vec::with_capacity(sorted.len());
    for material in sorted {
        match unique.last() {
            Some(previous) if previous.role == material.role => {
                if previous.present != material.present {
                    return Err(Refusal::Incomplete);
                }
            }
            _ => unique.push(material),
        }
    }
    Ok(unique)
}

fn normalise_styles(styles: &[String]) -> Result<Vec<String>, Refusal> {
    if styles.is_empty() || styles.iter().any(|style| !well_formed(style)) {
        return Err(Refusal::Incomplete);
    }
    let mut sorted = styles.to_vec();
    sorted.sort();
    sorted.dedup();
    Ok(sorted)
}

fn normalise_sizes(sizes: &[PlaybackSize]) -> Result<Vec<PlaybackSize>, Refusal> {
    if sizes.is_empty() || sizes.iter().any(|size| size.width == 0 || size.height == 0) {
        return Err(Refusal::Incomplete);
    }
    let mut sorted = sizes.to_vec();
    sorted.sort();
    sorted.dedup();
    Ok(sorted)
}

/// Per-group accumulator built in one pass over the candidates.
#[derive(Default)]
struct Group {
    representative: Option<String>,
    candidate_ids: Vec<String>,
}

/// Stable identity: the canonical (seed, role, style, size, duration)
/// tuple itself, length-prefixed so no part can bleed into the next.
/// The encoding is injective — distinct tuples never share an
/// identity — and reordering the input cannot change it. Never a file
/// name, never a time.
fn identity(seed: u64, role: &str, style: &str, size: PlaybackSize, duration_ms: u64) -> String {
    format!(
        "variant-v1/{seed}/{}:{role}/{}:{style}/{}x{}/{duration_ms}",
        role.len(),
        style.len(),
        size.width,
        size.height,
    )
}

/// One started batch. Cancellation or revocation withholds the late
/// result, and resources are returned only once it has drained.
pub struct Batch {
    pending: Option<VariantSet>,
    cancelled: bool,
    revoked: bool,
    drained: bool,
}

impl Batch {
    /// Checks first, then starts. On refusal nothing was started.
    pub fn start(request: &VariantRequest) -> Result<Self, Refusal> {
        Ok(Self {
            pending: Some(build(request)?),
            cancelled: false,
            revoked: false,
            drained: false,
        })
    }

    /// Cancels the batch. Resources are not returned yet.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Revokes the whole batch. Resources are not returned yet.
    pub fn revoke(&mut self) {
        self.revoked = true;
    }

    /// Whether the batch was cancelled.
    pub fn cancelled(&self) -> bool {
        self.cancelled
    }

    /// Whether the batch was revoked.
    pub fn revoked(&self) -> bool {
        self.revoked
    }

    /// Whether drained work has returned its resources.
    pub fn resources_returned(&self) -> bool {
        self.drained
    }

    /// Takes the result, unless cancelled or revoked: a late result is
    /// dropped, never delivered.
    pub fn finish(&mut self) -> Option<VariantSet> {
        let pending = self.pending.take();
        self.drained = true;
        if self.cancelled || self.revoked {
            None
        } else {
            pending
        }
    }
}

#[cfg(test)]
mod tests;
