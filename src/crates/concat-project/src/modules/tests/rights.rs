//! Who can call a published module, and whom the result can be published to.

use super::repeat::*;
use super::*;
use crate::authority::Principal;
use serde_json::{Value, json};

/// The code and message of a refusal.
type Told = (&'static str, String);

type Defs = BTreeMap<String, Definition>;

fn told(error: ModuleError) -> Told {
    (error.code(), error.to_string())
}

/// A workspace `w1` and `w2` can publish in too.
fn workspace() -> Workspace {
    let mut ws = Workspace::new("ws-rights", 1, Limits::default());
    for id in ["w1", "w2"] {
        ws.set_mutation_grant(worker(id), true);
    }
    ws
}

/// A module that calls nothing; another `side` is another module.
fn tile(side: f64) -> Definition {
    let mut tile = tile_def();
    tile.surfaces[0].height = DimSource::Literal { value: side };
    tile
}

/// A module that shows a rectangle and calls each of `digests` beside it.
fn calling(digests: &[&str]) -> Definition {
    let mut def = parsed(
        &json!({"schemaVersion": 1, "surfaces": [surface("own", 50.0, 50.0)],
        "nodes": [
            node!("surface.input", "surf", {"surfaceId": "own"}),
            node!("shape.rectangle", "rect", {"surfaceId": "own", "inputs": {
                "surface": out("surf"), "x": px(0.0), "y": px(0.0), "width": px(9.0), "height": px(9.0),
                "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}})],
        "outputs": [output("pic", "rect", json!({"kind": "picture", "surfaceId": "own"}))]}),
    );
    let calls = digests.iter().enumerate();
    def.nodes.extend(calls.map(|(at, digest)| call(at, digest)));
    def
}

fn call(at: usize, digest: &str) -> Node {
    let node: Value =
        node!("compound.call", format!("call{at}"), {"definitionDigest": digest, "bindings": {}});
    serde_json::from_value(node).unwrap()
}

fn with(defs: &[&Definition]) -> Defs {
    let defs = defs.iter().map(|def| (def.digest(), (*def).clone()));
    defs.collect()
}

fn none() -> Defs {
    Defs::new()
}

/// Drafts, validates and publishes `def` as `label`, which is the operation
/// too.
fn publish(
    ws: &mut Workspace,
    who: &Principal,
    def: &Definition,
    below: &Defs,
    label: &str,
    audience: &[&Principal],
) -> Result<PublishReceipt, Told> {
    let to = target("team", label, audience.iter().copied().cloned().collect());
    let draft = ws.create_draft(who, def, below).map_err(told)?;
    let evidence = ws.validate_draft(who, &draft, below).map_err(told)?;
    ws.publish(who, &draft, &evidence, &to, label, None, below)
        .map_err(told)
}

/// The refusal of modules that were not `who`'s to call.
fn not_first(digests: &str) -> Told {
    let message = format!(
        "not first published by you, or not readable by you: {digests}; publish each, or change \
         it so it gets a new digest and publish that (publishing a digest again changes neither its publisher nor its readers)"
    );
    ("scopeViolation", message)
}

/// The refusal of an audience that modules below do not have.
fn too_wide(digests: &str) -> Told {
    let message = format!(
        "not readable by all of the target audience: {digests}; publish to a narrower audience, \
         or publish a changed copy of each to this audience (publishing the same digest again \
         never widens it)"
    );
    ("scopeViolation", message)
}

fn missing(digest: &str) -> Told {
    ("missingDependency", digest.to_owned())
}

/// What a refused publication may not add to.
fn kept(ws: &Workspace) -> [usize; 3] {
    [ws.published.len(), ws.labels.len(), ws.staging.len()]
}

// spectra-scenario: module-authoring / Own published module is reused
// spectra-scenario: module-authoring / Wider audience than a dependency allows
#[test]
fn a_module_goes_no_further_than_what_it_calls() {
    let (owner, w1, w2) = (&owner(), &worker("w1"), &worker("w2"));
    let mut ws = workspace();
    let (small, shared) = (tile(10.0), tile(20.0));
    publish(&mut ws, owner, &small, &none(), "small", &[owner]).unwrap();
    publish(&mut ws, owner, &shared, &none(), "shared", &[owner, w1]).unwrap();
    let (small, shared) = (small.digest(), shared.digest());
    let before = kept(&ws);
    let pair = calling(&[&small]);
    assert_eq!(
        publish(&mut ws, owner, &pair, &none(), "pair", &[owner, w1]),
        Err(too_wide(&format!("{small} (delegated:w1)")))
    );
    // Each names those that lack it, and one that lacks nobody is not named.
    let both = calling(&[&small, &shared]);
    let mut lacks = [
        format!("{small} (delegated:w1, delegated:w2)"),
        format!("{shared} (delegated:w2)"),
    ];
    lacks.sort();
    assert_eq!(
        publish(&mut ws, owner, &both, &none(), "both", &[owner, w1, w2]),
        Err(too_wide(&lacks.join(", ")))
    );
    assert_eq!(
        publish(&mut ws, owner, &both, &none(), "both", &[w1, owner]),
        Err(too_wide(&format!("{small} (delegated:w1)")))
    );
    assert_eq!(kept(&ws), before);
    // As far as what it calls, or less far.
    publish(&mut ws, owner, &pair, &none(), "pair", &[owner]).unwrap();
    publish(&mut ws, owner, &both, &none(), "both", &[owner]).unwrap();
    let wide = calling(&[&shared]);
    publish(&mut ws, owner, &wide, &none(), "wide", &[w1]).unwrap();
}

// spectra-scenario: module-authoring / Wider audience than a dependency allows
#[test]
fn every_module_below_is_checked_and_not_only_the_nearest() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let a = tile(10.0);
    let b = calling(&[&a.digest()]);
    let c = calling(&[&b.digest()]);
    publish(&mut ws, owner, &a, &none(), "a", &[owner]).unwrap();
    publish(&mut ws, owner, &b, &none(), "b", &[owner]).unwrap();
    let mut both = [a.digest(), b.digest()].map(|digest| format!("{digest} (delegated:w1)"));
    both.sort();
    assert_eq!(
        publish(&mut ws, owner, &c, &none(), "c", &[owner, w1]),
        Err(too_wide(&both.join(", ")))
    );
    // One that was only ever published inside another was not published.
    let mut ws = workspace();
    ws.set_dependency_rights(owner.clone(), a.digest(), team_rights());
    publish(&mut ws, owner, &b, &with(&[&a]), "b", &[owner]).unwrap();
    ws.set_dependency_rights(w1.clone(), b.digest(), team_rights());
    let refused = publish(&mut ws, w1, &c, &none(), "c", &[w1]);
    assert_eq!(refused, Err(not_first(&a.digest())));
}

// spectra-scenario: module-authoring / Private dependency cannot be redistributed by a reader
#[test]
fn what_somebody_else_published_can_be_read_but_not_called() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let tile = tile(10.0);
    let pair = calling(&[&tile.digest()]);
    for (publisher, caller) in [(owner, w1), (w1, owner), (&worker("w2"), w1)] {
        let mut ws = workspace();
        let all = [owner, w1, &worker("w2")];
        publish(&mut ws, publisher, &tile, &none(), "tile", &all).unwrap();
        assert!(ws.read_published(caller, &tile.digest()).is_ok());
        for below in [none(), with(&[&tile])] {
            assert_eq!(
                publish(&mut ws, caller, &pair, &below, "pair", &[caller]),
                Err(not_first(&tile.digest()))
            );
        }
        publish(&mut ws, publisher, &pair, &none(), "pair", &all).unwrap();
    }
}

/// How `w1` is answered about a module that calls `digest`, on every way in.
/// The owner has a draft of it too, which `w1` can read.
fn probed(ws: &mut Workspace, tile: &Definition) -> Vec<Told> {
    let (owner, w1) = (&owner(), &worker("w1"));
    let digest = tile.digest();
    let def = calling(&[&digest]);
    let attached = with(&[tile]);
    let mut all = vec![told(ws.create_draft(w1, &def, &none()).unwrap_err())];

    let plain = ws.create_draft(w1, &calling(&[]), &none()).unwrap();
    let evidence = ws.validate_draft(w1, &plain, &none()).unwrap();
    let add = vec![EditOp::AddNode(call(0, &digest))];
    let added = ws.transform(w1, &plain, add, &none());
    all.push(told(added.unwrap_err()));

    let own = ws.create_draft(w1, &def, &attached).unwrap();
    all.push(told(ws.validate_draft(w1, &own, &none()).unwrap_err()));
    let to = target("team", "probe", vec![w1.clone()]);
    let staged = ws.prepare_publish(w1, &own, &evidence, &to, "probe", None, &none());
    all.push(told(staged.unwrap_err()));

    let theirs = ws.create_draft(owner, &def, &attached).unwrap();
    ws.share(&theirs, owner, w1.clone(), Access::Read).unwrap();
    all.push(told(ws.validate_draft(w1, &theirs, &none()).unwrap_err()));
    all
}

#[test]
fn a_module_that_cannot_be_read_is_answered_as_one_that_does_not_exist() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let (hidden, unknown) = (tile(10.0), tile(20.0));
    publish(&mut ws, owner, &hidden, &none(), "tile", &[owner]).unwrap();
    // Nor does one that calls it, and holds it, show it.
    let pair = calling(&[&hidden.digest()]);
    publish(&mut ws, owner, &pair, &none(), "pair", &[owner]).unwrap();
    for tile in [&hidden, &unknown] {
        let answer = missing(&tile.digest());
        assert_eq!(probed(&mut ws, tile), vec![answer; 5]);
    }
    // Attached it is no secret, and is answered alike too.
    for tile in [&hidden, &unknown] {
        let def = calling(&[&tile.digest()]);
        assert_eq!(
            publish(&mut ws, w1, &def, &with(&[tile]), "own", &[w1]),
            Err(not_first(&tile.digest()))
        );
    }
    // A right to use it is as good as being in its audience.
    ws.set_dependency_rights(w1.clone(), hidden.digest(), team_rights());
    let def = calling(&[&hidden.digest()]);
    publish(&mut ws, w1, &def, &none(), "own", &[w1]).unwrap();
    // One that does not allow it is not.
    let refusing = DependencyRights {
        can_read_use: false,
        ..team_rights()
    };
    ws.set_dependency_rights(w1.clone(), hidden.digest(), refusing);
    let refused = ws.create_draft(w1, &def, &none());
    assert_eq!(refused.map_err(told), Err(missing(&hidden.digest())));
}

#[test]
fn a_module_that_is_only_attached_has_to_be_published_first() {
    let owner = &owner();
    let mut ws = workspace();
    let tile = tile(10.0);
    let (pair, below) = (calling(&[&tile.digest()]), with(&[&tile]));
    let draft = ws.create_draft(owner, &pair, &below).unwrap();
    let refused = ws.validate_draft(owner, &draft, &below).map_err(told);
    assert_eq!(refused, Err(not_first(&tile.digest())));
    publish(&mut ws, owner, &tile, &none(), "tile", &[owner]).unwrap();
    // It may still be attached, as itself and as nothing else.
    ws.validate_draft(owner, &draft, &below).unwrap();
    let mut other = tile.clone();
    other.surfaces[0].height = DimSource::Literal { value: 11.0 };
    let swapped = Defs::from([(tile.digest(), other)]);
    for refused in [
        ws.create_draft(owner, &pair, &swapped).map(|_| ()),
        ws.validate_draft(owner, &draft, &swapped).map(|_| ()),
    ] {
        assert_eq!(refused.unwrap_err().code(), "assetMismatch");
    }
}

// spectra-scenario: module-authoring / Republishing does not make someone the publisher
#[test]
fn publishing_a_digest_again_makes_nobody_its_publisher() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let tile = tile(10.0);
    let pair = calling(&[&tile.digest()]);
    for (audience, answer) in [
        (vec![owner, w1], not_first(&tile.digest())),
        (vec![owner], missing(&tile.digest())),
    ] {
        let mut ws = workspace();
        publish(&mut ws, owner, &tile, &none(), "tile", &audience).unwrap();
        let record = ws.published[&tile.digest()].clone();
        // The label is the operation: both are those of the owner.
        publish(&mut ws, w1, &tile, &none(), "tile", &[owner, w1]).unwrap();
        publish(&mut ws, w1, &tile, &none(), "again", &[w1]).unwrap();
        assert_eq!(ws.published[&tile.digest()], record);
        assert_eq!(
            publish(&mut ws, w1, &pair, &none(), "pair", &[w1]),
            Err(answer)
        );
        publish(&mut ws, owner, &pair, &none(), "pair", &audience).unwrap();
    }
    // Nor the one who wrote it, if somebody else was first.
    let mut ws = workspace();
    publish(&mut ws, w1, &tile, &none(), "first", &[owner, w1]).unwrap();
    let receipt = publish(&mut ws, owner, &tile, &none(), "second", &[owner]).unwrap();
    assert_eq!(receipt.definition_digest, tile.digest());
    assert_eq!(
        publish(&mut ws, owner, &pair, &none(), "pair", &[owner]),
        Err(not_first(&tile.digest()))
    );
    publish(&mut ws, w1, &pair, &none(), "pair", &[owner, w1]).unwrap();
}

// spectra-scenario: module-authoring / Recoverable store failure
#[test]
fn a_publication_that_failed_has_no_publisher() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let tile = tile(10.0);
    let pair = calling(&[&tile.digest()]);
    for code in ["storeFault", "labelConflict", "cancelled"] {
        let mut ws = workspace();
        let label = if code == "labelConflict" {
            "taken"
        } else {
            "t"
        };
        publish(&mut ws, owner, &calling(&[]), &none(), "taken", &[owner]).unwrap();
        let draft = ws.create_draft(w1, &tile, &none()).unwrap();
        let evidence = ws.validate_draft(w1, &draft, &none()).unwrap();
        let to = target("team", label, vec![owner.clone(), w1.clone()]);
        let staged = ws.prepare_publish(w1, &draft, &evidence, &to, "op", None, &none());
        ws.set_store_fault(code == "storeFault");
        if code == "cancelled" {
            ws.cancel_operation(w1, "op");
        }
        let failed = ws.commit_publish(w1, &staged.unwrap()).unwrap_err();
        assert_eq!(failed.code(), code);
        publish(&mut ws, owner, &tile, &none(), "tile", &[owner, w1]).unwrap();
        assert_eq!(
            publish(&mut ws, w1, &pair, &none(), "theirs", &[w1]),
            Err(not_first(&tile.digest())),
            "{code}"
        );
        publish(&mut ws, owner, &pair, &none(), "pair", &[owner, w1]).unwrap();
    }
}

#[test]
fn only_a_changed_module_gets_a_wider_audience() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let (first, changed) = (tile(10.0), tile(11.0));
    publish(&mut ws, owner, &first, &none(), "tile", &[owner]).unwrap();
    publish(&mut ws, owner, &first, &none(), "wider", &[owner, w1]).unwrap();
    let pair = calling(&[&first.digest()]);
    assert_eq!(
        publish(&mut ws, owner, &pair, &none(), "pair", &[owner, w1]),
        Err(too_wide(&format!("{} (delegated:w1)", first.digest())))
    );
    publish(&mut ws, owner, &changed, &none(), "changed", &[owner, w1]).unwrap();
    let pair = calling(&[&changed.digest()]);
    publish(&mut ws, owner, &pair, &none(), "pair", &[owner, w1]).unwrap();
    assert!(ws.read_published(w1, &pair.digest()).is_ok());
}

#[test]
fn a_recorded_right_decides_alone() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let tile = tile(10.0);
    let pair = calling(&[&tile.digest()]);
    let right = |can_read_use, scope: &str| DependencyRights {
        can_read_use,
        redistribute_to: [scope.to_owned()].into(),
    };
    publish(&mut ws, owner, &tile, &none(), "tile", &[owner]).unwrap();
    // It refuses what publishing it would allow, for use or for the scope.
    for refusing in [right(false, "team"), right(true, "elsewhere")] {
        ws.set_dependency_rights(owner.clone(), tile.digest(), refusing);
        assert_eq!(
            publish(&mut ws, owner, &pair, &none(), "pair", &[owner]),
            Err(not_first(&tile.digest()))
        );
    }
    // It allows what publishing it would not: it is by scope, as it was.
    ws.set_dependency_rights(owner.clone(), tile.digest(), right(true, "team"));
    let draft = ws.create_draft(owner, &pair, &none()).unwrap();
    let evidence = ws.validate_draft(owner, &draft, &none()).unwrap();
    let to = target("team", "pair", vec![owner.clone(), w1.clone()]);
    let stage = |ws: &mut Workspace, op: &str| {
        let staged = ws.prepare_publish(owner, &draft, &evidence, &to, op, None, &none());
        staged.unwrap()
    };
    // Taken back in between, it counts as it is at the commit.
    let staged = stage(&mut ws, "late");
    let before = kept(&ws);
    ws.set_dependency_rights(owner.clone(), tile.digest(), right(false, "team"));
    let refused = ws.commit_publish(owner, &staged).map_err(told);
    assert_eq!(refused, Err(not_first(&tile.digest())));
    assert_eq!(kept(&ws), [before[0], before[1], 0]);
    ws.set_dependency_rights(owner.clone(), tile.digest(), right(true, "team"));
    let staged = stage(&mut ws, "kept");
    ws.commit_publish(owner, &staged).unwrap();
}

#[test]
fn a_publisher_outside_the_audience_cannot_call_it_either() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let tile = tile(10.0);
    let (pair, below) = (calling(&[&tile.digest()]), with(&[&tile]));
    publish(&mut ws, owner, &tile, &none(), "tile", &[w1]).unwrap();
    let refused = ws.create_draft(owner, &pair, &none()).map_err(told);
    assert_eq!(refused, Err(missing(&tile.digest())));
    let draft = ws.create_draft(owner, &pair, &below).unwrap();
    let refused = ws.validate_draft(owner, &draft, &below).map_err(told);
    assert_eq!(refused, Err(not_first(&tile.digest())));
}

#[test]
fn a_publisher_stays_one_in_the_next_epoch() {
    let (owner, w1) = (&owner(), &worker("w1"));
    let mut ws = workspace();
    let tile = tile(10.0);
    let pair = calling(&[&tile.digest()]);
    publish(&mut ws, owner, &tile, &none(), "tile", &[owner, w1]).unwrap();
    ws.rotate_epoch(2);
    // With the ledger empty the same operation is a new one.
    publish(&mut ws, w1, &tile, &none(), "tile", &[owner, w1]).unwrap();
    assert_eq!(
        publish(&mut ws, w1, &pair, &none(), "pair", &[w1]),
        Err(not_first(&tile.digest()))
    );
    publish(&mut ws, owner, &pair, &none(), "pair", &[owner, w1]).unwrap();
}

/// Two groups of six, five of the audience without a right, and ids of any
/// length: four and two are named, and nothing is cut out of the middle.
#[test]
fn a_refusal_of_many_modules_names_the_first_of_them() {
    let owner = &owner();
    let mut ws = workspace();
    let sorted = |from: f64| {
        let mut tiles: Vec<Definition> = (0..6).map(|at| tile(from + f64::from(at))).collect();
        tiles.sort_by_key(Definition::digest);
        tiles
    };
    let (attached, own) = (sorted(10.0), sorted(20.0));
    for (at, tile) in own.iter().enumerate() {
        publish(&mut ws, owner, tile, &none(), &format!("t{at}"), &[owner]).unwrap();
    }
    let digests = |tiles: &[Definition]| tiles.iter().map(Definition::digest).collect::<Vec<_>>();
    let (unknown, narrow) = (digests(&attached), digests(&own));
    let mut all: Vec<&str> = unknown.iter().chain(&narrow).map(String::as_str).collect();
    all.sort_unstable();
    let def = calling(&all);
    let ids: Vec<Principal> = (0..5)
        .map(|at| worker(&format!("{at}{}{at}", "x".repeat(1 << 16))))
        .collect();
    let audience: Vec<&Principal> = ids.iter().chain([owner]).collect();
    let below = with(&attached.iter().collect::<Vec<_>>());
    let four = |named: &[String]| format!("{} and 2 more", named[..4].join(", "));
    let refused = publish(&mut ws, owner, &def, &below, "all", &audience);
    // Validated for no audience yet, which so cannot be too wide.
    assert_eq!(refused, Err(not_first(&four(&unknown))));

    let draft = ws.create_draft(owner, &def, &below).unwrap();
    let evidence = evidence_for(
        &def,
        &with(&attached.iter().chain(&own).collect::<Vec<_>>()),
        &Limits::default(),
    );
    let to = target("team", "all", audience.into_iter().cloned().collect());
    let staged = ws.prepare_publish(owner, &draft, &evidence.unwrap(), &to, "all", None, &below);
    let (code, message) = told(staged.unwrap_err());
    let short = |at: usize| format!("delegated:{at}{x}...{x}{at}", x = "x".repeat(61));
    let lacking = format!("({}, {} and 3 more)", short(0), short(1));
    let narrow: Vec<String> = narrow
        .iter()
        .map(|digest| format!("{digest} {lacking}"))
        .collect();
    let (first, second) = (not_first(&four(&unknown)), too_wide(&four(&narrow)));
    assert_eq!(
        (code, message),
        (first.0, format!("{}; {}", first.1, second.1))
    );
}
