// SPDX-License-Identifier: AGPL-3.0-or-later

//! Read-only creative capability discovery. Describes only; applies nothing.

use crate::Command;
use crate::editing_recipes::Capabilities;
use crate::editing_rules::{Recipe, Rule};

/// The only discovery contract revision this build serves. This is
/// the query contract's own revision; it is not a project revision
/// and not an owner (descriptor) revision.
pub const CURRENT: u32 = 1;
/// The only owner descriptor revision this build can bind.
///
/// This is the single update point for descriptor revisions: every
/// decision in this module compares an owner's [`Descriptor::version`]
/// with this constant, and no other literal is used for that. A
/// revision older than this one is described only and never binds;
/// a revision newer than this one is unknown and is refused.
///
/// # Update responsibility
///
/// An owner that changes what its descriptors mean MUST bump its
/// descriptor revision and update this constant in the same change,
/// together with the tests in `creative_discovery/tests.rs`. Leaving
/// the constant behind is safe (the new revision is refused); raising
/// it without the owner would read new descriptors with old meaning.
/// The cross-owner test
/// `every_owner_descriptor_revision_is_supported_by_this_build` fails
/// when an owner is ahead of this constant.
pub const DESCRIPTOR_CURRENT: u32 = 1;
/// Largest visible-instance slice one query may carry.
pub const MAX_VISIBLE: usize = 256;
/// Largest capability-descriptor slice one query may carry.
pub const MAX_CAPABILITIES: usize = 256;
/// Largest page a caller may ask for.
pub const MAX_PAGE_ITEMS: usize = 32;
/// Page size used when the caller does not ask for one.
pub const DEFAULT_PAGE_ITEMS: usize = 8;
/// Largest short text (id, term, key, name, alias) one query may carry.
pub const MAX_TEXT: usize = 512;
/// Largest detail text one descriptor may carry.
pub const MAX_DETAIL: usize = 4096;
/// Largest blocking reason one descriptor may carry. Reasons are
/// refused whole above this bound, never truncated inside it.
pub const MAX_BLOCK_REASON: usize = 1024;

/// Support level of a described capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SupportLevel {
    /// The current build can perform it through its owner.
    Native,
    /// The current build can only describe it.
    DescriptionOnly,
}

/// A role a capability needs before it can be bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoleKind {
    /// Who moves.
    Actor,
    /// What the actor moves relative to.
    Reference,
    /// What must stay untouched.
    Preserved,
    /// The single thing attended to.
    Target,
}

/// One capability as described by its existing owner. Callers build
/// these from the owners (for example [`editing_rule_descriptors`]);
/// this module keeps no catalogue of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descriptor {
    /// Owner identity, such as `editing-rules/speed`.
    pub id: String,
    /// Owner revision of this descriptor.
    pub version: u32,
    /// How this build supports it.
    pub support: SupportLevel,
    /// Roles a binding needs, in fixed order.
    pub required_roles: Vec<RoleKind>,
    /// Owner-reviewed aliases (for example bilingual terms).
    pub aliases: Vec<String>,
    /// Owner detail text, returned only on request.
    pub detail: String,
    /// Full blocking reason, when the capability is blocked. Never cut.
    pub block: Option<String>,
}

/// One instance the caller may see. Anything absent from this slice,
/// or not authorised, is indistinguishable from not existing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleInstance {
    /// Opaque instance key.
    pub key: String,
    /// Display name, not unique.
    pub name: String,
    /// Revision in which this identity was verified.
    pub version: u32,
    /// Whether the caller may see this instance at all.
    pub authorised: bool,
    /// Whether this instance is the camera.
    pub camera: bool,
}

/// How a role refers to a visible instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    /// By opaque key.
    Key(String),
    /// By display name; must match exactly one visible instance.
    Name(String),
}

/// A question about one term and its roles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermQuery {
    /// Term, id or owner alias, matched exactly.
    pub term: String,
    /// Who moves, when the term needs an actor.
    pub actor: Option<Selector>,
    /// What the actor moves relative to.
    pub reference: Option<Selector>,
    /// What must stay untouched.
    pub preserved: Vec<Selector>,
    /// The single thing attended to, when the term needs a target.
    pub target: Option<Selector>,
    /// Whether the camera is locked for this composition.
    pub camera_locked: bool,
}

/// The one question a query asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// List every allowed capability.
    List,
    /// Ask about one term.
    Term(TermQuery),
}

/// One read-only discovery query, served identically to API and MCP
/// callers. It carries only the caller's visible slice and the
/// owner-supplied allowed descriptors; it never scans a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    /// What is being asked.
    pub question: Question,
    /// Instances the caller may see.
    pub visible: Vec<VisibleInstance>,
    /// Capabilities the owners allow for this build and caller.
    pub capabilities: Vec<Descriptor>,
    /// Discovery contract revision requested by the caller.
    pub version: u32,
    /// Project revision the visible slice was verified against. An
    /// instance verified in an older project revision is stale for
    /// this query; one verified in this revision is current no
    /// matter what the contract revision is.
    pub project_revision: u32,
    /// Round trips the caller already spent reaching this query
    /// (for example earlier pages), as measured by the caller. This
    /// module cannot observe transport, so it adds exactly one for
    /// the call it answers and claims nothing more.
    pub client_round_trips: u32,
    /// Whether detail text is wanted. Compact is the default.
    pub detail: bool,
    /// Page size requested; the default applies when absent.
    pub page_size: Option<usize>,
    /// Continuation from a previous page of the same query.
    pub cursor: Option<String>,
}

impl Discovery {
    /// A compact first-page query at the current revision.
    pub fn new(question: Question) -> Self {
        Self {
            question,
            visible: Vec::new(),
            capabilities: Vec::new(),
            version: CURRENT,
            project_revision: 1,
            client_round_trips: 0,
            detail: false,
            page_size: None,
            cursor: None,
        }
    }
}

/// One role bound to a resolved visible key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundRole {
    /// The role.
    pub role: RoleKind,
    /// Resolved visible key (never a display name).
    pub key: String,
}

/// One answered capability. `detail` is present only on request;
/// `block`, when present, is the owner's full reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Owner identity.
    pub id: String,
    /// Owner revision.
    pub version: u32,
    /// Support level in this build.
    pub support: SupportLevel,
    /// Roles a binding still needs, in fixed order.
    pub required_roles: Vec<RoleKind>,
    /// Full blocking reason, when blocked.
    pub block: Option<String>,
    /// Roles resolved for a term query, in fixed order.
    pub bound_roles: Vec<BoundRole>,
    /// Owner detail text, only when requested.
    pub detail: Option<String>,
}

/// Cold-start cost of one finished query, as numbers only. `tokens`
/// estimates the returned item text at four characters per token,
/// rounded up; it is not a provider count, and no saving is claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    /// Estimated tokens in the returned page.
    pub tokens: u32,
    /// Round trips spent on this query: the caller's reported prior
    /// trips plus one for the call answered here.
    pub round_trips: u32,
    /// 0-based position in the full sorted answer of the first
    /// non-blocked item on this page, when there is one.
    pub first_acceptable: Option<u32>,
}

/// Why a query produced no items. [`Refusal::Unavailable`] is the
/// same for an unauthorised target and for one that does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The target is not visible to this caller, or does not exist.
    Unavailable,
    /// A known older contract revision was requested.
    StaleVersion {
        /// Requested revision.
        requested: u32,
        /// Revision this build serves.
        current: u32,
    },
    /// An unknown contract revision was requested.
    UnknownVersion {
        /// Requested revision.
        requested: u32,
        /// Revision this build serves.
        current: u32,
    },
    /// A visible key was verified only in an older revision.
    StaleIdentifier {
        /// The caller's own key, echoed back.
        key: String,
    },
    /// No allowed descriptor defines the term.
    Unsupported {
        /// The term that was asked about.
        what: String,
        /// Why it is unsupported. No capability is invented.
        reason: String,
    },
    /// A name matches several visible instances.
    AmbiguousName {
        /// Role carrying the ambiguous name.
        role: RoleKind,
    },
    /// The query is malformed or contradictory.
    Invalid {
        /// Why.
        reason: String,
    },
    /// A query input exceeds its bound; nothing was silently cut.
    Oversized {
        /// Which input.
        what: &'static str,
        /// Requested size.
        requested: usize,
        /// Largest accepted size.
        max: usize,
    },
    /// The requested page size is outside the accepted range.
    InvalidPage {
        /// Requested page size.
        requested: usize,
        /// Largest accepted page size.
        max: usize,
    },
    /// The continuation does not belong to this query.
    InvalidCursor,
}

/// The answer to one [`Discovery`], plus the cost of asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// One page of descriptions, in fixed order.
    pub items: Vec<Item>,
    /// Continuation for the next page, when more remain.
    pub continuation: Option<String>,
    /// Whole-query refusal, when there are no items.
    pub refused: Option<Refusal>,
    /// Numbers for this query. No saving is claimed.
    pub cost: Cost,
}

/// Descriptors for the editing-rules owner, derived from its catalog
/// at call time rather than copied into a second catalogue. Withdrawn
/// entries are not allowed and are omitted. Support follows the
/// recipes owner: the wait recipe is native only while its split and
/// speed capabilities are allowed, and the focus recipe stays
/// description-only even when a focus module is merely described.
pub fn editing_rule_descriptors(caps: Capabilities) -> Vec<Descriptor> {
    let split = caps.supports(&Command::SplitClips {
        clip_ids: Vec::new(),
        time: 0.0,
    });
    let speed = caps.supports(&Command::SetClipSpeed {
        clip_id: String::new(),
        speed: 1.0,
        ripple: false,
    });
    let mut descriptors = Vec::new();
    for entry in crate::editing_rules::catalog() {
        if entry
            .withdrawn_from
            .is_some_and(|first| first <= crate::editing_rules::CURRENT)
        {
            continue;
        }
        let name = match entry.rule {
            Rule::Speed => "speed",
            Rule::Attention => "attention",
            Rule::Camera => "camera",
            Rule::SilentDeletion => "silent-deletion",
            Rule::BeatAlignment => "beat-alignment",
        };
        let (support, block) = match entry.recipe {
            Some(Recipe::RetainWait(_)) if split && speed => (SupportLevel::Native, None),
            Some(Recipe::RetainWait(_)) => (
                SupportLevel::DescriptionOnly,
                Some(
                    "requires native split and speed capabilities that are not allowed in this build"
                        .to_string(),
                ),
            ),
            _ => (SupportLevel::DescriptionOnly, None),
        };
        // The attention entry applies only to a visible verified
        // target; the other entries name no instance role. Roles
        // are derived from the owner's own applies/veto text, not
        // invented per rule.
        let required_roles = match entry.rule {
            Rule::Attention => vec![RoleKind::Target],
            _ => Vec::new(),
        };
        descriptors.push(Descriptor {
            id: format!("editing-rules/{name}"),
            version: entry.revision,
            support,
            required_roles,
            aliases: vec![name.to_string()],
            detail: format!(
                "applies: {}; veto: {}; counterexample: {}",
                entry.applies, entry.veto, entry.counterexample
            ),
            block,
        });
    }
    descriptors
}

/// How this build treats one owner descriptor revision, decided in
/// one place against [`DESCRIPTOR_CURRENT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DescriptorRevision {
    /// The current revision: may bind.
    Bindable,
    /// An older revision: described only, never bound.
    DescribeOnly,
    /// A revision newer than this build knows: refused, never bound.
    Unknown,
}

fn descriptor_revision(version: u32) -> DescriptorRevision {
    use std::cmp::Ordering;
    match version.cmp(&DESCRIPTOR_CURRENT) {
        Ordering::Greater => DescriptorRevision::Unknown,
        Ordering::Equal => DescriptorRevision::Bindable,
        Ordering::Less => DescriptorRevision::DescribeOnly,
    }
}

fn refused(refusal: Refusal, prior_round_trips: u32) -> Answer {
    Answer {
        items: Vec::new(),
        continuation: None,
        refused: Some(refusal),
        cost: Cost {
            tokens: 0,
            round_trips: prior_round_trips.saturating_add(1),
            first_acceptable: None,
        },
    }
}

fn well_formed(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && !text.chars().any(char::is_control)
}

fn check_text(text: &str, max: usize, what: &'static str) -> Result<(), Refusal> {
    if text.len() > max {
        return Err(Refusal::Oversized {
            what,
            requested: text.len(),
            max,
        });
    }
    if !well_formed(text) {
        return Err(Refusal::Invalid {
            reason: format!("malformed {what}"),
        });
    }
    Ok(())
}

struct Resolved {
    key: String,
    index: usize,
}

fn resolve(
    selector: &Selector,
    role: RoleKind,
    visible: &[VisibleInstance],
) -> Result<Resolved, Refusal> {
    let mut hits = visible
        .iter()
        .enumerate()
        .filter(|(_, instance)| instance.authorised)
        .filter(|(_, instance)| match selector {
            Selector::Key(key) => instance.key == *key,
            Selector::Name(name) => instance.name == *name,
        });
    let Some((index, instance)) = hits.next() else {
        return Err(Refusal::Unavailable);
    };
    if hits.next().is_some() {
        return Err(Refusal::AmbiguousName { role });
    }
    Ok(Resolved {
        key: instance.key.clone(),
        index,
    })
}

fn normalise_roles(roles: &[RoleKind]) -> Vec<RoleKind> {
    let mut roles = roles.to_vec();
    roles.sort();
    roles.dedup();
    roles
}

fn make_item(
    descriptor: &Descriptor,
    want_detail: bool,
    block: Option<String>,
    bound_roles: Vec<BoundRole>,
) -> Item {
    Item {
        id: descriptor.id.clone(),
        version: descriptor.version,
        support: descriptor.support,
        required_roles: normalise_roles(&descriptor.required_roles),
        block,
        bound_roles,
        detail: want_detail.then(|| descriptor.detail.clone()),
    }
}

fn page_cost(items: &[Item], full: &[Item], offset: usize, prior_round_trips: u32) -> Cost {
    let chars: usize = items
        .iter()
        .map(|item| {
            item.id.len()
                + item.detail.as_ref().map_or(0, String::len)
                + item.block.as_ref().map_or(0, String::len)
                + item
                    .bound_roles
                    .iter()
                    .map(|bound| bound.key.len())
                    .sum::<usize>()
        })
        .sum();
    let tokens = if chars == 0 {
        0
    } else {
        u32::try_from(chars.div_ceil(4)).unwrap_or(u32::MAX)
    };
    let first_acceptable = (offset..offset + items.len())
        .find(|&index| full[index].block.is_none())
        .map(|index| u32::try_from(index).unwrap_or(u32::MAX));
    Cost {
        tokens,
        round_trips: prior_round_trips.saturating_add(1),
        first_acceptable,
    }
}

/// Answers one discovery query. Read-only: nothing is applied, no
/// project is scanned, and the same input always yields an equal
/// answer. Checks run in this order: input bounds, then target
/// authorisation ([`Refusal::Unavailable`], identical for missing
/// targets, before any name, version or term diagnostic), then
/// contract and identifier versions, then term and role validity,
/// then paging. Blocking reasons are returned whole.
pub fn discover(discovery: &Discovery) -> Answer {
    match answer(discovery) {
        Ok(answer) => answer,
        Err(refusal) => refused(refusal, discovery.client_round_trips),
    }
}

fn answer(discovery: &Discovery) -> Result<Answer, Refusal> {
    // Input bounds first: nothing is silently cut, and no diagnostic
    // below depends on the size of a slice the caller supplied.
    if discovery.visible.len() > MAX_VISIBLE {
        return Err(Refusal::Oversized {
            what: "visible",
            requested: discovery.visible.len(),
            max: MAX_VISIBLE,
        });
    }
    if discovery.capabilities.len() > MAX_CAPABILITIES {
        return Err(Refusal::Oversized {
            what: "capabilities",
            requested: discovery.capabilities.len(),
            max: MAX_CAPABILITIES,
        });
    }
    for instance in &discovery.visible {
        check_text(&instance.key, MAX_TEXT, "visible key")?;
        check_text(&instance.name, MAX_TEXT, "visible name")?;
    }
    for descriptor in &discovery.capabilities {
        check_text(&descriptor.id, MAX_TEXT, "capability id")?;
        check_text(&descriptor.detail, MAX_DETAIL, "capability detail")?;
        for alias in &descriptor.aliases {
            check_text(alias, MAX_TEXT, "capability alias")?;
        }
        if let Some(block) = &descriptor.block {
            check_text(block, MAX_BLOCK_REASON, "blocking reason")?;
        }
    }
    let mut sorted = discovery.capabilities.clone();
    sorted.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.support.cmp(&b.support))
            .then_with(|| a.detail.cmp(&b.detail))
            .then_with(|| a.block.cmp(&b.block))
            .then_with(|| a.aliases.cmp(&b.aliases))
            .then_with(|| a.required_roles.cmp(&b.required_roles))
    });
    if sorted.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(Refusal::Invalid {
            reason: "duplicate capability id".into(),
        });
    }

    // Authorisation before name, version or term diagnostics: an
    // unauthorised target is indistinguishable from a missing one.
    let term = match &discovery.question {
        Question::List => None,
        Question::Term(query) => {
            check_text(&query.term, MAX_TEXT, "term")?;
            if query.preserved.len() > MAX_VISIBLE {
                return Err(Refusal::Oversized {
                    what: "preserved",
                    requested: query.preserved.len(),
                    max: MAX_VISIBLE,
                });
            }
            for selector in query
                .actor
                .iter()
                .chain(query.reference.iter())
                .chain(&query.preserved)
                .chain(query.target.iter())
            {
                match selector {
                    Selector::Key(key) => check_text(key, MAX_TEXT, "selector")?,
                    Selector::Name(name) => check_text(name, MAX_TEXT, "selector")?,
                }
            }
            let actor = query
                .actor
                .as_ref()
                .map(|selector| resolve(selector, RoleKind::Actor, &discovery.visible))
                .transpose()?;
            let reference = query
                .reference
                .as_ref()
                .map(|selector| resolve(selector, RoleKind::Reference, &discovery.visible))
                .transpose()?;
            let mut preserved = Vec::new();
            for selector in &query.preserved {
                preserved.push(resolve(selector, RoleKind::Preserved, &discovery.visible)?);
            }
            let target = query
                .target
                .as_ref()
                .map(|selector| resolve(selector, RoleKind::Target, &discovery.visible))
                .transpose()?;
            Some((query, actor, reference, preserved, target))
        }
    };

    if discovery.version == 0 {
        return Err(Refusal::StaleVersion {
            requested: 0,
            current: CURRENT,
        });
    }
    if discovery.version != CURRENT {
        return Err(Refusal::UnknownVersion {
            requested: discovery.version,
            current: CURRENT,
        });
    }

    // Instance versions are project revisions, compared only with
    // the query's project revision — never with the contract
    // revision above.
    if let Some((_, actor, reference, preserved, target)) = &term {
        for resolved in actor
            .iter()
            .chain(reference.iter())
            .chain(preserved.iter())
            .chain(target.iter())
        {
            let verified = discovery.visible[resolved.index].version;
            if verified < discovery.project_revision {
                return Err(Refusal::StaleIdentifier {
                    key: resolved.key.clone(),
                });
            }
            if verified > discovery.project_revision {
                return Err(Refusal::Invalid {
                    reason: format!(
                        "instance {} was verified in a newer project revision",
                        resolved.key
                    ),
                });
            }
        }
    }

    let fingerprint = fingerprint(discovery, &sorted);

    let page_size = match discovery.page_size {
        None => DEFAULT_PAGE_ITEMS,
        Some(size) if size == 0 || size > MAX_PAGE_ITEMS => {
            return Err(Refusal::InvalidPage {
                requested: size,
                max: MAX_PAGE_ITEMS,
            });
        }
        Some(size) => size,
    };
    // A cursor is bound to the query that minted it: its offset is
    // accepted only with that query's fingerprint, so a foreign
    // cursor is refused whole instead of silently skipping items
    // (which could hide a blocked one) on a different query.
    let offset = match &discovery.cursor {
        None => 0,
        Some(cursor) => {
            let Some(rest) = cursor.strip_prefix("v1:") else {
                return Err(Refusal::InvalidCursor);
            };
            let Some((digits, minted)) = rest.split_once(':') else {
                return Err(Refusal::InvalidCursor);
            };
            if minted != fingerprint {
                return Err(Refusal::InvalidCursor);
            }
            let Ok(parsed) = digits.parse::<usize>() else {
                return Err(Refusal::InvalidCursor);
            };
            if parsed.to_string() != digits {
                return Err(Refusal::InvalidCursor);
            }
            parsed
        }
    };

    let full: Vec<Item> = match &term {
        // An owner revision this build does not know is refused whole:
        // silently omitting it would let the caller read the rest as
        // complete.
        None => {
            for descriptor in &sorted {
                if descriptor_revision(descriptor.version) == DescriptorRevision::Unknown {
                    return Err(Refusal::Invalid {
                        reason: format!(
                            "unknown descriptor revision {} for {}",
                            descriptor.version, descriptor.id
                        ),
                    });
                }
            }
            sorted
                .iter()
                .map(|descriptor| {
                    make_item(
                        descriptor,
                        discovery.detail,
                        descriptor.block.clone(),
                        Vec::new(),
                    )
                })
                .collect()
        }
        Some((query, actor, reference, preserved, target)) => {
            let matches: Vec<&Descriptor> = sorted
                .iter()
                .filter(|descriptor| {
                    descriptor.id == query.term
                        || descriptor.aliases.iter().any(|alias| alias == &query.term)
                })
                .collect();
            let descriptor = match matches.as_slice() {
                [] => {
                    return Err(Refusal::Unsupported {
                        what: query.term.clone(),
                        reason: "no allowed descriptor defines this term".into(),
                    });
                }
                [only] => only,
                _ => {
                    return Err(Refusal::Invalid {
                        reason: "term matches multiple allowed descriptors".into(),
                    });
                }
            };
            if descriptor_revision(descriptor.version) == DescriptorRevision::Unknown {
                return Err(Refusal::Invalid {
                    reason: format!(
                        "unknown descriptor revision {} for {}",
                        descriptor.version, descriptor.id
                    ),
                });
            }
            let required = normalise_roles(&descriptor.required_roles);
            for role in &required {
                let missing = match role {
                    RoleKind::Actor => actor.is_none(),
                    RoleKind::Reference => reference.is_none(),
                    RoleKind::Preserved => preserved.is_empty(),
                    RoleKind::Target => target.is_none(),
                };
                if missing {
                    return Err(Refusal::Invalid {
                        reason: format!("missing required role: {}", role_name(*role)),
                    });
                }
            }
            if let (Some(actor), Some(reference)) = (actor, reference)
                && actor.key == reference.key
            {
                return Err(Refusal::Invalid {
                    reason: "actor and reference must differ".into(),
                });
            }
            let mut preserved_keys: Vec<String> =
                preserved.iter().map(|item| item.key.clone()).collect();
            preserved_keys.sort();
            preserved_keys.dedup();
            if let Some(actor) = actor
                && preserved_keys.contains(&actor.key)
            {
                return Err(Refusal::Invalid {
                    reason: "preserved role conflicts with actor".into(),
                });
            }
            if let Some(reference) = reference
                && preserved_keys.contains(&reference.key)
            {
                return Err(Refusal::Invalid {
                    reason: "preserved role conflicts with reference".into(),
                });
            }
            if query.camera_locked
                && actor
                    .as_ref()
                    .is_some_and(|item| discovery.visible[item.index].camera)
            {
                return Err(Refusal::Invalid {
                    reason: "camera actor cannot move under a camera lock".into(),
                });
            }
            let (block, bound_roles) =
                if descriptor_revision(descriptor.version) == DescriptorRevision::DescribeOnly {
                    (
                        Some(format!(
                            "revision {} describes only and cannot bind a new intent in this build",
                            descriptor.version
                        )),
                        Vec::new(),
                    )
                } else if descriptor.block.is_some() {
                    (descriptor.block.clone(), Vec::new())
                } else {
                    let mut bound = Vec::new();
                    if let Some(actor) = actor {
                        bound.push(BoundRole {
                            role: RoleKind::Actor,
                            key: actor.key.clone(),
                        });
                    }
                    if let Some(reference) = reference {
                        bound.push(BoundRole {
                            role: RoleKind::Reference,
                            key: reference.key.clone(),
                        });
                    }
                    for key in &preserved_keys {
                        bound.push(BoundRole {
                            role: RoleKind::Preserved,
                            key: key.clone(),
                        });
                    }
                    if let Some(target) = target {
                        bound.push(BoundRole {
                            role: RoleKind::Target,
                            key: target.key.clone(),
                        });
                    }
                    (None, bound)
                };
            vec![make_item(descriptor, discovery.detail, block, bound_roles)]
        }
    };

    if offset > full.len() {
        return Err(Refusal::InvalidCursor);
    }
    let page: Vec<Item> = full.iter().skip(offset).take(page_size).cloned().collect();
    let next = offset + page.len();
    let continuation = (next < full.len()).then(|| format!("v1:{next}:{fingerprint}"));
    let cost = page_cost(&page, &full, offset, discovery.client_round_trips);
    Ok(Answer {
        items: page,
        continuation,
        refused: None,
        cost,
    })
}

fn push_field(out: &mut String, field: &str) {
    out.push_str(&field.len().to_string());
    out.push(':');
    out.push_str(field);
    out.push('|');
}

fn selector_text(selector: &Option<Selector>) -> String {
    match selector {
        None => "none".to_string(),
        Some(Selector::Key(key)) => format!("key:{key}"),
        Some(Selector::Name(name)) => format!("name:{name}"),
    }
}

/// Deterministic identity of one query (everything except paging and
/// the caller's round-trip count), so a continuation can be bound
/// to the query that minted it. FNV-1a over length-prefixed
/// canonical fields; capability and visible order are normalised
/// first, so reordering either slice does not change the identity.
fn fingerprint(discovery: &Discovery, sorted: &[Descriptor]) -> String {
    let mut canonical = String::new();
    push_field(&mut canonical, &discovery.version.to_string());
    push_field(&mut canonical, &discovery.project_revision.to_string());
    push_field(&mut canonical, if discovery.detail { "1" } else { "0" });
    match &discovery.question {
        Question::List => push_field(&mut canonical, "list"),
        Question::Term(query) => {
            push_field(&mut canonical, "term");
            push_field(&mut canonical, &query.term);
            push_field(&mut canonical, &selector_text(&query.actor));
            push_field(&mut canonical, &selector_text(&query.reference));
            let preserved: Vec<String> = query
                .preserved
                .iter()
                .map(|selector| selector_text(&Some(selector.clone())))
                .collect();
            push_field(&mut canonical, &preserved.join(","));
            push_field(&mut canonical, &selector_text(&query.target));
            push_field(&mut canonical, if query.camera_locked { "1" } else { "0" });
        }
    }
    let mut visible: Vec<&VisibleInstance> = discovery.visible.iter().collect();
    visible.sort_by(|a, b| {
        a.key
            .cmp(&b.key)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.authorised.cmp(&b.authorised))
            .then_with(|| a.camera.cmp(&b.camera))
    });
    for instance in visible {
        push_field(&mut canonical, &instance.key);
        push_field(&mut canonical, &instance.name);
        push_field(&mut canonical, &instance.version.to_string());
        push_field(&mut canonical, if instance.authorised { "1" } else { "0" });
        push_field(&mut canonical, if instance.camera { "1" } else { "0" });
    }
    for descriptor in sorted {
        push_field(&mut canonical, &descriptor.id);
        push_field(&mut canonical, &descriptor.version.to_string());
        push_field(
            &mut canonical,
            match descriptor.support {
                SupportLevel::Native => "native",
                SupportLevel::DescriptionOnly => "description-only",
            },
        );
        let roles: Vec<&str> = normalise_roles(&descriptor.required_roles)
            .iter()
            .map(|role| role_name(*role))
            .collect();
        push_field(&mut canonical, &roles.join(","));
        let mut aliases = descriptor.aliases.clone();
        aliases.sort();
        push_field(&mut canonical, &aliases.join(","));
        push_field(&mut canonical, &descriptor.detail);
        push_field(&mut canonical, descriptor.block.as_deref().unwrap_or(""));
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in canonical.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn role_name(role: RoleKind) -> &'static str {
    match role {
        RoleKind::Actor => "actor",
        RoleKind::Reference => "reference",
        RoleKind::Preserved => "preserved",
        RoleKind::Target => "target",
    }
}

#[cfg(test)]
mod tests;
