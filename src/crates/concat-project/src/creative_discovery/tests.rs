use super::*;
use crate::editing_recipes::{Capabilities, Capability};

fn visible(key: &str, name: &str) -> VisibleInstance {
    VisibleInstance {
        key: key.into(),
        name: name.into(),
        version: 1,
        authorised: true,
        camera: false,
    }
}

fn descriptor(id: &str) -> Descriptor {
    Descriptor {
        id: id.into(),
        version: 1,
        support: SupportLevel::DescriptionOnly,
        required_roles: Vec::new(),
        aliases: Vec::new(),
        detail: format!("detail for {id}"),
        block: None,
    }
}

fn orbit_descriptor() -> Descriptor {
    Descriptor {
        id: "creative-intents/Orbit".into(),
        version: 1,
        support: SupportLevel::DescriptionOnly,
        required_roles: vec![RoleKind::Actor, RoleKind::Reference, RoleKind::Preserved],
        aliases: vec!["orbit".into(), "環繞".into()],
        detail: "subject orbits a reference on the composition surface".into(),
        block: None,
    }
}

fn list_query(capabilities: Vec<Descriptor>) -> Discovery {
    Discovery {
        capabilities,
        ..Discovery::new(Question::List)
    }
}

fn term_query(term: &str) -> TermQuery {
    TermQuery {
        term: term.into(),
        actor: None,
        reference: None,
        preserved: Vec::new(),
        target: None,
        camera_locked: false,
    }
}

// spectra-scenario: creative-discovery / An unsupported term is named, not invented
#[test]
fn unsupported_term_is_named_not_invented() {
    let mut query = Discovery::new(Question::Term(term_query("teleport")));
    query.capabilities = vec![orbit_descriptor()];
    let answer = discover(&query);
    assert_eq!(
        answer.refused,
        Some(Refusal::Unsupported {
            what: "teleport".into(),
            reason: "no allowed descriptor defines this term".into(),
        })
    );
    assert!(answer.items.is_empty());
    assert!(answer.continuation.is_none());
}

// spectra-scenario: creative-discovery / An unauthorised target is unavailable
#[test]
fn unauthorised_target_matches_missing_target() {
    let run = |visible: Vec<VisibleInstance>| {
        let mut query = term_query("orbit");
        query.actor = Some(Selector::Key("7".into()));
        query.reference = Some(Selector::Key("8".into()));
        query.preserved = vec![Selector::Key("9".into())];
        let mut discovery = Discovery::new(Question::Term(query));
        discovery.visible = visible;
        discovery.capabilities = vec![orbit_descriptor()];
        discover(&discovery)
    };
    let present_but_hidden = vec![
        visible("7", "group"),
        visible("8", "centre"),
        VisibleInstance {
            authorised: false,
            ..visible("9", "title")
        },
    ];
    let absent = vec![visible("7", "group"), visible("8", "centre")];
    let hidden_answer = run(present_but_hidden);
    let missing_answer = run(absent);
    assert_eq!(hidden_answer, missing_answer);
    assert_eq!(hidden_answer.refused, Some(Refusal::Unavailable));
    assert!(hidden_answer.items.is_empty());
}

// spectra-scenario: creative-discovery / An unauthorised target is unavailable
#[test]
fn hidden_target_precedes_version_and_term_diagnostics() {
    // Key 9 is hidden, the contract version is unknown, and the term
    // is unsupported: only Unavailable may come back.
    let mut query = term_query("no-such-term");
    query.preserved = vec![Selector::Key("9".into())];
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.version = 2;
    discovery.visible = vec![visible("7", "group")];
    discovery.capabilities = vec![orbit_descriptor()];
    let answer = discover(&discovery);
    assert_eq!(answer.refused, Some(Refusal::Unavailable));
    assert!(answer.items.is_empty());
}

// spectra-scenario: creative-discovery / A locked composition still binds an intent
#[test]
fn locked_composition_binds_orbit_roles_and_applies_nothing() {
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Key("7".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    query.camera_locked = true;
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        visible("7", "group"),
        visible("8", "centre"),
        visible("9", "title"),
    ];
    discovery.capabilities = vec![orbit_descriptor()];
    let before = discovery.clone();
    let answer = discover(&discovery);
    assert_eq!(discovery, before, "discovery must not mutate its input");
    assert_eq!(answer.refused, None);
    assert_eq!(answer.items.len(), 1);
    let item = &answer.items[0];
    assert_eq!(item.id, "creative-intents/Orbit");
    assert_eq!(item.version, 1);
    assert_eq!(
        item.bound_roles,
        [
            BoundRole {
                role: RoleKind::Actor,
                key: "7".into()
            },
            BoundRole {
                role: RoleKind::Reference,
                key: "8".into()
            },
            BoundRole {
                role: RoleKind::Preserved,
                key: "9".into()
            },
        ]
    );
    assert_eq!(item.block, None);
    assert_eq!(item.detail, None, "compact by default: no detail");
    // The Chinese alias resolves to the same descriptor and roles.
    let mut zh = discovery.clone();
    zh.question = Question::Term(TermQuery {
        term: "環繞".into(),
        ..term_query("x")
    });
    if let Question::Term(q) = &mut zh.question {
        q.actor = Some(Selector::Key("7".into()));
        q.reference = Some(Selector::Key("8".into()));
        q.preserved = vec![Selector::Key("9".into())];
        q.camera_locked = true;
    }
    assert_eq!(discover(&zh), answer);
}

// spectra-scenario: creative-discovery / Only a description comes back
#[test]
fn only_a_description_comes_back() {
    let answer = discover(&list_query(vec![descriptor("a"), descriptor("b")]));
    assert_eq!(answer.refused, None);
    assert_eq!(answer.items.len(), 2);
    assert!(answer.items.iter().all(|item| item.detail.is_none()));
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn compact_by_default_and_detail_on_request() {
    let capabilities = vec![descriptor("a"), descriptor("b")];
    let compact = discover(&list_query(capabilities.clone()));
    let mut detailed_query = list_query(capabilities);
    detailed_query.detail = true;
    let detailed = discover(&detailed_query);
    assert!(compact.items.iter().all(|i| i.detail.is_none()));
    assert_eq!(
        detailed
            .items
            .iter()
            .map(|i| i.detail.as_deref())
            .collect::<Vec<_>>(),
        ["detail for a", "detail for b"].map(Some)
    );
    assert!(
        detailed.cost.tokens > compact.cost.tokens,
        "detail must be counted in the cost numbers"
    );
    assert_eq!(
        compact
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.version, i.support))
            .collect::<Vec<_>>(),
        detailed
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.version, i.support))
            .collect::<Vec<_>>()
    );
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
// spectra-scenario: creative-discovery / A block survives paging
#[test]
fn block_survives_paging_with_full_reason() {
    let reason = "blocked because the split capability is not allowed in this build and the owner requires a separate approval before any wait can be retimed";
    let mut blocked = descriptor("c-blocked");
    blocked.block = Some(reason.into());
    let capabilities = vec![descriptor("a"), descriptor("b"), blocked, descriptor("d")];
    let mut page1_query = list_query(capabilities.clone());
    page1_query.page_size = Some(2);
    let page1 = discover(&page1_query);
    assert_eq!(
        page1
            .items
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    let cursor = page1.continuation.clone().expect("more pages remain");
    assert!(cursor.starts_with("v1:"), "{cursor}");
    let mut page2_query = list_query(capabilities);
    page2_query.page_size = Some(2);
    page2_query.cursor = Some(cursor);
    let page2 = discover(&page2_query);
    assert_eq!(
        page2
            .items
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["c-blocked", "d"]
    );
    assert_eq!(page2.items[0].block.as_deref(), Some(reason));
    assert_eq!(page2.continuation, None);
    assert_eq!(page2.cost.first_acceptable, Some(3));
    // Page 1 must not hide the block by truncating the answer list:
    // the continuation it returns is what page 2 consumed above.
    assert!(page1.items.iter().all(|i| i.block.is_none()));
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn paging_walks_every_item_once_in_fixed_order() {
    // Input order must not matter: the answer order is fixed.
    let capabilities = vec![descriptor("c"), descriptor("a"), descriptor("b")];
    let mut seen: Vec<String> = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..3 {
        let mut query = list_query(capabilities.clone());
        query.page_size = Some(1);
        query.cursor = cursor.clone();
        let answer = discover(&query);
        assert_eq!(answer.refused, None);
        seen.extend(answer.items.iter().map(|i| i.id.clone()));
        cursor = answer.continuation.clone();
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(cursor, None);
    assert_eq!(seen, ["a", "b", "c"]);
    let one_page = {
        let mut query = list_query(capabilities);
        query.page_size = Some(32);
        discover(&query)
    };
    assert_eq!(
        one_page
            .items
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        seen.iter().map(String::as_str).collect::<Vec<_>>()
    );
    // Same input, equal answer.
    assert_eq!(
        discover(&list_query(vec![descriptor("b"), descriptor("a")])),
        {
            let mut query = list_query(vec![descriptor("a"), descriptor("b")]);
            query.page_size = Some(32);
            discover(&query)
        }
    );
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn oversized_query_is_refused_never_cut() {
    let too_many: Vec<Descriptor> = (0..=MAX_CAPABILITIES)
        .map(|i| descriptor(&format!("cap-{i:04}")))
        .collect();
    let answer = discover(&list_query(too_many));
    assert_eq!(
        answer.refused,
        Some(Refusal::Oversized {
            what: "capabilities",
            requested: MAX_CAPABILITIES + 1,
            max: MAX_CAPABILITIES,
        })
    );
    assert!(answer.items.is_empty());

    let mut big_page = list_query(vec![descriptor("a")]);
    big_page.page_size = Some(MAX_PAGE_ITEMS + 1);
    let answer = discover(&big_page);
    assert_eq!(
        answer.refused,
        Some(Refusal::InvalidPage {
            requested: MAX_PAGE_ITEMS + 1,
            max: MAX_PAGE_ITEMS,
        })
    );
    assert!(answer.items.is_empty());

    let mut bad_cursor = list_query(vec![descriptor("a")]);
    bad_cursor.cursor = Some("not-a-cursor".into());
    assert_eq!(discover(&bad_cursor).refused, Some(Refusal::InvalidCursor));
}

// spectra-scenario: creative-discovery / An old version is refused
#[test]
fn old_and_unknown_versions_are_refused() {
    let mut stale = list_query(vec![descriptor("a")]);
    stale.version = 0;
    assert_eq!(
        discover(&stale).refused,
        Some(Refusal::StaleVersion {
            requested: 0,
            current: CURRENT
        })
    );
    let mut unknown = list_query(vec![descriptor("a")]);
    unknown.version = CURRENT + 1;
    assert_eq!(
        discover(&unknown).refused,
        Some(Refusal::UnknownVersion {
            requested: CURRENT + 1,
            current: CURRENT
        })
    );
}

// spectra-scenario: creative-discovery / Versions and identities are checked
#[test]
fn stale_identifier_is_refused() {
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Key("7".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        visible("7", "group"),
        visible("8", "centre"),
        VisibleInstance {
            version: 0,
            ..visible("9", "title")
        },
    ];
    discovery.capabilities = vec![orbit_descriptor()];
    assert_eq!(
        discover(&discovery).refused,
        Some(Refusal::StaleIdentifier { key: "9".into() })
    );
}

// spectra-scenario: creative-discovery / A cost record has numbers
#[test]
fn cost_record_has_numbers_and_no_saving() {
    let capabilities = vec![descriptor("a"), descriptor("b")];
    // Compact: ids only, 2 chars -> ceil(2/4) = 1 token. Detailed
    // adds both detail texts (12 chars each): 26 chars -> 7 tokens.
    // Cost has no saving field at all, so exact equality on the
    // record is the assertion; no percentage can be claimed.
    let compact = discover(&list_query(capabilities.clone()));
    assert_eq!(
        compact.cost,
        Cost {
            tokens: 1,
            round_trips: 1,
            first_acceptable: Some(0),
        }
    );
    let mut query = list_query(capabilities);
    query.detail = true;
    let answer = discover(&query);
    assert_eq!(
        answer.cost,
        Cost {
            tokens: 7,
            round_trips: 1,
            first_acceptable: Some(0),
        }
    );
    // Round trips are caller-reported prior trips plus this call;
    // the module does not invent a transport measurement.
    let mut later = list_query(vec![descriptor("a")]);
    later.client_round_trips = 2;
    assert_eq!(discover(&later).cost.round_trips, 3);
    // A refused query still records its round trip, with no result.
    let mut stale = list_query(vec![descriptor("a")]);
    stale.version = 0;
    stale.client_round_trips = 2;
    let refused = discover(&stale);
    assert_eq!(
        refused.cost,
        Cost {
            tokens: 0,
            round_trips: 3,
            first_acceptable: None,
        }
    );
}

// spectra-scenario: creative-discovery / One contract, only what is allowed
#[test]
fn editing_rule_descriptors_come_from_the_owner() {
    let descriptors = editing_rule_descriptors(Capabilities::native());
    let ids: Vec<&str> = descriptors.iter().map(|d| d.id.as_str()).collect();
    // The withdrawn camera rule is not allowed in the current catalog.
    assert!(!ids.iter().any(|id| id.contains("camera")), "{ids:?}");
    let speed = descriptors
        .iter()
        .find(|d| d.id == "editing-rules/speed")
        .expect("speed descriptor from owner catalog");
    assert_eq!(speed.version, 1);
    assert_eq!(speed.support, SupportLevel::Native);
    assert_eq!(speed.block, None);
    assert!(!speed.detail.is_empty());
    let attention = descriptors
        .iter()
        .find(|d| d.id == "editing-rules/attention")
        .expect("attention descriptor from owner catalog");
    assert_eq!(attention.support, SupportLevel::DescriptionOnly);
    // Describing a focus module does not make it native.
    let described = editing_rule_descriptors(Capabilities::native().describe_focus(1));
    let attention = described
        .iter()
        .find(|d| d.id == "editing-rules/attention")
        .expect("attention descriptor");
    assert_eq!(attention.support, SupportLevel::DescriptionOnly);
    // Removing an owner capability blocks the recipe that needs it,
    // with the full reason present on the descriptor.
    let without_split = editing_rule_descriptors(Capabilities::native().without(Capability::Split));
    let speed = without_split
        .iter()
        .find(|d| d.id == "editing-rules/speed")
        .expect("speed descriptor");
    assert!(speed.block.as_ref().is_some_and(|b| !b.is_empty()));
}

// spectra-scenario: creative-discovery / One contract, only what is allowed
#[test]
fn hidden_name_does_not_affect_visible_resolution() {
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Name("bottle".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        visible("7", "bottle"),
        VisibleInstance {
            authorised: false,
            ..visible("11", "bottle")
        },
        visible("8", "centre"),
        visible("9", "title"),
    ];
    discovery.capabilities = vec![orbit_descriptor()];
    let answer = discover(&discovery);
    assert_eq!(answer.refused, None);
    assert_eq!(
        answer.items[0].bound_roles[0],
        BoundRole {
            role: RoleKind::Actor,
            key: "7".into()
        }
    );
}

// spectra-scenario: creative-discovery / One contract, only what is allowed
#[test]
fn ambiguous_visible_name_and_bad_roles_are_refused() {
    let run = |mutate: &dyn Fn(&mut TermQuery), visible: Vec<VisibleInstance>| {
        let mut query = term_query("orbit");
        query.actor = Some(Selector::Key("7".into()));
        query.reference = Some(Selector::Key("8".into()));
        query.preserved = vec![Selector::Key("9".into())];
        mutate(&mut query);
        let mut discovery = Discovery::new(Question::Term(query));
        discovery.visible = visible;
        discovery.capabilities = vec![orbit_descriptor()];
        discover(&discovery)
    };
    let three = || {
        vec![
            visible("7", "group"),
            visible("8", "centre"),
            visible("9", "title"),
        ]
    };
    // Two visible instances share the actor name.
    let ambiguous = run(
        &|q| q.actor = Some(Selector::Name("bottle".into())),
        vec![
            visible("7", "bottle"),
            visible("10", "bottle"),
            visible("8", "centre"),
            visible("9", "title"),
        ],
    );
    assert_eq!(
        ambiguous.refused,
        Some(Refusal::AmbiguousName {
            role: RoleKind::Actor
        })
    );
    // Actor and reference must differ.
    let same = run(&|q| q.reference = Some(Selector::Key("7".into())), three());
    assert!(matches!(same.refused, Some(Refusal::Invalid { .. })));
    // A required reference may not be omitted.
    let missing = run(&|q| q.reference = None, three());
    assert!(matches!(missing.refused, Some(Refusal::Invalid { .. })));
    // The preserved title cannot also be the actor.
    let preserved_actor = run(&|q| q.preserved = vec![Selector::Key("7".into())], three());
    assert!(matches!(
        preserved_actor.refused,
        Some(Refusal::Invalid { .. })
    ));
    // A locked camera cannot be the actor.
    let camera = run(
        &|q| {
            q.camera_locked = true;
            q.actor = Some(Selector::Key("1".into()));
        },
        vec![
            VisibleInstance {
                camera: true,
                ..visible("1", "camera")
            },
            visible("8", "centre"),
            visible("9", "title"),
        ],
    );
    assert!(matches!(camera.refused, Some(Refusal::Invalid { .. })));
}

// spectra-scenario: creative-discovery / Versions and identities are checked
#[test]
fn instance_verified_in_another_project_revision_is_not_stale() {
    // Instances verified at project revision 7 are not stale merely
    // because the discovery contract revision is 1.
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Key("7".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        VisibleInstance {
            version: 7,
            ..visible("7", "group")
        },
        VisibleInstance {
            version: 7,
            ..visible("8", "centre")
        },
        VisibleInstance {
            version: 7,
            ..visible("9", "title")
        },
    ];
    discovery.capabilities = vec![orbit_descriptor()];
    discovery.project_revision = 7;
    let answer = discover(&discovery);
    assert_eq!(answer.refused, None);
    assert_eq!(answer.items.len(), 1);
    assert_eq!(answer.items[0].bound_roles.len(), 3);
    // Verified in an older project revision (6) than this query (7):
    // stale, even though the contract revision is unchanged.
    let mut older = discovery.clone();
    older.visible[2] = VisibleInstance {
        version: 6,
        ..visible("9", "title")
    };
    assert_eq!(
        discover(&older).refused,
        Some(Refusal::StaleIdentifier { key: "9".into() })
    );
}

// spectra-scenario: creative-discovery / Versions and identities are checked
#[test]
fn unknown_descriptor_revision_is_refused_not_bound() {
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Key("7".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    let mut future = orbit_descriptor();
    future.version = 2;
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        visible("7", "group"),
        visible("8", "centre"),
        visible("9", "title"),
    ];
    discovery.capabilities = vec![future];
    let answer = discover(&discovery);
    assert!(answer.items.is_empty());
    assert!(matches!(answer.refused, Some(Refusal::Invalid { .. })));
}

// spectra-scenario: creative-discovery / Versions and identities are checked
#[test]
fn pilot_descriptor_describes_but_cannot_bind() {
    let mut query = term_query("orbit");
    query.actor = Some(Selector::Key("7".into()));
    query.reference = Some(Selector::Key("8".into()));
    query.preserved = vec![Selector::Key("9".into())];
    let mut pilot = orbit_descriptor();
    pilot.version = 0;
    let mut discovery = Discovery::new(Question::Term(query));
    discovery.visible = vec![
        visible("7", "group"),
        visible("8", "centre"),
        visible("9", "title"),
    ];
    discovery.capabilities = vec![pilot];
    let answer = discover(&discovery);
    assert_eq!(answer.refused, None);
    assert_eq!(answer.items.len(), 1);
    assert!(answer.items[0].bound_roles.is_empty());
    assert!(
        answer.items[0]
            .block
            .as_deref()
            .is_some_and(|b| !b.is_empty())
    );
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn foreign_cursor_is_refused_and_skips_nothing() {
    // A cursor minted by a different query must be refused whole,
    // never applied as an offset that could skip a blocked item.
    let reason = "blocked reason that must not be skipped silently";
    let mut blocked = descriptor("c-blocked");
    blocked.block = Some(reason.into());
    let here = vec![
        descriptor("a"),
        descriptor("b"),
        blocked.clone(),
        descriptor("d"),
    ];
    let mut first_query = list_query(here.clone());
    first_query.detail = true;
    first_query.page_size = Some(2);
    let first = discover(&first_query);
    let foreign = first.continuation.clone().expect("continuation issued");

    // Same page size, different query (no detail): same offset would
    // land on the blocked item if the cursor were trusted.
    let mut other_query = list_query(here);
    other_query.page_size = Some(2);
    other_query.cursor = Some(foreign);
    let answer = discover(&other_query);
    assert_eq!(answer.refused, Some(Refusal::InvalidCursor));
    assert!(answer.items.is_empty());

    // A cursor from a list without the blocked descriptor is foreign too.
    let mut plain_query = list_query(vec![descriptor("a"), descriptor("b"), descriptor("d")]);
    plain_query.page_size = Some(2);
    let plain_first = discover(&plain_query);
    let plain_cursor = plain_first.continuation.expect("continuation issued");
    let mut victim_query = list_query(vec![
        descriptor("a"),
        descriptor("b"),
        blocked,
        descriptor("d"),
    ]);
    victim_query.page_size = Some(2);
    victim_query.cursor = Some(plain_cursor);
    let victim = discover(&victim_query);
    assert_eq!(victim.refused, Some(Refusal::InvalidCursor));
    assert!(victim.items.is_empty());
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn oversized_block_reason_is_refused_never_cut() {
    let mut blocked = descriptor("a");
    blocked.block = Some("x".repeat(MAX_BLOCK_REASON + 1));
    let answer = discover(&list_query(vec![blocked]));
    assert_eq!(
        answer.refused,
        Some(Refusal::Oversized {
            what: "blocking reason",
            requested: MAX_BLOCK_REASON + 1,
            max: MAX_BLOCK_REASON,
        })
    );
    assert!(answer.items.is_empty());
}

// spectra-scenario: creative-discovery / Compact by default, complete when paged
#[test]
fn oversized_text_is_refused_never_cut() {
    let mut big_id = descriptor(&"x".repeat(MAX_TEXT + 1));
    big_id.detail = "d".into();
    let answer = discover(&list_query(vec![big_id]));
    assert_eq!(
        answer.refused,
        Some(Refusal::Oversized {
            what: "capability id",
            requested: MAX_TEXT + 1,
            max: MAX_TEXT,
        })
    );
    assert!(answer.items.is_empty());

    let mut term = Discovery::new(Question::Term(term_query(&"t".repeat(MAX_TEXT + 1))));
    term.capabilities = vec![orbit_descriptor()];
    let answer = discover(&term);
    assert_eq!(
        answer.refused,
        Some(Refusal::Oversized {
            what: "term",
            requested: MAX_TEXT + 1,
            max: MAX_TEXT,
        })
    );
}

// spectra-scenario: creative-discovery / One contract, only what is allowed
#[test]
fn attention_descriptor_requires_a_target_role() {
    let descriptors = editing_rule_descriptors(Capabilities::native());
    let attention = descriptors
        .iter()
        .find(|d| d.id == "editing-rules/attention")
        .expect("attention descriptor");
    assert_eq!(attention.required_roles, [RoleKind::Target]);
}

// spectra-scenario: creative-discovery / One contract, only what is allowed
#[test]
fn target_role_binds_for_the_attention_descriptor() {
    let run = |target: Option<Selector>| {
        let mut query = term_query("attention");
        query.target = target;
        let mut discovery = Discovery::new(Question::Term(query));
        discovery.visible = vec![visible("5", "control")];
        discovery.capabilities = editing_rule_descriptors(Capabilities::native());
        discover(&discovery)
    };
    let missing = run(None);
    assert!(matches!(missing.refused, Some(Refusal::Invalid { .. })));
    assert!(missing.items.is_empty());
    let bound = run(Some(Selector::Key("5".into())));
    assert_eq!(bound.refused, None);
    assert_eq!(bound.items.len(), 1);
    assert_eq!(bound.items[0].id, "editing-rules/attention");
    assert_eq!(
        bound.items[0].bound_roles,
        [BoundRole {
            role: RoleKind::Target,
            key: "5".into()
        }]
    );
}

/// Every owner this build serves, as descriptors: the editing-rules
/// catalog plus a synthetic second owner, so a revision check is
/// exercised across owners and not just inside one.
fn owner_descriptors() -> Vec<Descriptor> {
    let mut descriptors = editing_rule_descriptors(Capabilities::native());
    descriptors.push(orbit_descriptor());
    descriptors
}

#[test]
fn every_owner_descriptor_revision_is_supported_by_this_build() {
    for descriptor in owner_descriptors() {
        assert!(
            descriptor.version <= DESCRIPTOR_CURRENT,
            "owner {} is at revision {} but DESCRIPTOR_CURRENT is {}; update the constant in creative_discovery.rs and its tests together",
            descriptor.id,
            descriptor.version,
            DESCRIPTOR_CURRENT
        );
    }
}

#[test]
fn newer_descriptor_revision_is_refused_for_every_owner() {
    for mut descriptor in owner_descriptors() {
        descriptor.version = DESCRIPTOR_CURRENT + 1;
        let id = descriptor.id.clone();
        // Listing must not silently omit an owner revision this build
        // does not know: the caller would read the rest as complete.
        let listed = discover(&list_query(vec![descriptor.clone()]));
        assert!(
            listed.items.is_empty(),
            "newer {id} must not be listed: {:?}",
            listed.items
        );
        assert!(
            matches!(listed.refused, Some(Refusal::Invalid { .. })),
            "newer {id} revision must be refused, got {:?}",
            listed.refused
        );
        // A term query must not bind it either.
        let mut discovery = Discovery::new(Question::Term(term_query(&id)));
        discovery.capabilities = vec![descriptor];
        let answer = discover(&discovery);
        assert!(answer.items.is_empty(), "newer {id} must not bind");
        assert!(
            matches!(answer.refused, Some(Refusal::Invalid { .. })),
            "newer {id} term must be refused, got {:?}",
            answer.refused
        );
    }
}

#[test]
fn older_descriptor_revision_is_described_only_for_every_owner() {
    if DESCRIPTOR_CURRENT == 0 {
        return;
    }
    let older = DESCRIPTOR_CURRENT - 1;
    for mut descriptor in owner_descriptors() {
        descriptor.version = older;
        descriptor.block = None;
        descriptor.required_roles.clear();
        let id = descriptor.id.clone();
        let mut discovery = Discovery::new(Question::Term(term_query(&id)));
        discovery.capabilities = vec![descriptor.clone()];
        let answer = discover(&discovery);
        assert_eq!(answer.refused, None, "older {id} is still described");
        assert_eq!(answer.items.len(), 1, "older {id} is still described");
        assert!(
            answer.items[0].bound_roles.is_empty(),
            "older {id} must not bind: {:?}",
            answer.items[0].bound_roles
        );
        assert!(
            answer.items[0]
                .block
                .as_deref()
                .is_some_and(|b| !b.is_empty()),
            "older {id} says why it cannot bind"
        );
        let listed = discover(&list_query(vec![descriptor]));
        assert_eq!(listed.refused, None, "older {id} is still listed");
        assert_eq!(listed.items[0].version, older);
    }
}
